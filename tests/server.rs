#![cfg(feature = "http")]
use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    http::{Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper_util::rt::{TokioExecutor, TokioIo};
use numera::{
    RULES_VERSION,
    http::{RunningServer, Settings, create_token_file, generate_token, proto, router},
    limits,
};
use prost::Message as _;
use serde_json::{Value, json};
use std::{fs, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    net::TcpStream,
    time::timeout,
};
use tokio_rustls::{
    TlsConnector,
    client::TlsStream,
    rustls::{
        ClientConfig, RootCertStore,
        pki_types::{PrivatePkcs8KeyDer, ServerName},
    },
};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use tower::ServiceExt;

const Q: &str = r#"{"locale":"en-US","kind":"integer","input":"42"}"#;
const TOKEN: &str = "0123456789abcdef0123456789abcdef";
const AUTH: &str = "Bearer 0123456789abcdef0123456789abcdef";
const WAIT: Duration = Duration::from_secs(10);

fn settings() -> Settings {
    Settings {
        bind: Some(([127, 0, 0, 1], 0).into()),
        ..Settings::default()
    }
}

fn endpoint(server: &RunningServer, scheme: &str) -> SocketAddr {
    server
        .endpoints()
        .iter()
        .find_map(|s| s.strip_prefix(scheme))
        .unwrap()
        .parse()
        .unwrap()
}

async fn post(
    app: &Router,
    path: &str,
    mime: &str,
    body: impl Into<Body>,
    token: &str,
) -> (StatusCode, String) {
    let request = Request::post(path)
        .header("content-type", mime)
        .header("authorization", token)
        .body(body.into())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["x-content-type-options"], "nosniff");
    if status == StatusCode::TOO_MANY_REQUESTS {
        assert_eq!(response.headers()["retry-after"], "60");
    }
    let bytes = to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[tokio::test]
async fn rpc_ids_notifications_errors_and_raw_parameters() {
    let app = router(settings().bind.unwrap(), Some(TOKEN.into())).unwrap();
    for (input, expected) in [
        ("{".to_owned(), -32700),
        ("[]".to_owned(), -32600),
        (r#"{"jsonrpc":"1.0","method":"health","id":4}"#.into(), -32600),
        (r#"{"jsonrpc":"2.0","method":"health","id":true}"#.into(), -32600),
        (r#"{"jsonrpc":"2.0","method":"health","params":[1],"id":1}"#.into(), -32602),
        (r#"{"jsonrpc":"2.0","method":"other","id":0}"#.into(), -32601),
        (r#"{"jsonrpc":"2.0","method":"convert","id":1,"params":{"locale":"ru-RU","locale":"en-US","kind":"integer","input":42}}"#.into(), -32602),
    ] {
        let (code, response) = post(&app, "/v1/rpc", "application/json", input, AUTH).await;
        assert_eq!(code, StatusCode::OK);
        let v: Value = serde_json::from_str(&response).unwrap();
        assert_eq!(v["error"]["code"], expected, "{response}");
        assert_eq!(v["jsonrpc"], "2.0");
        assert!(v.get("result").is_none());
    }
    let notification = r#"{"jsonrpc":"2.0","method":"health"}"#;
    for body in [
        notification.to_owned(),
        format!("[{notification},{notification}]"),
    ] {
        assert_eq!(
            post(&app, "/v1/rpc", "application/json", body, AUTH).await,
            (StatusCode::NO_CONTENT, String::new())
        );
    }
    let request = format!(
        r#"[{notification},{{"jsonrpc":"2.0","method":"convert","params":[{Q}],"id":"abc"}},42,{{"jsonrpc":"2.0","method":"health","id":null}}]"#
    );
    let (_, response) = post(&app, "/v1/rpc", "application/json", request, AUTH).await;
    let v: Vec<Value> = serde_json::from_str(&response).unwrap();
    assert_eq!(v.len(), 3);
    assert_eq!(v[0]["id"], "abc");
    assert_eq!(v[0]["result"]["text"], "forty-two");
    assert_eq!(v[1]["error"]["code"], -32600);
    assert_eq!(v[2].get("id"), Some(&Value::Null));
    assert_eq!(v[2]["result"]["rules_version"], RULES_VERSION);
    let req = r#"{"jsonrpc":"2.0","method":"units","params":{"locale":"en-US","query":"km"},"id":184467440737095516161}"#;
    let (_, response) = post(&app, "/v1/rpc", "application/json", req, AUTH).await;
    assert!(
        response.contains(r#""id":184467440737095516161"#),
        "{response}"
    );
    assert!(response.contains(r#""items":"#));
    assert_eq!(
        post(&app, "/v1/rpc", "application/json", Q, "").await.0,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn json_lines_are_bounded_and_each_operation_counts() {
    let app = router(settings().bind.unwrap(), None).unwrap();
    let mime = "application/x-ndjson; charset=UTF-8";
    let path = "/v1/batch";
    let (status, body) = post(&app, path, mime, format!("{Q}\r\n\n{{\n{Q}\n"), "").await;
    assert_eq!(status, StatusCode::OK);
    let values: Vec<Value> = body
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(values.len(), 3);
    assert_eq!(values[0]["text"], "forty-two");
    assert_eq!(values[1]["error"]["code"], "invalid_format");
    assert_eq!(values[0], values[2]);
    assert!(body.ends_with('\n'));
    for (mime, input, expected) in [
        (
            "application/json",
            Q.into(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (mime, "\n".into(), StatusCode::BAD_REQUEST),
        (
            mime,
            format!("{Q}\n").repeat(17),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (
            mime,
            "x".repeat(limits::REQUEST_BYTES + 1),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ] {
        assert_eq!(post(&app, path, mime, input, "").await.0, expected);
    }
    let app = router(settings().bind.unwrap(), None).unwrap();
    for _ in 0..3 {
        assert_eq!(
            post(&app, path, mime, format!("{Q}\n").repeat(16), "")
                .await
                .0,
            StatusCode::OK
        );
    }
    let rpc = json!({"jsonrpc":"2.0","method":"health","id":1});
    let calls = serde_json::to_string(&vec![rpc; 13]).unwrap();
    assert_eq!(
        post(&app, "/v1/rpc", "application/json", calls, "").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[test]
fn config_files_and_credentials_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("settings.json");
    let file = dir.path().join("access.token");
    let mut s = settings();
    s.bind = Some("0.0.0.0:0".parse().unwrap());
    assert!(s.check(None).is_err());
    assert!(s.check(Some("x")).is_err());
    s.check(Some(TOKEN)).unwrap();
    s.tcp_bind = s.bind;
    assert!(s.check(Some(TOKEN)).is_err());
    s.tcp_bind = None;
    create_token_file(&file).unwrap();
    assert!(create_token_file(&file).is_err());
    let token = fs::read_to_string(&file).unwrap();
    assert_eq!(token.trim().len(), 64);
    assert_ne!(token.trim(), generate_token().unwrap());
    s.token_file = Some(file.clone());
    s.check(None).unwrap();
    assert!(s.check(Some(TOKEN)).is_err());
    s.save(&config, false).unwrap();
    assert!(s.save(&config, false).is_err());
    assert!(!fs::read_to_string(&config).unwrap().contains(token.trim()));
    assert_eq!(s, Settings::load(&config).unwrap());
    fs::write(&config, r#"{"token_file":"access.token"}"#).unwrap();
    Settings::load(&config).unwrap().check(None).unwrap();
    fs::write(&config, r#"{"token":"not accepted"}"#).unwrap();
    assert!(Settings::load(&config).is_err());
    for origin in [
        "*",
        "https://*.test",
        "http://localhost/path",
        "http://user@localhost",
    ] {
        s.ws_origins = vec![origin.to_owned()];
        assert!(s.check(None).is_err(), "{origin}");
    }
    s.ws_origins.clear();
    s.max_in_flight = 0;
    assert!(s.check(None).is_err());
    s.max_in_flight = 1;
    s.tls_cert = Some(file.clone());
    assert!(s.check(None).is_err());
    s.tls_key = Some(file);
    assert!(s.check(None).is_err());
}

async fn http1<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    path: &str,
    auth: &str,
) -> std::io::Result<String> {
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAuthorization: {auth}\r\n\r\n"
    );
    stream.write_all(req.as_bytes()).await?;
    let mut reply = String::new();
    timeout(WAIT, stream.read_to_string(&mut reply)).await??;
    Ok(reply)
}

#[tokio::test]
async fn catalog_reports_the_active_limits_without_revealing_credentials() {
    let config = Settings {
        rate_per_minute: 170,
        max_connections: 9,
        max_in_flight: 5,
        idle_seconds: 18,
        batch: false,
        ..settings()
    };
    let server = RunningServer::start(&config, Some(TOKEN)).unwrap();
    let stream = TcpStream::connect(endpoint(&server, "http://"))
        .await
        .unwrap();
    let response = http1(stream, "/v1/catalog", AUTH).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    let (_, body) = response.split_once("\r\n\r\n").unwrap();
    assert!(!body.contains(TOKEN));
    let catalog: Value = serde_json::from_str(body).unwrap();
    let limits = &catalog["limits"];
    assert_eq!(limits["rate"], 170);
    assert_eq!(limits["concurrency"], 5);
    assert_eq!(limits["max_connections"], 9);
    assert_eq!(limits["idle_seconds"], 18);
    assert_eq!(limits["batch_calls"], 0);
    server.stop().unwrap();
}

#[tokio::test]
async fn failed_restart_restores_the_original_configuration() {
    let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut server = RunningServer::start(&settings(), Some(TOKEN)).unwrap();
    let mut next = settings();
    next.bind = Some(blocker.local_addr().unwrap());
    assert!(server.restart(&next, None).is_err());
    let addr = endpoint(&server, "http://");
    let reply = http1(TcpStream::connect(addr).await.unwrap(), "/health", "")
        .await
        .unwrap();
    assert!(reply.starts_with("HTTP/1.1 401"), "{reply}");
    assert_eq!(server.stats().unauthorized, 1);
    next.bind = None;
    assert!(server.restart(&next, None).is_err());
    assert_eq!(addr, endpoint(&server, "http://"));
    let reply = http1(TcpStream::connect(addr).await.unwrap(), "/health", AUTH)
        .await
        .unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"));
    server.stop().unwrap();
    assert!(TcpStream::connect(addr).await.is_err());
}

struct Certificates {
    _dir: tempfile::TempDir,
    config: Settings,
    trust: RootCertStore,
    identity: rcgen::CertifiedKey<rcgen::KeyPair>,
}

impl Certificates {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let server = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let cert = dir.path().join("cert.pem");
        let key = dir.path().join("key.pem");
        fs::write(&cert, server.cert.pem()).unwrap();
        fs::write(&key, server.signing_key.serialize_pem()).unwrap();
        let mut trust = RootCertStore::empty();
        trust.add(server.cert.der().clone()).unwrap();
        let config = Settings {
            tls_cert: Some(cert),
            tls_key: Some(key),
            ..settings()
        };
        let identity = rcgen::generate_simple_self_signed(vec!["client".into()]).unwrap();
        Self {
            _dir: dir,
            config,
            trust,
            identity,
        }
    }

    fn require_client(&mut self) {
        use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let key = KeyPair::generate().unwrap();
        let ca = self._dir.path().join("ca.pem");
        fs::write(&ca, params.self_signed(&key).unwrap().pem()).unwrap();
        let issuer = Issuer::new(params, key);
        self.identity.cert = CertificateParams::new(vec!["client".into()])
            .unwrap()
            .signed_by(&self.identity.signing_key, &issuer)
            .unwrap();
        self.config.tls_client_ca = Some(ca);
    }

    async fn tls(
        &self,
        addr: SocketAddr,
        alpn: &[u8],
        client: bool,
    ) -> std::io::Result<TlsStream<TcpStream>> {
        let provider = tokio_rustls::rustls::crypto::aws_lc_rs::default_provider();
        let builder = ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(self.trust.clone());
        let mut config = if client {
            let key = PrivatePkcs8KeyDer::from(self.identity.signing_key.serialize_der());
            builder
                .with_client_auth_cert(vec![self.identity.cert.der().clone()], key.into())
                .unwrap()
        } else {
            builder.with_no_client_auth()
        };
        if !alpn.is_empty() {
            config.alpn_protocols.push(alpn.to_vec());
        }
        let stream = TcpStream::connect(addr).await?;
        let name = ServerName::try_from("localhost").unwrap();
        timeout(
            WAIT,
            TlsConnector::from(Arc::new(config)).connect(name, stream),
        )
        .await?
    }
}

#[tokio::test]
async fn https_and_client_certificates_are_enforced_before_bearer_auth() {
    let mut keys = Certificates::new();
    let mut invalid = keys.config.clone();
    let key = keys._dir.path().join("other.pem");
    fs::write(&key, keys.identity.signing_key.serialize_pem()).unwrap();
    invalid.tls_key = Some(key);
    assert!(RunningServer::start(&invalid, None).is_err());
    keys.require_client();
    let server = RunningServer::start(&keys.config, Some(TOKEN)).unwrap();
    let addr = endpoint(&server, "https://");
    // TLS 1.3 may reject the peer only on its next read.
    if let Ok(stream) = keys.tls(addr, b"http/1.1", false).await {
        assert!(
            !http1(stream, "/health", AUTH)
                .await
                .is_ok_and(|s| s.starts_with("HTTP/"))
        );
    }
    let plain = TcpStream::connect(addr).await.unwrap();
    assert!(
        !http1(plain, "/health", "")
            .await
            .is_ok_and(|s| s.starts_with("HTTP/"))
    );
    for (auth, status) in [("", "401"), (AUTH, "200")] {
        let stream = keys.tls(addr, b"http/1.1", true).await.unwrap();
        assert_eq!(
            stream.get_ref().1.alpn_protocol(),
            Some(b"http/1.1".as_slice())
        );
        let reply = http1(stream, "/health", auth).await.unwrap();
        assert!(reply.starts_with(&format!("HTTP/1.1 {status}")), "{reply}");
    }
    server.stop().unwrap();
}

async fn grpc<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(stream: S) {
    use hyper::client::conn::http2;
    let (mut client, connection) = http2::handshake(TokioExecutor::new(), TokioIo::new(stream))
        .await
        .unwrap();
    let task = tokio::spawn(connection);
    let convert = proto::ConvertRequest {
        input: Some(proto::convert_request::Input::Text("x+1,20".into())),
        locale: "ru-RU".into(),
        kind: "expression".into(),
        ..Default::default()
    };
    for (method, auth, payload, expected) in [
        ("Convert", "", convert.encode_to_vec(), "16"),
        ("Convert", AUTH, convert.encode_to_vec(), "0"),
        ("Convert", AUTH, Vec::new(), "3"),
        ("Health", AUTH, Vec::new(), "0"),
        ("Catalog", AUTH, Vec::new(), "0"),
        ("Schema", AUTH, Vec::new(), "0"),
        (
            "Units",
            AUTH,
            proto::UnitsRequest {
                locale: "ru-RU".into(),
                query: "км".into(),
                offset: 0,
            }
            .encode_to_vec(),
            "0",
        ),
        ("Unknown", AUTH, Vec::new(), "12"),
    ] {
        let mut frame = vec![0];
        frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        frame.extend_from_slice(&payload);
        let req = Request::post(format!("https://localhost/numera.v1.Numera/{method}"))
            .header("content-type", "application/grpc+proto")
            .header("te", "trailers")
            .header("authorization", auth)
            .body(Full::new(Bytes::from(frame)))
            .unwrap();
        let res = timeout(WAIT, client.send_request(req))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let (head, body) = res.into_parts();
        let collected = body.collect().await.unwrap();
        let status = head
            .headers
            .get("grpc-status")
            .or_else(|| collected.trailers()?.get("grpc-status"))
            .unwrap();
        assert_eq!(status, expected, "{method} {:?}", head.headers);
        if expected != "0" {
            continue;
        }
        let bytes = collected.to_bytes();
        assert_eq!(bytes[0], 0);
        assert_eq!(
            u32::from_be_bytes(bytes[1..5].try_into().unwrap()) as usize,
            bytes.len() - 5
        );
        let message = &bytes[5..];
        match method {
            "Convert" => {
                let v = proto::ConvertReply::decode(message).unwrap();
                let Some(proto::convert_reply::Result::Complete(c)) = v.result else {
                    panic!("{v:?}")
                };
                assert!(c.text.starts_with("Икс плюс"));
                assert!(c.value.contains("1,20"));
                assert!(c.notation.unwrap().unicode.contains("1,20"));
            }
            "Health" => assert_eq!(
                proto::HealthReply::decode(message).unwrap().rules_version,
                RULES_VERSION
            ),
            method => {
                let doc = proto::JsonDocument::decode(message).unwrap();
                let decoded: Value = serde_json::from_slice(&doc.json).unwrap();
                if method == "Units" {
                    assert!(decoded["items"].is_array());
                } else {
                    assert_eq!(decoded["rules_version"], RULES_VERSION);
                }
            }
        }
    }
    drop(client);
    task.abort();
    let _ = task.await;
}

#[tokio::test]
async fn native_grpc_over_h2c_and_tls_alpn() {
    let server = RunningServer::start(&settings(), Some(TOKEN)).unwrap();
    grpc(
        TcpStream::connect(endpoint(&server, "http://"))
            .await
            .unwrap(),
    )
    .await;
    server.stop().unwrap();
    let keys = Certificates::new();
    let server = RunningServer::start(&keys.config, Some(TOKEN)).unwrap();
    let stream = keys
        .tls(endpoint(&server, "https://"), b"h2", false)
        .await
        .unwrap();
    assert_eq!(stream.get_ref().1.alpn_protocol(), Some(b"h2".as_slice()));
    grpc(stream).await;
    server.stop().unwrap();
}

async fn websocket<S: AsyncRead + AsyncWrite + Unpin>(stream: S, url: &str) {
    let mut req = url.into_client_request().unwrap();
    req.headers_mut()
        .insert("authorization", AUTH.parse().unwrap());
    req.headers_mut()
        .insert("origin", "https://ui.test".parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::client_async(req, stream).await.unwrap();
    for (request, contains) in [
        (Q, "forty-two"),
        (
            r#"{"method":"health","jsonrpc":"2.0","id":13}"#,
            r#""id":13"#,
        ),
        ("{", "invalid_format"),
    ] {
        ws.send(Message::Text(request.into())).await.unwrap();
        let response = timeout(WAIT, ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .into_text()
            .unwrap();
        assert!(response.contains(contains), "{response}");
    }
    ws.send(Message::Binary(vec![1].into())).await.unwrap();
    assert!(
        matches!(ws.next().await, Some(Ok(Message::Close(Some(frame)))) if u16::from(frame.code) == 1003)
    );
}

#[tokio::test]
async fn websocket_origin_authorization_and_tls() {
    let mut s = settings();
    s.ws_origins = vec!["https://ui.test".into()];
    let server = RunningServer::start(&s, Some(TOKEN)).unwrap();
    let addr = endpoint(&server, "http://");
    let url = format!("ws://{addr}/v1/ws");
    for (token, origin, status) in [
        ("", "https://ui.test", 401),
        (AUTH, "https://bad.test", 403),
    ] {
        let mut req = url.clone().into_client_request().unwrap();
        req.headers_mut()
            .insert("authorization", token.parse().unwrap());
        req.headers_mut().insert("origin", origin.parse().unwrap());
        let stream = TcpStream::connect(addr).await.unwrap();
        let err = tokio_tungstenite::client_async(req, stream)
            .await
            .unwrap_err();
        let tokio_tungstenite::tungstenite::Error::Http(res) = err else {
            panic!("{err}")
        };
        assert_eq!(res.status(), status);
    }
    websocket(TcpStream::connect(addr).await.unwrap(), &url).await;
    server.stop().unwrap();
    let mut keys = Certificates::new();
    keys.config.ws_origins = s.ws_origins;
    let server = RunningServer::start(&keys.config, Some(TOKEN)).unwrap();
    let stream = keys
        .tls(endpoint(&server, "https://"), b"http/1.1", false)
        .await
        .unwrap();
    websocket(stream, "wss://localhost/v1/ws").await;
    server.stop().unwrap();
}

async fn read<S: AsyncRead + Unpin>(stream: &mut BufReader<S>) -> Value {
    let mut line = String::new();
    timeout(WAIT, stream.read_line(&mut line))
        .await
        .unwrap()
        .unwrap();
    serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
}

async fn framed<S: AsyncRead + AsyncWrite + Unpin>(stream: S) {
    let mut stream = BufReader::new(stream);
    // Pipeline frames across the authentication boundary, including CRLF.
    let payload = format!(
        "Authorization: {AUTH}\r\n{Q}\n{{\n{}\n",
        r#"{"jsonrpc":"2.0","method":"health","id":9}"#
    );
    stream
        .get_mut()
        .write_all(payload.as_bytes())
        .await
        .unwrap();
    assert_eq!(read(&mut stream).await["status"], "authenticated");
    assert_eq!(read(&mut stream).await["text"], "forty-two");
    assert_eq!(read(&mut stream).await["error"]["code"], "invalid_format");
    assert_eq!(read(&mut stream).await["id"], 9);
}

#[tokio::test]
async fn tcp_tls_and_local_streams_share_one_request_budget() {
    let mut keys = Certificates::new();
    let mut config = settings();
    config.tcp_bind = config.bind;
    config.rate_per_minute = 5;
    let server = RunningServer::start(&config, Some(TOKEN)).unwrap();
    let addr = endpoint(&server, "tcp://");
    let mut denied = BufReader::new(TcpStream::connect(addr).await.unwrap());
    denied
        .get_mut()
        .write_all(b"Authorization: Bearer wrong\n")
        .await
        .unwrap();
    assert_eq!(read(&mut denied).await["error"]["code"], "unauthorized");
    framed(TcpStream::connect(addr).await.unwrap()).await;
    let stream = TcpStream::connect(endpoint(&server, "http://"))
        .await
        .unwrap();
    assert!(
        http1(stream, "/health", AUTH)
            .await
            .unwrap()
            .starts_with("HTTP/1.1 429")
    );
    assert_eq!(server.stats().limited, 1);
    server.stop().unwrap();

    keys.config.tcp_bind = config.tcp_bind;
    keys.config.bind = None;
    let server = RunningServer::start(&keys.config, Some(TOKEN)).unwrap();
    let stream = keys
        .tls(endpoint(&server, "tls://"), b"", false)
        .await
        .unwrap();
    framed(stream).await;
    server.stop().unwrap();
}

#[tokio::test]
async fn local_endpoint_is_exclusive_and_released_on_stop() {
    let mut config = settings();
    config.bind = None;
    #[cfg(windows)]
    let path = std::path::PathBuf::from(format!(r"\\.\pipe\Numera-{}", generate_token().unwrap()));
    #[cfg(unix)]
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let path = dir.path().join("ipc.sock");
    config.local = Some(path.clone());
    let server = RunningServer::start(&config, Some(TOKEN)).unwrap();
    assert!(RunningServer::start(&config, Some(TOKEN)).is_err());

    #[cfg(windows)]
    let stream = tokio::net::windows::named_pipe::ClientOptions::new()
        .open(&path)
        .unwrap();
    #[cfg(unix)]
    let stream = {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        tokio::net::UnixStream::connect(&path).await.unwrap()
    };
    framed(stream).await;
    server.stop().unwrap();
    #[cfg(unix)]
    {
        assert!(!path.exists());
        fs::write(&path, "client data").unwrap();
        assert!(RunningServer::start(&config, None).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "client data");
    }
    #[cfg(windows)]
    RunningServer::start(&config, None).unwrap().stop().unwrap();
}

#[tokio::test]
async fn stream_size_limits_and_disabled_endpoints() {
    let mut config = settings();
    config.tcp_bind = config.bind;
    config.websocket = false;
    config.grpc = false;
    config.json_rpc = false;
    config.batch = false;
    let server = RunningServer::start(&config, None).unwrap();
    let addr = endpoint(&server, "http://");
    for path in ["/v1/ws", "/v1/rpc", "/v1/batch", "/numera.v1.Numera/Health"] {
        let reply = http1(TcpStream::connect(addr).await.unwrap(), path, "")
            .await
            .unwrap();
        assert!(reply.starts_with("HTTP/1.1 404"), "{reply}");
    }
    let stream = TcpStream::connect(endpoint(&server, "tcp://"))
        .await
        .unwrap();
    let mut stream = BufReader::new(stream);
    stream
        .get_mut()
        .write_all(&vec![b'a'; limits::REQUEST_BYTES + 2])
        .await
        .unwrap();
    let message = read(&mut stream).await;
    assert_eq!(message["error"]["field"], "request_bytes");
    server.stop().unwrap();
}
