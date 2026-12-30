//! Loopback-first HTTP transport. All conversions use the public library entry point.
use crate::{Error, ErrorCode, Outcome, RULES_VERSION, Response, UiLanguage, limits};
use axum::{
    Json, Router,
    body::{Body, Bytes, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response as HttpResponse},
    routing::{get, post},
};
use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Instant,
};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

struct Window {
    start: Instant,
    used: usize,
}
struct Gate {
    token: Option<String>,
    rate: Mutex<Window>,
    active: Semaphore,
}

impl Gate {
    fn allow(&self) -> bool {
        let Ok(mut window) = self.rate.lock() else {
            return false;
        };
        if window.start.elapsed() >= limits::RATE_WINDOW {
            window.start = Instant::now();
            window.used = 0;
        }
        if window.used >= limits::RATE {
            return false;
        }
        window.used += 1;
        true
    }

    fn authorized(&self, req: &Request) -> bool {
        let Some(token) = &self.token else {
            return true;
        };
        req.headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .is_some_and(|s| bool::from(token.as_bytes().ct_eq(s.as_bytes())))
    }
}

fn failure(status: StatusCode, e: Error) -> HttpResponse {
    (status, Json(Response::from(Err(e)))).into_response()
}
// Resolve the transport preference before awaiting. Never hold a scoped
// synchronous locale across an await or another thread's work.
fn language(req: &Request) -> UiLanguage {
    let mut best = UiLanguage::default();
    let mut weight = 0.0;
    if let Some(ranges) = req
        .headers()
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok())
    {
        for range in ranges.split(',').take(32) {
            let (tag, q) = if let Some((tag, raw)) = range.split_once(';') {
                let Some(q) = raw
                    .trim()
                    .strip_prefix("q=")
                    .and_then(|v| v.parse::<f32>().ok())
                else {
                    continue;
                };
                (tag, q)
            } else {
                (range, 1.)
            };
            if q > weight
                && q <= 1.
                && let Some(l) = UiLanguage::matching(tag.trim())
            {
                best = l;
                weight = q;
            }
        }
    }
    best
}

fn limited(lang: UiLanguage, status: StatusCode, key: &str) -> HttpResponse {
    failure(status, lang.with_current(|| Error::limit(key)))
}

async fn guard(State(gate): State<Arc<Gate>>, req: Request, next: Next) -> HttpResponse {
    let lang = language(&req);
    if !gate.allow() {
        let mut res = limited(lang, StatusCode::TOO_MANY_REQUESTS, "rate");
        res.headers_mut().insert(
            header::RETRY_AFTER,
            HeaderValue::from(limits::RATE_WINDOW.as_secs()),
        );
        return res;
    }
    if !gate.authorized(&req) {
        let mut res = failure(
            StatusCode::UNAUTHORIZED,
            Error::new(ErrorCode::Unauthorized, lang.bearer_required()),
        );
        res.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return res;
    }
    let Ok(_permit) = gate.active.try_acquire() else {
        return limited(lang, StatusCode::TOO_MANY_REQUESTS, "concurrency");
    };
    let mut res = tokio::time::timeout(limits::HTTP_TIME, next.run(req))
        .await
        .unwrap_or_else(|_| limited(lang, StatusCode::REQUEST_TIMEOUT, "http_time"));
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    res
}

async fn json_body(req: Request<Body>) -> Result<Bytes, HttpResponse> {
    let lang = language(&req);
    let json = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return Err(failure(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Error::new(ErrorCode::InvalidFormat, lang.json_required()),
        ));
    }
    to_bytes(req.into_body(), limits::REQUEST_BYTES)
        .await
        .map_err(|_| limited(lang, StatusCode::PAYLOAD_TOO_LARGE, "request_bytes"))
}

async fn unit_lookup(req: Request<Body>) -> HttpResponse {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lookup {
        locale: crate::Locale,
        #[serde(default)]
        query: String,
        #[serde(default)]
        offset: usize,
    }
    let lang = language(&req);
    let bytes = match json_body(req).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    if bytes.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
        return failure(
            StatusCode::BAD_REQUEST,
            Error::new(ErrorCode::InvalidFormat, lang.json_object_required()),
        );
    }
    let lookup = match serde_json::from_slice::<Lookup>(&bytes) {
        Ok(request) => request,
        Err(e) => {
            return failure(
                StatusCode::BAD_REQUEST,
                lang.with_current(|| crate::api::json_error(&e)),
            );
        }
    };
    match tokio::task::spawn_blocking(move || {
        lang.with_current(|| crate::unit_page(lookup.locale, &lookup.query, lookup.offset))
    })
    .await
    {
        Ok(Ok(page)) => Json(page).into_response(),
        Ok(Err(e)) => failure(StatusCode::PAYLOAD_TOO_LARGE, e),
        Err(_) => failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            Error::new(ErrorCode::Internal, lang.interrupted()),
        ),
    }
}

async fn convert(req: Request<Body>) -> HttpResponse {
    let lang = language(&req);
    let bytes = match json_body(req).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    let Ok(reply) =
        tokio::task::spawn_blocking(move || lang.with_current(|| crate::convert_json(&bytes)))
            .await
    else {
        return failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            Error::new(ErrorCode::Internal, lang.interrupted()),
        );
    };
    let status = match &reply {
        Response::Outcome(Outcome::Complete(_) | Outcome::NeedsContext { .. }) => StatusCode::OK,
        Response::Failure { error, .. } => match error.code {
            ErrorCode::Conflict | ErrorCode::Ambiguous => StatusCode::CONFLICT,
            ErrorCode::LimitExceeded => StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::InvalidFormat => StatusCode::BAD_REQUEST,
            ErrorCode::Unauthorized => StatusCode::UNAUTHORIZED,
            ErrorCode::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            _ => StatusCode::UNPROCESSABLE_ENTITY,
        },
    };
    (status, Json(reply)).into_response()
}

/// Refuse accidental public binding without authentication. Deploy behind a TLS proxy.
pub fn router(bind: SocketAddr, token: Option<String>) -> Result<Router, Error> {
    if !bind.ip().is_loopback() && token.is_none() {
        return Err(Error::new(
            ErrorCode::InvalidContext,
            crate::tr().token_external(),
        ));
    }
    if token
        .as_deref()
        .is_some_and(|s| s.len() < 32 || s.len() > 256 || !s.bytes().all(|b| b.is_ascii_graphic()))
    {
        return Err(Error::new(
            ErrorCode::InvalidContext,
            crate::tr().token_length(),
        ));
    }
    let state = Arc::new(Gate {
        token,
        rate: Mutex::new(Window {
            start: Instant::now(),
            used: 0,
        }),
        active: Semaphore::new(limits::IN_FLIGHT),
    });
    Ok(Router::new()
        .route(
            "/health",
            get(|| async {
                Json(serde_json::json!({"status":"ok","rules_version":RULES_VERSION}))
            }),
        )
        .route("/v1/convert", post(convert))
        .route("/v1/units", post(unit_lookup))
        .route("/v1/schema", get(|| async { Json(crate::schemas()) }))
        .route(
            "/v1/catalog",
            get(|req: Request| async move { Json(language(&req).with_current(crate::catalog)) }),
        )
        .fallback(|req: Request| async move {
            failure(
                StatusCode::NOT_FOUND,
                Error::new(ErrorCode::Unsupported, language(&req).unknown_route()),
            )
        })
        .method_not_allowed_fallback(|req: Request| async move {
            failure(
                StatusCode::METHOD_NOT_ALLOWED,
                Error::new(ErrorCode::Unsupported, language(&req).unknown_method()),
            )
        })
        .layer(middleware::from_fn_with_state(state, guard)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn concurrent_requests_timeout_and_permits_are_released() {
        let gate = Arc::new(Gate {
            token: None,
            rate: Mutex::new(Window {
                start: Instant::now(),
                used: 0,
            }),
            active: Semaphore::new(limits::IN_FLIGHT),
        });
        let app = Router::new()
            .route("/", get(std::future::pending::<()>))
            .layer(middleware::from_fn_with_state(gate.clone(), guard));
        let mut permits = gate
            .active
            .acquire_many(limits::IN_FLIGHT as u32)
            .await
            .unwrap();
        for (status, field) in [
            (StatusCode::TOO_MANY_REQUESTS, "concurrency"),
            (StatusCode::REQUEST_TIMEOUT, "http_time"),
        ] {
            if field == "http_time" {
                drop(permits.split(1).unwrap());
            }
            let res = app
                .clone()
                .oneshot(Request::new(Body::empty()))
                .await
                .unwrap();
            assert_eq!(res.status(), status);
            let bytes = to_bytes(res.into_body(), limits::RESPONSE_BYTES)
                .await
                .unwrap();
            let Response::Failure { error, .. } = serde_json::from_slice(&bytes).unwrap() else {
                panic!()
            };
            assert_eq!(error.code, ErrorCode::LimitExceeded);
            assert_eq!(error.field.as_deref(), Some(field));
        }
        assert_eq!(gate.active.available_permits(), 1);
        drop(permits);
        assert_eq!(gate.active.available_permits(), limits::IN_FLIGHT);
    }
}
