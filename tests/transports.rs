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
async fn user_dictionaries_are_isolated_and_reusable_from_cli() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/dictionaries.json");
    let (rc, report) = cli(&["check-dictionary", path], b"");
    assert_eq!(rc, 0, "{report}");
    let report: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["entries"], 5);
    let server = app(None);
    for (l, expected) in [
        (
            Locale::Ru,
            "выключатель путевой четырнадцать двенадцать модификация два",
        ),
        (Locale::En, "limit switch fourteen twelve modification two"),
        (Locale::Zh, "行程开关 十四 十二 改型 二"),
    ] {
        let input = "ВП14-12М2";
        let (rc, out) = cli(
            &[
                "render",
                "--dictionary",
                path,
                "-k",
                "marking",
                "-l",
                l.as_str(),
                input,
                "--plain",
            ],
            b"",
        );
        assert_eq!(rc, 0);
        assert_eq!(out.trim(), expected);
        let mut q = Request::new(input, l, Kind::Marking);
        let plain = serde_json::to_vec(&q).unwrap();
        q.dictionaries =
            parse_dictionaries(include_bytes!("../examples/dictionaries.json")).unwrap();
        let inline = serde_json::to_vec(&q).unwrap();
        for (command, payload) in [("batch", &plain), ("request", &plain), ("request", &inline)] {
            let (rc, out) = cli(&[command, "--dictionary", path], payload);
            assert_eq!(rc, 0);
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&out).unwrap()["text"],
                expected
            );
        }
        for (body, applied) in [(inline, true), (plain, false)] {
            let (status, response) = send(server.clone(), "POST", "/v1/convert", body, "").await;
            assert_eq!(status, StatusCode::OK);
            let result: serde_json::Value = serde_json::from_slice(&response).unwrap();
            assert_eq!(result["text"] == expected, applied);
            assert!(result.get("dictionaries").is_none());
            assert!(!result.to_string().contains("ОТК"));
        }
    }
}

#[tokio::test]
async fn phone_readings_and_parsing_match_the_cli_and_http() {
    let server = app(None);
    for (locale, s, phrase, value) in [
        (
            Locale::Ru,
            "+7 (495) 123-04-00 доб. 005",
            "плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль, добавочный ноль ноль пять",
            "+74951230400;ext=005",
        ),
        (
            Locale::En,
            "+1 (202) 555-0100",
            "plus one two zero two five five five zero one zero zero",
            "+12025550100",
        ),
        (
            Locale::Zh,
            "+86 138 0013 8000转105",
            "加八六幺三八零零幺三八零零零转幺零五",
            "+8613800138000;ext=105",
        ),
    ] {
        for (command, direction, input, wanted) in [
            ("render", Direction::Render, s, phrase),
            ("parse", Direction::Parse, phrase, value),
        ] {
            let mut q = Request::new(input, locale, Kind::Code);
            q.direction = direction;
            q.context.insert("purpose".into(), "phone".into());
            let expected = Response::from(convert(&q));
            let (rc, output) = cli(
                &[
                    command,
                    "-k",
                    "code",
                    "-l",
                    locale.as_str(),
                    "--set",
                    "purpose=phone",
                    input,
                ],
                b"",
            );
            assert_eq!(rc, 0, "{output}");
            assert_eq!(serde_json::from_str::<Response>(&output).unwrap(), expected);
            let (status, response) = send(
                server.clone(),
                "POST",
                "/v1/convert",
                serde_json::to_vec(&q).unwrap(),
                "",
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                serde_json::from_slice::<Response>(&response).unwrap(),
                expected
            );
            let answer: serde_json::Value = serde_json::from_slice(&response).unwrap();
            assert_eq!(answer["text"], wanted);
            assert_eq!(answer["value"], value);
        }
    }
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
    let mut content = Request::new(
        r#"<math><apply><csymbol cd="arith1">power</csymbol><cn>2</cn><cn>3</cn></apply></math>"#,
        Locale::Zh,
        Kind::Expression,
    );
    content.syntax = Some(Syntax::ContentMathml);
    content.form = Form::Evaluate;
    let mut expanded = Request::new(r"\pow{3+4}", Locale::Ru, Kind::Expression);
    expanded.context.insert(
        "macros".into(),
        "% многострочный контекст\n\\newcommand{\\pow}[2][2]{(#2)^{#1}}".into(),
    );
    expanded.form = Form::ContentMathml;
    let mut recovered = Request::new("one plus two", Locale::En, Kind::Expression);
    recovered.direction = Direction::Parse;
    recovered.syntax = Some(Syntax::ContentMathml);
    for (req, token) in [
        (&content, "8"),
        (&expanded, "<power/>"),
        (&recovered, "<plus/>"),
    ] {
        assert!(matches!(convert(req), Ok(Outcome::Complete(o)) if o.text.contains(token)));
    }
    let mut integral = Request::new("∫₀¹ x² dx", Locale::Ru, Kind::Expression);
    integral.syntax = Some(Syntax::Unicode);
    integral.form = Form::Evaluate;
    let mut prime = Request::new("f'(2)", Locale::Zh, Kind::Expression);
    prime.context.insert("bindings".into(), "f(x)=x^3".into());
    prime.form = Form::Evaluate;
    let mut matrix = Request::new(
        r"\begin{bmatrix}1&2\\3&4\end{bmatrix}",
        Locale::En,
        Kind::Expression,
    );
    matrix.form = Form::Unicode;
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
        integral,
        prime,
        matrix,
        xml,
        content,
        expanded,
        recovered,
        Request::new(r"\def\repeat{\repeat}\repeat", Locale::Ru, Kind::Expression),
        localized,
        Request::new("1/0", Locale::En, Kind::Fraction),
        Request::new("03/04/2025", Locale::Ru, Kind::Date),
        Request::new("-0.00", Locale::Ru, Kind::Decimal),
        Request::new("ВП14-12М2, 220 В, 50 Гц, α=30°.", Locale::Ru, Kind::Marking),
        Request::new("K12β3-007", Locale::En, Kind::Marking),
        Request::new("3 кВт·ч", Locale::Zh, Kind::Unit),
        Request::new("5 ОКЕИ:796", Locale::En, Kind::Unit),
        Request::new("15 千米", Locale::Ru, Kind::Unit),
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

#[tokio::test]
async fn dictionary_pages_match_across_transports() {
    let router = app(None);
    for (locale, term, code) in [
        (Locale::Ru, "毫安培", "mA"),
        (Locale::Zh, "кВт", "kW"),
        (Locale::En, "796", "pcs"),
    ] {
        let body = serde_json::json!({"locale":locale,"query":term});
        let (status, data) = send(
            router.clone(),
            "POST",
            "/v1/units",
            body.to_string().into_bytes(),
            "",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let want = unit_page(locale, term, 0).unwrap();
        assert_eq!(want["items"][0]["code"], code);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&data).unwrap(),
            want
        );
        let (rc, result) = cli(&["units", term, "-l", locale.as_str()], &[]);
        assert_eq!(rc, 0);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&result).unwrap(),
            want
        );
    }
    for data in [
        r#"[]"#,
        r#"{"locale":"ru-RU","unknown":"x"}"#,
        r#"{"locale":"zh-CN","query":0}"#,
    ] {
        let (status, _) = send(
            router.clone(),
            "POST",
            "/v1/units",
            data.as_bytes().to_vec(),
            "",
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let bad = serde_json::json!({"locale":"en-US","query":"x".repeat(limits::FIELD_BYTES+1)});
    assert_eq!(
        send(
            router,
            "POST",
            "/v1/units",
            bad.to_string().into_bytes(),
            ""
        )
        .await
        .0,
        StatusCode::PAYLOAD_TOO_LARGE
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
            .env_remove("NUMERA_CONFIG")
            .env_remove("NUMERA_TOKEN_FILE")
            .env_remove("NUMERA_TLS_CERT")
            .env_remove("NUMERA_TLS_KEY")
            .env_remove("NUMERA_TLS_CLIENT_CA")
            .env_remove("NUMERA_TCP_BIND")
            .env_remove("NUMERA_LOCAL")
            .env_remove("NUMERA_WS_ORIGINS")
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
