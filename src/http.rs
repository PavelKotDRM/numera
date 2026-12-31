//! Shared authentication, admission control and deadlines for the server transports.
use crate::{Error, ErrorCode, Outcome, RULES_VERSION, Response, UiLanguage, limits};
use axum::{
    Extension, Json, Router,
    body::{Body, Bytes, to_bytes},
    extract::{Request, State},
    http::{HeaderValue, StatusCode, Version, header},
    middleware::{self, Next},
    response::{IntoResponse, Response as HttpResponse},
    routing::{get, post},
};
use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};
use subtle::ConstantTimeEq;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

mod calls;
mod channels;
mod config;
mod grpc;
mod local;
mod server;
pub use config::{Settings, address, create_token_file, generate_token, variable};
pub use grpc::proto;
pub use server::{RunningServer, ServerStats};

struct Window {
    start: Instant,
    used: usize,
}

struct Gate {
    settings: Settings,
    token: Option<String>,
    rate: Mutex<Window>,
    active: Arc<Semaphore>,
    connections: Arc<Semaphore>,
    sessions: Arc<Semaphore>,
    calls: AtomicU64,
    denied: AtomicU64,
    limited: AtomicU64,
}

impl Gate {
    fn new(settings: &Settings, token: Option<String>) -> Result<Arc<Self>, Error> {
        if token.is_none() && (settings.external() || settings.require_token) {
            let message = if settings.external() {
                crate::tr().token_external()
            } else {
                crate::tr().server_token_missing()
            };
            return Err(Error::new(ErrorCode::InvalidContext, message));
        }
        if token.as_deref().is_some_and(|s| {
            !(32..=256).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_graphic())
        }) {
            return Err(Error::new(
                ErrorCode::InvalidContext,
                crate::tr().token_length(),
            ));
        }
        Ok(Arc::new(Self {
            settings: settings.clone(),
            token,
            rate: Mutex::new(Window {
                start: Instant::now(),
                used: 0,
            }),
            active: Arc::new(Semaphore::new(settings.max_in_flight)),
            connections: Arc::new(Semaphore::new(settings.max_connections)),
            sessions: Arc::new(Semaphore::new(settings.max_connections)),
            calls: AtomicU64::default(),
            denied: AtomicU64::default(),
            limited: AtomicU64::default(),
        }))
    }

    fn catalog(&self) -> serde_json::Value {
        let mut catalog = crate::catalog();
        let limits = &mut catalog["limits"];
        limits["rate"] = self.settings.rate_per_minute.into();
        limits["concurrency"] = self.settings.max_in_flight.into();
        limits["max_connections"] = self.settings.max_connections.into();
        limits["idle_seconds"] = self.settings.idle_seconds.into();
        if !self.settings.batch {
            limits["batch_calls"] = 0.into();
        }
        catalog
    }

    /// The envelope costs one call. Charge the rest of a batch before executing any item.
    fn charge(&self, n: usize) -> bool {
        if n == 0 {
            return true;
        }
        self.calls.fetch_add(n as u64, Relaxed);
        let Ok(mut window) = self.rate.lock() else {
            return false;
        };
        if window.start.elapsed() >= limits::RATE_WINDOW {
            window.start = Instant::now();
            window.used = 0;
        }
        if n > self.settings.rate_per_minute - window.used {
            self.limited.fetch_add(n as u64, Relaxed);
            return false;
        }
        window.used += n;
        true
    }

    fn authorized(&self, header: Option<&str>) -> bool {
        let Some(token) = &self.token else {
            return true;
        };
        let ok = header
            .and_then(|v| v.split_once(' '))
            .is_some_and(|(scheme, s)| {
                scheme.eq_ignore_ascii_case("Bearer")
                    && bool::from(token.as_bytes().ct_eq(s.as_bytes()))
            });
        if !ok {
            self.denied.fetch_add(1, Relaxed);
        }
        ok
    }

    fn acquire(self: &Arc<Self>, lang: UiLanguage) -> Result<Work, Error> {
        let permit = self.active.clone().try_acquire_owned().map_err(|_| {
            self.limited.fetch_add(1, Relaxed);
            lang.with_current(|| Error::limit("concurrency"))
        })?;
        Ok(Work {
            gate: self.clone(),
            lang,
            _permit: Arc::new(permit),
        })
    }
}

/// A blocking conversion can outlive a disconnected client. Retain its slot
/// until the actual work finishes, including after an HTTP timeout.
#[derive(Clone)]
struct Work {
    gate: Arc<Gate>,
    lang: UiLanguage,
    _permit: Arc<OwnedSemaphorePermit>,
}

impl Work {
    async fn run<T: Send + 'static>(
        self,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Error> {
        let lang = self.lang;
        tokio::task::spawn_blocking(move || {
            let result = lang.with_current(job);
            drop(self);
            result
        })
        .await
        .map_err(|_| Error::new(ErrorCode::Internal, lang.interrupted()))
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

fn rate_error(lang: UiLanguage) -> HttpResponse {
    let mut res = limited(lang, StatusCode::TOO_MANY_REQUESTS, "rate");
    res.headers_mut().insert(
        header::RETRY_AFTER,
        HeaderValue::from(limits::RATE_WINDOW.as_secs()),
    );
    res
}

async fn guard(State(gate): State<Arc<Gate>>, req: Request, next: Next) -> HttpResponse {
    let grpc = gate.settings.grpc
        && req.uri().path().starts_with("/numera.v1.Numera/")
        && req.version() == Version::HTTP_2;
    let mut res = checked(gate, req, next).await;
    if grpc && !res.status().is_success() {
        let status = match res.status() {
            StatusCode::UNAUTHORIZED => tonic::Status::unauthenticated("Bearer"),
            StatusCode::REQUEST_TIMEOUT => tonic::Status::deadline_exceeded("http_time"),
            StatusCode::TOO_MANY_REQUESTS | StatusCode::PAYLOAD_TOO_LARGE => {
                tonic::Status::resource_exhausted("limit")
            }
            StatusCode::UNSUPPORTED_MEDIA_TYPE => tonic::Status::invalid_argument("content-type"),
            _ => tonic::Status::unimplemented("method"),
        };
        let mut reply = status.into_http::<Body>();
        for name in [header::RETRY_AFTER, header::WWW_AUTHENTICATE] {
            if let Some(value) = res.headers_mut().remove(&name) {
                reply.headers_mut().insert(name, value);
            }
        }
        res = reply;
    }
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    res
}

async fn checked(gate: Arc<Gate>, mut req: Request, next: Next) -> HttpResponse {
    let lang = language(&req);
    if !gate.charge(1) {
        return rate_error(lang);
    }
    if let Some(version) = req.extensions().get::<Version>()
        && *version != req.version()
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let mut auth = req.headers().get_all(header::AUTHORIZATION).iter();
    let value = auth
        .next()
        .and_then(|v| v.to_str().ok())
        .filter(|_| auth.next().is_none());
    if !gate.authorized(value) {
        let mut res = failure(
            StatusCode::UNAUTHORIZED,
            Error::new(ErrorCode::Unauthorized, lang.bearer_required()),
        );
        res.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        return res;
    }
    if gate.settings.grpc && req.uri().path().starts_with("/numera.v1.Numera/") {
        if req.method() != axum::http::Method::POST
            || req.version() != Version::HTTP_2
            || !media_type(&req, &["application/grpc", "application/grpc+proto"])
        {
            return failure(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Error::new(ErrorCode::InvalidFormat, lang.server_grpc()),
            );
        }
        // A unary RPC has one 5-byte prefix. Bound the entire body as well
        // as the decoded message, including invalid or extra frames.
        let (head, body) = req.into_parts();
        req = Request::from_parts(
            head,
            Body::new(http_body_util::Limited::new(
                body,
                limits::REQUEST_BYTES + 5,
            )),
        );
    }
    let work = match gate.acquire(lang) {
        Ok(work) => work,
        Err(e) => return failure(StatusCode::TOO_MANY_REQUESTS, e),
    };
    req.extensions_mut().insert(work.clone());
    tokio::time::timeout(limits::HTTP_TIME, next.run(req))
        .await
        .unwrap_or_else(|_| limited(lang, StatusCode::REQUEST_TIMEOUT, "http_time"))
}

fn media_type(req: &Request, types: &[&str]) -> bool {
    let mut values = req.headers().get_all(header::CONTENT_TYPE).iter();
    values
        .next()
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(';').next())
        .is_some_and(|s| types.iter().any(|t| s.trim().eq_ignore_ascii_case(t)))
        && values.next().is_none()
}

async fn payload(req: Request<Body>, ndjson: bool) -> Result<Bytes, HttpResponse> {
    let lang = language(&req);
    let valid = if ndjson {
        media_type(&req, &["application/x-ndjson", "application/jsonl"])
    } else {
        media_type(&req, &["application/json"])
    };
    if !valid {
        return Err(failure(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Error::new(
                ErrorCode::InvalidFormat,
                if ndjson {
                    lang.server_ndjson()
                } else {
                    lang.json_required()
                },
            ),
        ));
    }
    to_bytes(req.into_body(), limits::REQUEST_BYTES)
        .await
        .map_err(|_| limited(lang, StatusCode::PAYLOAD_TOO_LARGE, "request_bytes"))
}

fn lookup(bytes: &[u8]) -> Result<serde_json::Value, Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Lookup {
        locale: crate::Locale,
        #[serde(default)]
        query: String,
        #[serde(default)]
        offset: usize,
    }
    if bytes.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
        return Err(Error::new(
            ErrorCode::InvalidFormat,
            crate::tr().json_object_required(),
        ));
    }
    let q: Lookup = serde_json::from_slice(bytes).map_err(|e| crate::api::json_error(&e))?;
    crate::unit_page(q.locale, &q.query, q.offset)
}

async fn unit_lookup(Extension(work): Extension<Work>, req: Request) -> HttpResponse {
    let bytes = match payload(req, false).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    match work.run(move || lookup(&bytes)).await {
        Ok(Ok(page)) => Json(page).into_response(),
        Ok(Err(e)) if e.code == ErrorCode::LimitExceeded => {
            failure(StatusCode::PAYLOAD_TOO_LARGE, e)
        }
        Ok(Err(e)) => failure(StatusCode::BAD_REQUEST, e),
        Err(e) => failure(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

async fn convert(Extension(work): Extension<Work>, req: Request) -> HttpResponse {
    let bytes = match payload(req, false).await {
        Ok(bytes) => bytes,
        Err(reply) => return reply,
    };
    let reply = match work.run(move || crate::convert_json(&bytes)).await {
        Ok(reply) => reply,
        Err(e) => return failure(StatusCode::INTERNAL_SERVER_ERROR, e),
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

/// HTTP routes with the default limits. Embedders provide the listener and TLS.
pub fn router(bind: SocketAddr, token: Option<String>) -> Result<Router, Error> {
    let settings = Settings {
        bind: Some(bind),
        ..Settings::default()
    };
    Ok(routes(Gate::new(&settings, token)?))
}

fn health() -> serde_json::Value {
    serde_json::json!({"status":"ok","rules_version":RULES_VERSION})
}

fn routes(state: Arc<Gate>) -> Router {
    let mut router = Router::new();
    if state.settings.grpc {
        router = router.route_service("/numera.v1.Numera/{method}", grpc::service());
    }
    if state.settings.json_rpc {
        router = router.route("/v1/rpc", post(calls::rpc));
    }
    if state.settings.batch {
        router = router.route("/v1/batch", post(calls::batch));
    }
    if state.settings.websocket {
        router = router.route("/v1/ws", get(channels::upgrade));
    }
    router
        .route("/health", get(|| async { Json(health()) }))
        .route("/v1/convert", post(convert))
        .route("/v1/units", post(unit_lookup))
        .route("/v1/schema", get(|| async { Json(crate::schemas()) }))
        .route(
            "/v1/catalog",
            get(|Extension(work): Extension<Work>| async move {
                Json(work.lang.with_current(|| work.gate.catalog()))
            }),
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
        .layer(middleware::from_fn_with_state(state, guard))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn concurrent_requests_timeout_and_permits_are_released() {
        let gate = Gate::new(&Settings::default(), None).unwrap();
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
