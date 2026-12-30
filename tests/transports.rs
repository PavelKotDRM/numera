#![cfg(all(feature = "http", feature = "cli"))]
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request as HttpRequest, StatusCode},
};
use numera::*;
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpStream,
    process::{Command, Stdio},
    time::Duration,
};
use tower::ServiceExt;

fn cli(args: &[&str], input: &[u8]) -> (i32, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_numera"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn app(token: Option<String>) -> Router {
    numera::http::router("127.0.0.1:0".parse().unwrap(), token).unwrap()
}

async fn send(
    app: Router,
    method: &str,
    path: &str,
    data: Vec<u8>,
    auth: &str,
) -> (StatusCode, Vec<u8>) {
    let req = HttpRequest::builder()
        .method(method)
        .uri(path)
        .header("Content-Type", "application/json; charset=utf-8")
        .header("Authorization", auth)
        .body(Body::from(data))
        .unwrap();
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let body = to_bytes(res.into_body(), limits::RESPONSE_BYTES)
        .await
        .unwrap();
    (status, body.to_vec())
}

#[tokio::test]
async fn parity() {
    let mut ordinal = Request::new("4", Locale::Ru, Kind::Ordinal);
    ordinal.form = Form::Mixed;
    let mut supplied = ordinal.clone();
    supplied.context.insert("profile".into(), "citation".into());
    let mut reverse = Request::new("一万零一", Locale::Zh, Kind::Integer);
    reverse.direction = Direction::Parse;
    let mut formula = Request::new(r"\frac{x^{2}}{10}", Locale::En, Kind::Expression);
    formula.syntax = Some(Syntax::Latex);
    let mut xml = Request::new(
        "<math><msqrt><mi>x</mi></msqrt></math>",
        Locale::Zh,
        Kind::Expression,
    );
    xml.syntax = Some(Syntax::Mathml);
    xml.form = Form::Latex;
    let mut localized = Request::new("4", Locale::Ru, Kind::Ordinal);
    localized.ui_language = Some(UiLanguage::ZhCn);
    let mut batch = Vec::new();
    let mut answers = Vec::new();
    let server = app(None);
    for req in [
        ordinal,
        supplied,
        reverse,
        formula,
        xml,
        localized,
        Request::new("1/0", Locale::En, Kind::Fraction),
        Request::new("03/04/2025", Locale::Ru, Kind::Date),
        Request::new("-0.00", Locale::Ru, Kind::Decimal),
    ] {
        let body = serde_json::to_vec(&req).unwrap();
        let wanted = Response::from(convert(&req));
        let (_, reply) = send(server.clone(), "POST", "/v1/convert", body.clone(), "").await;
        assert_eq!(serde_json::from_slice::<Response>(&reply).unwrap(), wanted);
        let (_, text) = cli(&["request"], &body);
        assert_eq!(serde_json::from_str::<Response>(&text).unwrap(), wanted);
        batch.extend(body);
        batch.push(b'\n');
        answers.push(wanted);
    }
    let (rc, lines) = cli(&["batch"], &batch);
    assert_eq!(rc, 2);
    assert_eq!(
        lines
            .lines()
            .map(|s| serde_json::from_str::<Response>(s).unwrap())
            .collect::<Vec<_>>(),
        answers
    );
}

#[test]
fn cli_flags_interaction_and_batch_recovery() {
    let (rc, out) = cli(
        &[
            "--ui-language",
            "zh-CN",
            "render",
            "42",
            "--kind",
            "unexpected",
        ],
        b"",
    );
    assert_eq!(rc, 2);
    assert!(
        out.contains("unexpected") && out.contains("无效") && out.contains("integer"),
        "{out}"
    );
    assert!(!out.contains("invalid value"));
    let (rc, out) = cli(&["--ui-language=ru-RU", "badcommand"], b"");
    assert_eq!(rc, 2);
    assert!(out.contains("Неизвестная команда badcommand"), "{out}");
    let (rc, out) = cli(&["--ui-language", "zh-CN", "--help"], b"");
    assert_eq!(rc, 0);
    assert!(out.contains("将记号转换为文字") && !out.contains("Print this message"));
    let (rc, out) = cli(
        &[
            "parse",
            "-k",
            "fraction",
            "--syntax",
            "latex",
            "--plain",
            "три четвёртых",
        ],
        b"",
    );
    assert_eq!((rc, out.trim()), (0, r"\frac{3}{4}"));
    let (rc, out) = cli(
        &[
            "render",
            "-k",
            "expression",
            "-f",
            "mathml",
            "--plain",
            r"\frac{1}{3}",
        ],
        b"",
    );
    assert_eq!(rc, 0);
    assert!(out.contains("<mfrac><mn>1</mn><mn>3</mn></mfrac>"));
    let (rc, out) = cli(
        &["render", "4", "--kind", "ordinal", "--form", "mixed"],
        b"",
    );
    assert_eq!(rc, 3);
    assert!(matches!(
        serde_json::from_str::<Response>(&out).unwrap(),
        Response::Outcome(Outcome::NeedsContext { .. })
    ));
    let (rc, out) = cli(
        &[
            "render",
            "4",
            "-k",
            "ordinal",
            "-f",
            "mixed",
            "--plain",
            "--interactive",
        ],
        b"nominative\nmasculine\n",
    );
    assert_eq!((rc, out.trim()), (0, "4-й"));
    let (rc, out) = cli(
        &[
            "render",
            "2",
            "--context",
            r#"{"case":"nominative"}"#,
            "--set",
            "noun=книга",
            "--plain",
        ],
        b"",
    );
    assert_eq!((rc, out.trim()), (0, "две книги"));
    let payload = format!(
        "{}\n{{invalid}}\n{}\n",
        "x".repeat(limits::REQUEST_BYTES + 2),
        r#"{"locale":"en-US","kind":"integer","input":"13"}"#
    );
    let (rc, out) = cli(&["batch"], payload.as_bytes());
    assert_eq!(rc, 2);
    let lines = out.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("limit_exceeded"));
    assert!(lines[1].contains("invalid_format"));
    assert!(lines[2].contains("thirteen"));
}

#[tokio::test]
async fn auth_limits_and_schema() {
    assert!(numera::http::router("0.0.0.0:80".parse().unwrap(), None).is_err());
    let token = "x".repeat(32);
    let server = app(Some(token.clone()));
    let (code, _) = send(server.clone(), "GET", "/health", vec![], "").await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    let header = format!("Bearer {token}");
    let (code, _) = send(
        server.clone(),
        "POST",
        "/v1/convert",
        vec![0; limits::REQUEST_BYTES + 1],
        &header,
    )
    .await;
    assert_eq!(code, StatusCode::PAYLOAD_TOO_LARGE);
    for (path, expected) in [("/v1/schema", schemas()), ("/v1/catalog", catalog())] {
        let (code, data) = send(server.clone(), "GET", path, vec![], &header).await;
        assert_eq!(code, StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&data).unwrap(),
            expected
        );
    }
    let server = app(None);
    for _ in 0..limits::RATE {
        assert_eq!(
            send(server.clone(), "GET", "/health", vec![], "").await.0,
            StatusCode::OK
        );
    }
    assert_eq!(
        send(server, "GET", "/health", vec![], "").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
}

struct Server(std::process::Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn live_loopback() {
    let mut server = Server(
        Command::new(env!("CARGO_BIN_EXE_numera-http"))
            .env("NUMERA_BIND", "127.0.0.1:0")
            .env_remove("NUMERA_TOKEN")
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut notice = String::new();
    BufReader::new(server.0.stderr.take().unwrap())
        .read_line(&mut notice)
        .unwrap();
    let endpoint = notice.trim().split_once("http://").unwrap().1;
    let mut socket = TcpStream::connect(endpoint).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    let body = r#"{"locale":"en-US","kind":"integer","input":"42"}"#;
    write!(socket,"POST /v1/convert HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",body.len()).unwrap();
    let mut reply = String::new();
    socket.read_to_string(&mut reply).unwrap();
    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert!(reply.contains("forty-two"));
}

#[tokio::test]
async fn request_language_overrides_http_header() {
    let app = app(None);
    for &(header, language) in &[
        ("en;q=0.1, ru-RU;q=0.8, zh-CN;q=0.5", UiLanguage::RuRu),
        ("ru;q=0, zh", UiLanguage::ZhCn),
        ("de-DE", UiLanguage::EnUs),
    ] {
        for selected in [None, Some(UiLanguage::RuRu), Some(UiLanguage::ZhCn)] {
            let mut query = Request::new("1/0", Locale::En, Kind::Fraction);
            query.ui_language = selected;
            let req = HttpRequest::builder()
                .method("POST")
                .uri("/v1/convert")
                .header("Accept-Language", header)
                .header("Content-Type", "application/json")
                .body(Body::from(serde_json::to_vec(&query).unwrap()))
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
            let bytes = to_bytes(res.into_body(), limits::RESPONSE_BYTES)
                .await
                .unwrap();
            let response: Response = serde_json::from_slice(&bytes).unwrap();
            let Response::Failure { error, .. } = response else {
                panic!()
            };
            assert_eq!(
                error.message,
                selected.unwrap_or(language).zero_denominator()
            );
        }
    }
}
