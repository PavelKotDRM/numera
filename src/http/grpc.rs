//! Protobuf bindings are produced from the schema shipped with the application.
use super::{Gate, Work};
use crate::{FloatPolicy, Input, Outcome, RULES_VERSION, Response, limits};
use tonic::{Request as Call, Response as Reply, Status};

pub mod proto {
    tonic::include_proto!("numera.v1");
}
use proto::{ConvertReply, ConvertRequest, Empty, HealthReply, JsonDocument, UnitsRequest};

pub(super) struct Api;

pub(super) fn service() -> proto::numera_server::NumeraServer<Api> {
    proto::numera_server::NumeraServer::new(Api)
        .max_decoding_message_size(limits::REQUEST_BYTES)
        .max_encoding_message_size(limits::RESPONSE_BYTES)
}

fn parse<T: std::str::FromStr>(input: &str, field: &'static str) -> Result<T, Status> {
    input.parse().map_err(|_| Status::invalid_argument(field))
}

impl TryFrom<ConvertRequest> for crate::Request {
    type Error = Status;

    fn try_from(q: ConvertRequest) -> Result<Self, Status> {
        use proto::convert_request::Input as Wire;
        let input = match q.input.ok_or_else(|| Status::invalid_argument("input"))? {
            Wire::Text(s) => Input::Text(s),
            Wire::Integer(n) => Input::Integer(n),
            Wire::F32(f32) => Input::F32 { f32 },
            Wire::F64(f64) => Input::F64 { f64 },
        };
        let float = if let Some(n) = q.fixed_places {
            Some(FloatPolicy::Fixed {
                places: n
                    .try_into()
                    .map_err(|_| Status::invalid_argument("fixed_places"))?,
            })
        } else if matches!(input, Input::F32 { .. } | Input::F64 { .. }) {
            Some(FloatPolicy::Shortest)
        } else {
            None
        };
        Ok(Self {
            input,
            locale: parse(&q.locale, "locale")?,
            kind: parse(&q.kind, "kind")?,
            ui_language: q
                .ui_language
                .as_deref()
                .map(|s| parse(s, "ui_language"))
                .transpose()?,
            form: parse(q.form.as_deref().unwrap_or("words"), "form")?,
            direction: parse(q.direction.as_deref().unwrap_or("render"), "direction")?,
            mode: parse(q.mode.as_deref().unwrap_or("source"), "mode")?,
            syntax: q
                .syntax
                .as_deref()
                .map(|s| parse(s, "syntax"))
                .transpose()?,
            context: q.context.into_iter().collect(),
            float,
            dictionaries: if q.dictionaries_json.is_empty() {
                Vec::new()
            } else {
                serde_json::from_slice(&q.dictionaries_json)
                    .map_err(|_| Status::invalid_argument("dictionaries_json"))?
            },
        })
    }
}

impl From<crate::Notation> for proto::Notation {
    fn from(n: crate::Notation) -> Self {
        Self {
            latex: n.latex,
            mathml: n.mathml,
            content_mathml: n.content_mathml,
            unicode: n.unicode,
        }
    }
}

fn encode(value: &impl serde::Serialize) -> Result<Vec<u8>, Status> {
    serde_json::to_vec(value).map_err(|_| Status::internal("serialization"))
}

fn conversion(reply: Response) -> Result<ConvertReply, Status> {
    use proto::convert_reply::Result as Item;
    let result = match reply {
        Response::Outcome(Outcome::Complete(output)) => {
            let evaluation = match output.evaluation {
                Some(e) => Some(proto::Evaluation {
                    approximate: e.approximate,
                    ast_json: encode(&e.ast)?,
                    notation: Some(e.notation.into()),
                    words: e.words,
                }),
                None => None,
            };
            Item::Complete(Box::new(proto::Complete {
                text: output.text,
                value: output.value,
                source: output.source,
                notation: output.notation.map(Into::into),
                ast_json: output
                    .ast
                    .as_ref()
                    .map(encode)
                    .transpose()?
                    .unwrap_or_default(),
                evaluation,
                alternatives: output
                    .alternatives
                    .into_iter()
                    .map(|a| proto::Alternative {
                        label: a.label,
                        text: a.text,
                    })
                    .collect(),
                applied_context: output.applied_context.into_iter().collect(),
                rules: output.rules,
            }))
        }
        Response::Outcome(Outcome::NeedsContext {
            fields,
            applied_context,
            ..
        }) => Item::NeedsContext(proto::NeedsContext {
            fields: fields
                .into_iter()
                .map(|f| proto::FieldRequest {
                    field: f.field,
                    reason: f.reason,
                    allowed: f.allowed,
                    examples: f.examples,
                })
                .collect(),
            applied_context: applied_context.into_iter().collect(),
        }),
        Response::Failure { error, .. } => Item::Error(proto::Failure {
            code: error.code.as_str().into(),
            message: error.message,
            field: error.field,
            candidates: error
                .candidates
                .into_iter()
                .map(|c| proto::Candidate {
                    value: c.value,
                    reason: c.reason,
                    context: c.context.into_iter().collect(),
                })
                .collect(),
        }),
    };
    Ok(ConvertReply {
        rules_version: RULES_VERSION.into(),
        result: Some(result),
    })
}

async fn run<T: Send + 'static, R: Send + 'static>(
    request: Call<T>,
    operation: impl FnOnce(T, &Gate) -> Result<R, Status> + Send + 'static,
) -> Result<Reply<R>, Status> {
    let (.., mut extensions, input) = request.into_parts();
    let work = extensions
        .remove::<Work>()
        .ok_or_else(|| Status::internal("request guard"))?;
    let gate = work.gate.clone();
    let reply = work
        .run(move || operation(input, &gate))
        .await
        .map_err(|e| Status::internal(e.message))??;
    Ok(Reply::new(reply))
}

#[tonic::async_trait]
impl proto::numera_server::Numera for Api {
    async fn convert(&self, req: Call<ConvertRequest>) -> Result<Reply<ConvertReply>, Status> {
        run(req, |q, _| {
            conversion(crate::convert(&q.try_into()?).into())
        })
        .await
    }

    async fn health(&self, _: Call<Empty>) -> Result<Reply<HealthReply>, Status> {
        Ok(Reply::new(HealthReply {
            status: "ok".into(),
            rules_version: RULES_VERSION.into(),
        }))
    }

    async fn units(&self, req: Call<UnitsRequest>) -> Result<Reply<JsonDocument>, Status> {
        run(req, |q, _| {
            let locale = parse(&q.locale, "locale")?;
            let offset = q
                .offset
                .try_into()
                .map_err(|_| Status::invalid_argument("offset"))?;
            let page = crate::unit_page(locale, &q.query, offset)
                .map_err(|e| Status::resource_exhausted(e.message))?;
            Ok(JsonDocument {
                json: encode(&page)?,
            })
        })
        .await
    }

    async fn schema(&self, req: Call<Empty>) -> Result<Reply<JsonDocument>, Status> {
        run(req, |_, _| {
            Ok(JsonDocument {
                json: encode(&crate::schemas())?,
            })
        })
        .await
    }

    async fn catalog(&self, req: Call<Empty>) -> Result<Reply<JsonDocument>, Status> {
        run(req, |_, gate| {
            Ok(JsonDocument {
                json: encode(&gate.catalog())?,
            })
        })
        .await
    }
}
