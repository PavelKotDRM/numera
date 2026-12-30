use numera::*;

#[test]
fn malformed_request_fields_respect_explicit_language_and_order() {
    let ui = UiLanguage::ZhCn;
    for (fields, detail) in [
        (r#""kind":"bad","input":"1""#, ui.json_variant("bad")),
        (r#""kind":"integer""#, ui.json_missing("input")),
        (r#""input":"2","unknown":false"#, ui.json_unknown("unknown")),
        (r#""input":"2","input":"3""#, ui.json_duplicate("input")),
        (r#""input":1.5"#, ui.json_wrong_type().into()),
        (
            r#""input":9223372036854775808"#,
            ui.integer_as_string().into(),
        ),
        (
            r#""input":"4","context":{"foo":"1","foo":"2"}"#,
            ui.duplicate_context("foo"),
        ),
    ] {
        let body = format!(r#"{{"locale":"ru-RU",{fields},"ui_language":"zh-CN"}}"#);
        let err = UiLanguage::RuRu.with_current(|| parse_request(body.as_bytes()).unwrap_err());
        assert!(err.message.contains(&detail), "{err:?} {detail}");
        assert!(!err.message.contains(" at line "));
    }
    let err =
        parse_request(br#"["1","en-US",null,"integer","render","words","source",null,null,{}]"#)
            .unwrap_err();
    assert_eq!(err.message, UiLanguage::EnUs.json_object_required());
}

#[test]
fn language_selection_is_independent_of_reading() {
    assert_eq!(UiLanguage::matching("ru_RU.UTF-8"), Some(UiLanguage::RuRu));
    assert_eq!(UiLanguage::matching("zh-Hans-CN"), Some(UiLanguage::ZhCn));
    assert_eq!(UiLanguage::matching("en-GB"), Some(UiLanguage::EnUs));
    assert_eq!(UiLanguage::matching("xyz"), None);
    assert!("en-GB".parse::<Locale>().is_err());

    for &interface in UiLanguage::ALL {
        let mut req = Request::new("4", Locale::Ru, Kind::Ordinal);
        req.ui_language = Some(interface);
        let Outcome::NeedsContext { fields, .. } = convert(&req).unwrap() else {
            panic!()
        };
        assert_eq!(fields[0].reason, interface.ask_case());
        assert_eq!(fields[1].reason, interface.ask_gender());
        req.context.insert("profile".into(), "citation".into());
        let Outcome::Complete(a) = convert(&req).unwrap() else {
            panic!()
        };
        assert_eq!(a.text, "четвёртый");
        req = Request::new("1/0", Locale::Zh, Kind::Fraction);
        req.ui_language = Some(interface);
        let e = convert(&req).unwrap_err();
        assert_eq!(e.message, interface.zero_denominator());
        assert_eq!(e.code, ErrorCode::Undefined);
        assert_eq!(
            convert_json(&serde_json::to_vec(&req).unwrap()),
            Response::from(convert(&req))
        );
        req.input = " ".into();
        assert_eq!(convert(&req).unwrap_err().message, interface.empty_input());
        interface.with_current(|| {
            let dup = r#"{"gender":"a","gender":"b"}"#;
            let e = parse_context(dup).unwrap_err();
            assert_eq!(e.code, ErrorCode::Conflict);
            assert!(e.message.contains(&interface.duplicate_context("gender")));
            assert!(
                e.message.contains(&interface.json_error(1, dup.len() - 1))
                    || e.message.contains("JSON")
            );
        });
    }
}

#[test]
fn translation_scopes_do_not_leak_between_calls() {
    let languages = UiLanguage::ALL;
    std::thread::scope(|scope| {
        for &l in languages {
            scope.spawn(move || {
                let mut req = Request::new("x", Locale::En, Kind::Integer);
                for _ in 0..50 {
                    l.with_current(|| {
                        assert_eq!(tr(), l);
                        for &other in languages {
                            req.ui_language = Some(other);
                            assert_eq!(convert(&req).unwrap_err().message, other.group_separator());
                            assert_eq!(tr(), l);
                        }
                        req.ui_language = None;
                        assert_eq!(convert(&req).unwrap_err().message, l.group_separator());
                    });
                    assert_eq!(tr(), UiLanguage::EnUs);
                }
            });
        }
    });
    let _ =
        std::panic::catch_unwind(|| UiLanguage::ZhCn.with_current(|| panic!("test restoration")));
    assert_eq!(tr(), UiLanguage::EnUs);
}

#[test]
fn language_metadata_and_compiled_messages() {
    let v = catalog();
    assert_eq!(v["languages"].as_array().unwrap().len(), Locale::ALL.len());
    assert_eq!(
        v["ui_languages"].as_array().unwrap().len(),
        UiLanguage::ALL.len()
    );
    assert_eq!(UiLanguage::EnUs.empty_input(), "Enter a value");
    assert_eq!(UiLanguage::RuRu.empty_input(), "Пустой ввод");
    assert_eq!(UiLanguage::ZhCn.empty_input(), "请输入内容");
    for &l in UiLanguage::ALL {
        let data = l.with_current(catalog);
        assert!(serde_json::to_vec(&data).unwrap().len() <= limits::RESPONSE_BYTES);
        assert!(data["entries"].as_array().unwrap().iter().any(|entry| {
            entry["kind"] == "expression"
                && entry["profiles"][0]["fields"][0]["reason"] == l.ask_pronunciation()
        }));
    }
}
