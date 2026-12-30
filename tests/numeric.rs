use numera::*;

fn run(q: &Request) -> Box<Output> {
    match convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        x => panic!("{q:?}: {x:?}"),
    }
}

#[test]
fn roundtrip_all_number_kinds() {
    use Kind::*;
    for &l in Locale::ALL {
        for (kind, s) in [
            (Integer, "0"),
            (Integer, "-00123"),
            (Integer, "+10"),
            (Integer, "230001004"),
            (Decimal, "-0012.50"),
            (Decimal, "21.0001"),
            (Decimal, "1.003"),
            (Decimal, "0.00"),
            (Decimal, "-0.123456789123456789"),
            (Decimal, "10.11"),
            (Decimal, "+01.001"),
            (Fraction, "1/2"),
            (Fraction, "3/4"),
            (Fraction, "-2/3"),
            (Fraction, "21/100"),
            (Fraction, "3/27"),
            (MixedFraction, "2 1/2"),
            (Percent, "25%"),
            (Percent, "-3.1%"),
            (Ratio, "2:3"),
            (Ratio, "-21:5"),
            (Scientific, "1.20e-3"),
            (Scientific, "-001.20e+04"),
            (Power, "10^-2"),
            (Power, "10^3"),
            (Code, "+0011234567890"),
            (Ordinal, "4"),
        ] {
            if !forms(kind, l, Direction::Parse).contains(&Form::Words)
                || limits::word_digits(l) < 9
            {
                continue;
            }
            let mut req = Request::new(s, l, kind);
            if kind == Ordinal && l == Locale::Ru {
                req.context.insert("profile".into(), "citation".into());
            }
            let a = run(&req);
            assert_eq!(a.value, s);
            req.direction = Direction::Parse;
            for words in [a.text]
                .into_iter()
                .chain(a.alternatives.into_iter().map(|a| a.text))
            {
                req.input = words.into();
                assert_eq!(run(&req).value, s, "{req:?}");
            }
        }
    }
}

#[test]
fn russian_agreement_and_clarification() {
    let mut req = Request::new(4, Locale::Ru, Kind::Ordinal);
    req.form = Form::Mixed;
    let Outcome::NeedsContext { fields, .. } = convert(&req).unwrap() else {
        panic!()
    };
    assert_eq!(
        fields.iter().map(|f| f.field.as_str()).collect::<Vec<_>>(),
        ["case", "gender"]
    );
    req.context = Context::from([
        ("case".into(), "nominative".into()),
        ("gender".into(), "masculine".into()),
    ]);
    assert_eq!(run(&req).text, "4-й");
    req.context.insert("style".into(), "legacy".into());
    assert_eq!(run(&req).text, "4-ый");
    req.context.remove("style");
    for (case, ending) in [
        ("genitive", "4-го"),
        ("dative", "4-му"),
        ("instrumental", "4-м"),
    ] {
        req.context.insert("case".into(), case.into());
        assert_eq!(run(&req).text, ending);
    }
    let mut req = Request::new(2, Locale::Ru, Kind::Integer);
    req.context.insert("noun".into(), "тетрадь".into());
    let Outcome::NeedsContext { fields, .. } = convert(&req).unwrap() else {
        panic!()
    };
    assert!(fields.iter().any(|f| f.field == "noun_form"));
    req.context.insert("gender".into(), "feminine".into());
    req.context.insert("case".into(), "nominative".into());
    req.context.insert("noun_form".into(), "тетради".into());
    assert_eq!(run(&req).text, "две тетради");
    req.context.remove("noun_form");
    req.context.insert("noun".into(), "кот".into());
    assert_eq!(convert(&req).unwrap_err().code, ErrorCode::Conflict);
    req.context.remove("gender");
    req.context.insert("case".into(), "accusative".into());
    assert_eq!(run(&req).text, "двух котов");
    req.direction = Direction::Parse;
    req.input = "двух котов".into();
    assert_eq!(run(&req).value, "2");
}

#[test]
fn floats_and_value_mode() {
    let mut q = Request::new(1.125_f32, Locale::En, Kind::Decimal);
    q.float = Some(FloatPolicy::Fixed { places: 2 });
    assert_eq!(run(&q).value, "1.12");
    q.input = f64::INFINITY.into();
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::InvalidFormat);
    q.float = None;
    q.input = 0.1_f32.into();
    assert_eq!(run(&q).value, "0.1");
    q.input = (-0.0_f64).into();
    assert_eq!(run(&q).text, "minus zero");
    q.mode = Mode::Value;
    assert_eq!(run(&q).text, "zero");
    q.input = "0012.50".into();
    assert_eq!(run(&q).text, "twelve point five");
    q.mode = Mode::Source;
    assert_eq!(run(&q).text, "zero zero twelve point five zero");
}

#[test]
fn reject_invalid_forms() {
    for (lang, kind, s) in [
        (Locale::Ru, Kind::Ordinal, "4-муу"),
        (Locale::En, Kind::Ordinal, "11st"),
        (Locale::Ru, Kind::Integer, "5-й"),
        (Locale::En, Kind::Fraction, "3/0"),
        (Locale::Zh, Kind::MixedFraction, "1 3/2"),
        (Locale::Ru, Kind::Ratio, "2:0"),
        (Locale::En, Kind::Scientific, "3e-10000"),
    ] {
        assert!(convert(&Request::new(s, lang, kind)).is_err(), "{s}");
    }
    for (lang, s) in [
        (Locale::En, "one two"),
        (Locale::Ru, "пять пять"),
        (Locale::Zh, "一百二"),
        (Locale::Zh, "壹佰"),
    ] {
        assert!(parse_words(s, lang, Options::default(), Context::new()).is_err());
    }
}

#[test]
fn fraction_boundary_ambiguity() {
    let mut q = Request::new("one hundred twenty thirds", Locale::En, Kind::Fraction);
    q.direction = Direction::Parse;
    let e = convert(&q).unwrap_err();
    assert_eq!(e.code, ErrorCode::Ambiguous);
    assert_eq!(e.candidates.len(), 2);
}

#[test]
fn distinguishing_accusatives_and_hundredths() {
    for (n, expected) in [
        (2, "двух котов"),
        (4, "четырёх котов"),
        (21, "двадцать одного кота"),
        (22, "двадцать два кота"),
        (44, "сорок четыре кота"),
        (1002, "одну тысячу два кота"),
    ] {
        let mut q = Request::new(n, Locale::Ru, Kind::Integer);
        q.context.insert("case".into(), "accusative".into());
        q.context.insert("noun".into(), "кот".into());
        assert_eq!(run(&q).text, expected);
        q.direction = Direction::Parse;
        q.input = expected.into();
        assert_eq!(run(&q).value, n.to_string());
    }
    assert_eq!(
        run(&Request::new("3/100", Locale::En, Kind::Fraction)).text,
        "three hundredths"
    );
    for invalid in [
        "-two",
        "one-two",
        "one-hundred",
        "twenty--one",
        "two-",
        "twenty-thousand",
    ] {
        assert!(parse_words(invalid, Locale::En, Options::default(), Context::new()).is_err());
    }
}

#[test]
fn ambiguity_candidates_respect_sign_and_mixed_fraction_bounds() {
    let mut q = Request::new(
        "minus one hundred twenty thirds",
        Locale::En,
        Kind::Fraction,
    );
    q.direction = Direction::Parse;
    let err = convert(&q).unwrap_err();
    assert_eq!(err.code, ErrorCode::Ambiguous);
    let mut values = err
        .candidates
        .into_iter()
        .map(|c| c.value)
        .collect::<Vec<_>>();
    values.sort();
    assert_eq!(values, ["-100/23", "-120/3"]);
    q.kind = Kind::MixedFraction;
    q.input = "minus two and one hundred twenty thirds".into();
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::InvalidFormat);
}

#[test]
fn normalization_cannot_hide_malformed_input() {
    let mut q = Request::new("one point zero", Locale::En, Kind::Integer);
    q.direction = Direction::Parse;
    q.form = Form::Digits;
    q.mode = Mode::Value;
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::InvalidFormat);
    q.locale = Locale::Zh;
    q.kind = Kind::Percent;
    q.form = Form::Words;
    q.input = "负百分之正三".into();
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::InvalidFormat);
}

#[test]
fn citation_never_guesses_an_unknown_noun() {
    let mut q = Request::new("4", Locale::Ru, Kind::Ordinal);
    q.context = Context::from([
        ("profile".into(), "citation".into()),
        ("noun".into(), "тетрадь".into()),
        ("noun_form".into(), "тетрадь".into()),
    ]);
    let Outcome::NeedsContext {
        fields,
        applied_context,
        ..
    } = convert(&q).unwrap()
    else {
        panic!()
    };
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].field, "gender");
    assert!(!applied_context.contains_key("gender"));
    q.context.insert("gender".into(), "feminine".into());
    assert_eq!(run(&q).text, "четвёртая тетрадь");
    let mut q = Request::new("1", Locale::Ru, Kind::Integer);
    q.context.insert("gender".into(), "feminine".into());
    let Outcome::NeedsContext { fields, .. } = convert(&q).unwrap() else {
        panic!()
    };
    assert_eq!(fields[0].field, "case");
    q.context.insert("case".into(), "accusative".into());
    assert_eq!(run(&q).text, "одну");
}

#[test]
fn json_float_is_parsed_in_the_requested_precision() {
    // Decimal just above the exact midpoint between 1 and the next f32.
    // Converting via f64 first would turn it into the exact tie.
    let bytes =
        br#"{"locale":"en-US","kind":"decimal","input":{"f32":1.0000000596046447753906250001}}"#;
    let q = parse_request(bytes).unwrap();
    assert_eq!(q.input, Input::from(1f32.next_up()));
    let n = f64::from_bits(2640256962924587024);
    let q = Request::new(n, Locale::En, Kind::Decimal);
    assert_eq!(parse_request(&serde_json::to_vec(&q).unwrap()).unwrap(), q);
}
