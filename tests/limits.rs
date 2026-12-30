use numera::*;

fn limit(q: &Request, name: &str) {
    let e = convert(q).unwrap_err();
    assert_eq!(e.code, ErrorCode::LimitExceeded, "{name}: {e:?}");
    assert_eq!(e.field.as_deref(), Some(name));
}

#[test]
fn text_and_word_limits() {
    let mut q = Request::new("0".repeat(limits::DIGITS), Locale::Ru, Kind::Integer);
    q.form = Form::Digits;
    assert!(convert(&q).is_ok());
    q.input = "1".repeat(limits::DIGITS + 1).into();
    limit(&q, "digits");
    q.form = Form::Numeric;
    let large = "9".repeat(limits::DIGITS);
    q.input = large.clone().into();
    let Outcome::Complete(a) = convert(&q).unwrap() else {
        panic!()
    };
    assert_eq!(a.value, large);
    q.input = format!("{}1", " ".repeat(limits::INPUT_BYTES - 1)).into();
    assert!(convert(&q).is_ok());
    q.input = format!("{}1", " ".repeat(limits::INPUT_BYTES)).into();
    limit(&q, "input_bytes");
    for &l in Locale::ALL {
        if !forms(Kind::Integer, l, Direction::Render).contains(&Form::Words) {
            continue;
        }
        let n = limits::word_digits(l);
        let mut r = Request::new("9".repeat(n), l, Kind::Integer);
        assert!(convert(&r).is_ok());
        r.input = "1".repeat(n + 1).into();
        limit(&r, "word_digits");
    }
    limit(
        &Request::new("1000000", Locale::Ru, Kind::Ordinal),
        "ordinal",
    );
    limit(
        &Request::new("1/1000", Locale::Ru, Kind::Fraction),
        "denominator",
    );
    limit(
        &Request::new("10^-10000", Locale::Ru, Kind::Power),
        "exponent",
    );
    limit(
        &Request::new("001.001 CNY", Locale::Zh, Kind::Currency),
        "currency_places",
    );
    limit(
        &Request::new(
            "x".repeat(limits::IDENTIFIER_CHARS + 1),
            Locale::En,
            Kind::Identifier,
        ),
        "identifier_chars",
    );
    let mut r = Request::new("11", Locale::Ru, Kind::Integer);
    r.form = Form::Collective;
    limit(&r, "collective");
    let mut r = Request::new(1.0_f64, Locale::En, Kind::Decimal);
    r.float = Some(FloatPolicy::Fixed { places: 19 });
    limit(&r, "float_places");
}

#[test]
fn limits_on_formulas() {
    let request = |s: String| Request::new(s, Locale::Ru, Kind::Expression);
    limit(
        &request("x".repeat(limits::FORMULA_BYTES + 1)),
        "formula_bytes",
    );
    limit(&request("+".repeat(limits::TOKENS + 1)), "tokens");
    limit(&request(format!("{}1", "-".repeat(limits::DEPTH))), "depth");
    limit(&request(["1"; limits::DEPTH + 1].join("+")), "depth");
    // Balanced so that node count, not depth or token limit, is exceeded first.
    let mut tree = "1".to_string();
    for _ in 0..7 {
        tree = format!("({tree}+{tree})");
    }
    limit(&request(tree), "nodes");
    let mut q = request("2^33".into());
    q.form = Form::Evaluate;
    limit(&q, "evaluation_exponent");
    q.input = format!("{}^32", "9".repeat(1024)).into();
    limit(&q, "component_bits");
    let mut r = request(r"\frac{1}{\frac{1}{2}}".into());
    r.syntax = Some(Syntax::Latex);
    assert!(convert(&r).is_ok());
    r.input = format!("{}x{}", r"\sqrt{".repeat(100), "}".repeat(100)).into();
    limit(&r, "depth");
}

#[test]
fn context_and_json_limits() {
    let mut q = Request::new("12", Locale::Ru, Kind::Integer);
    q.context
        .insert("noun".into(), "ю".repeat(limits::FIELD_BYTES / 2 + 1));
    limit(&q, "context_bytes");
    q.context = (0..=limits::FIELDS)
        .map(|d| (d.to_string(), ".".into()))
        .collect();
    limit(&q, "context_fields");
    assert!(matches!(
        convert_json(&vec![0; limits::REQUEST_BYTES + 1]),
        Response::Failure {
            error: Error {
                code: ErrorCode::LimitExceeded,
                ..
            },
            ..
        }
    ));
    let double = r#"{"locale":"ru-RU","kind":"integer","input":"1","context":{"case":"dative","case":"accusative"}}"#;
    assert!(matches!(
        convert_json(double.as_bytes()),
        Response::Failure {
            error: Error {
                code: ErrorCode::Conflict,
                ..
            },
            ..
        }
    ));
    for json in [
        r#"{"locale":"en-GB","kind":"integer","input":"1"}"#,
        r#"{"locale":"ru-RU","kind":"integer","input":"1","other":true}"#,
        r#"{"locale":"ru-RU","kind":"decimal","input":{"f32":1,"f64":2}}"#,
        r#"{"locale":"en-US","kind":"decimal","input":0.1}"#,
        r#"{"locale":"zh-CN","kind":"integer","input":"0","context":{"gender":"feminine"}}"#,
        r#"{"locale":"ru-RU","kind":"time","input":"01:00","context":{"currency":"RUB"}}"#,
        r#"{"locale":"ru-RU","kind":"date","input":"2024-01-01","syntax":"latex"}"#,
    ] {
        assert!(
            matches!(convert_json(json.as_bytes()), Response::Failure { .. }),
            "{json}"
        );
    }
}

#[test]
fn unicode_boundaries() {
    for (kind, s, value) in [
        (Kind::Integer, "−００１", "-001"),
        (Kind::Decimal, "＋１\u{00a0}２３４,５０", "+1234.50"),
        (Kind::Fraction, "３⁄４", "3/4"),
        (Kind::Percent, "１２％", "12%"),
        (Kind::Ratio, "３∶４", "3:4"),
        (Kind::Power, "10⁻⁹", "10^-9"),
        (Kind::Scientific, "−１.２０·10⁻³", "-1.20e-3"),
    ] {
        let Outcome::Complete(a) = convert(&Request::new(s, Locale::Ru, kind)).unwrap() else {
            panic!()
        };
        assert_eq!(a.value, value);
        assert_eq!(a.source, s);
    }
}

#[test]
fn float_policy_rejects_stray_properties() {
    for s in [
        r#"{"locale":"ru-RU","kind":"decimal","input":{"f32":1.2},"float":{"policy":"shortest","places":1}}"#,
        r#"{"locale":"ru-RU","kind":"decimal","input":{"f64":1.2},"float":{"policy":"fixed","places":2,"extra":1}}"#,
    ] {
        assert_eq!(
            parse_request(s.as_bytes()).unwrap_err().code,
            ErrorCode::InvalidFormat
        );
    }
}
