//! JSON Lines and JSON-RPC share the ordinary conversion and lookup contracts.
//! Keep raw parameters so duplicate fields and exact float tokens reach the
//! original request decoder. Never convert an incoming request through Value.
use super::{Gate, HttpResponse, Work, failure, health, lookup, payload, rate_error};
use crate::{Error, ErrorCode, Response, limits};
use axum::{
    Extension,
    extract::Request,
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json, value::RawValue};
use std::time::Instant;

fn reserve(gate: &Gate, count: usize) -> Result<(), Error> {
    if count > limits::BATCH_CALLS {
        return Err(Error::limit("batch"));
    }
    if !gate.charge(count.saturating_sub(1)) {
        return Err(Error::limit("rate"));
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    jsonrpc: String,
    method: String,
    #[serde(borrow, default, deserialize_with = "present")]
    id: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "present")]
    params: Option<&'a RawValue>,
}

// An explicit null id is a call. Only an absent id denotes a notification.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<&'de RawValue>, D::Error> {
    <&RawValue>::deserialize(d).map(Some)
}

#[derive(Serialize)]
struct Reply<'a> {
    jsonrpc: &'static str,
    id: Option<&'a RawValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Value>,
}

fn error(code: i32, message: &'static str) -> Value {
    json!({ "code": code, "message": message })
}

fn reply(id: Option<&RawValue>, outcome: Result<Value, Value>) -> String {
    let (result, error) = match outcome {
        Ok(v) => (Some(v), None),
        Err(e) => (None, Some(e)),
    };
    serde_json::to_string(&Reply {
        jsonrpc: "2.0",
        id,
        result,
        error,
    })
    .expect("JSON-RPC responses contain only valid JSON values")
}

fn application_error(e: Error) -> Value {
    let mut out = match e.code {
        ErrorCode::Internal => error(-32603, "Internal error"),
        ErrorCode::InvalidFormat | ErrorCode::InvalidContext => error(-32602, "Invalid params"),
        _ => error(-32000, "Numera error"),
    };
    out["data"] = json!(e);
    out
}

fn invoke(q: &Envelope<'_>, gate: &Gate) -> Result<Value, Value> {
    let params = q.params.map(RawValue::get).unwrap_or("{}");
    let invalid = || error(-32602, "Invalid params");
    match q.method.as_str() {
        "convert" | "units" => {
            let input = if params.starts_with('[') {
                let [item] =
                    serde_json::from_str::<[&RawValue; 1]>(params).map_err(|_| invalid())?;
                item.get().as_bytes()
            } else {
                params.as_bytes()
            };
            if q.method == "units" {
                return lookup(input).map_err(application_error);
            }
            match crate::convert_json(input) {
                Response::Outcome(outcome) => Ok(json!(outcome)),
                Response::Failure { error: e, .. } => Err(application_error(e)),
            }
        }
        "health" | "catalog" | "schema" => {
            // The envelope check already guarantees an object or an array.
            if params[1..params.len() - 1]
                .bytes()
                .any(|b| !b.is_ascii_whitespace())
            {
                return Err(invalid());
            }
            Ok(match q.method.as_str() {
                "health" => health(),
                "catalog" => gate.catalog(),
                _ => crate::schemas(),
            })
        }
        _ => Err(error(-32601, "Method not found")),
    }
}

fn one(raw: &RawValue, gate: &Gate) -> Option<String> {
    let invalid = || Some(reply(None, Err(error(-32600, "Invalid Request"))));
    if !raw.get().starts_with('{') {
        return invalid();
    }
    let Ok(q) = serde_json::from_str::<Envelope>(raw.get()) else {
        return invalid();
    };
    if q.jsonrpc != "2.0"
        || q.id.is_some_and(|id| {
            id.get() != "null" && !matches!(id.get().as_bytes()[0], b'"' | b'-' | b'0'..=b'9')
        })
        || q.params.is_some_and(|p| !p.get().starts_with(['{', '[']))
    {
        return invalid();
    }
    let outcome = invoke(&q, gate);
    q.id.map(|id| reply(Some(id), outcome))
}

fn json_rpc(bytes: &[u8], gate: &Gate) -> Result<Option<String>, Error> {
    let Ok(raw) = serde_json::from_slice::<&RawValue>(bytes) else {
        return Ok(Some(reply(None, Err(error(-32700, "Parse error")))));
    };
    if !raw.get().starts_with('[') {
        return Ok(one(raw, gate));
    }
    let Ok(items) = serde_json::from_str::<Vec<&RawValue>>(raw.get()) else {
        return Ok(Some(reply(None, Err(error(-32700, "Parse error")))));
    };
    if items.is_empty() || !gate.settings.batch {
        return Ok(Some(reply(None, Err(error(-32600, "Invalid Request")))));
    }
    reserve(gate, items.len())?;
    let start = Instant::now();
    let mut replies = Vec::new();
    for item in items {
        if start.elapsed() >= limits::HTTP_TIME {
            return Err(Error::limit("http_time"));
        }
        if let Some(result) = one(item, gate) {
            replies.push(result);
        }
    }
    Ok((!replies.is_empty()).then(|| format!("[{}]", replies.join(","))))
}

fn json_lines(bytes: &[u8], gate: &Gate) -> Result<Option<String>, Error> {
    let lines: Vec<_> = bytes
        .split(|&b| b == b'\n')
        .filter(|s| !s.iter().all(u8::is_ascii_whitespace))
        .take(limits::BATCH_CALLS + 1)
        .collect();
    if lines.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidFormat,
            crate::tr().server_empty_batch(),
        ));
    }
    reserve(gate, lines.len())?;
    let start = Instant::now();
    let mut out = String::new();
    for line in lines {
        if start.elapsed() >= limits::HTTP_TIME {
            return Err(Error::limit("http_time"));
        }
        out.push_str(&encoded(crate::convert_json(line)));
        out.push('\n');
    }
    Ok(Some(out))
}

pub(super) fn encoded(response: Response) -> String {
    serde_json::to_string(&response).expect("serializable conversion response")
}

pub(super) fn message(bytes: &[u8], gate: &Gate) -> Result<Option<String>, Error> {
    #[derive(Deserialize)]
    struct RpcMarker {
        #[serde(rename = "jsonrpc")]
        _version: serde::de::IgnoredAny,
    }
    let first = bytes.iter().find(|c| !c.is_ascii_whitespace());
    if gate.settings.json_rpc
        && (first == Some(&b'[') || serde_json::from_slice::<RpcMarker>(bytes).is_ok())
    {
        json_rpc(bytes, gate)
    } else {
        Ok(Some(encoded(crate::convert_json(bytes))))
    }
}

async fn handle(work: Work, req: Request, ndjson: bool) -> HttpResponse {
    let bytes = match payload(req, ndjson).await {
        Ok(bytes) => bytes,
        Err(res) => return res,
    };
    let lang = work.lang;
    let gate = work.gate.clone();
    let action = if ndjson { json_lines } else { json_rpc };
    let result = work
        .run(move || action(&bytes, &gate))
        .await
        .and_then(|out| out);
    match result {
        Ok(Some(data)) => {
            let mime = if ndjson {
                "application/x-ndjson"
            } else {
                "application/json"
            };
            ([(header::CONTENT_TYPE, mime)], data).into_response()
        }
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(e) if e.field.as_deref() == Some("rate") => rate_error(lang),
        Err(e) => failure(
            match e.code {
                ErrorCode::LimitExceeded => StatusCode::PAYLOAD_TOO_LARGE,
                ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
                _ => StatusCode::BAD_REQUEST,
            },
            e,
        ),
    }
}

pub(super) async fn rpc(Extension(work): Extension<Work>, req: Request) -> HttpResponse {
    handle(work, req, false).await
}

pub(super) async fn batch(Extension(work): Extension<Work>, req: Request) -> HttpResponse {
    handle(work, req, true).await
}
