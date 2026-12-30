use super::*;
use crate::{
    ErrorCode, Outcome, Request, Response, Syntax, catalog, convert, convert_json, forms, schemas,
};

fn complete(q: &Request) -> Box<crate::Output> {
    let Outcome::Complete(a) = convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) else {
        panic!("Unexpected clarification for {q:?}")
    };
    a
}

#[test]
fn registered_packs_and_examples_are_consistent() {
    let mut tags = std::collections::BTreeSet::new();
    for &locale in Locale::ALL {
        let n = &locale.pack().numbers;
        assert!(tags.insert(locale.as_str().to_lowercase()));
        assert_eq!(locale.as_str().parse::<Locale>(), Ok(locale));
        assert_eq!(serde_json::to_value(locale).unwrap(), locale.as_str());
        assert!(!locale.native_name().is_empty());
        assert!((1..=38).contains(&n.max_digits));
        assert!(n.digits.iter().all(|d| !d.is_empty()));
        assert_eq!(
            n.digits
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            10
        );
        for &kind in Kind::ALL {
            for &d in Direction::ALL {
                let allowed = forms(kind, locale, d);
                let Some(example) = locale.example(kind, d) else {
                    assert!(allowed.is_empty());
                    continue;
                };
                assert!(!example.is_empty());
                assert_eq!(allowed.first(), Some(&Form::Words));
                if d == Direction::Parse {
                    let forward = forms(kind, locale, Direction::Render);
                    assert!(allowed.iter().all(|f| forward.contains(f)));
                }
                let mut q = Request::new(example, locale, kind);
                q.direction = d;
                assert!(convert(&q).is_ok(), "{q:?}");
            }
        }
    }
}

#[test]
fn added_language_uses_shared_parser_and_its_own_rules() {
    let l = Locale::Demo;
    let mut q = Request::new(r"\frac{x+2}{3}", l, Kind::Expression);
    let a = complete(&q);
    assert_eq!(a.text, "frac ix sum du over tri stop");
    q.input = a.notation.unwrap().mathml.into();
    assert_eq!(complete(&q).text, a.text);
    q.direction = Direction::Parse;
    q.input = "ix sum du".into();
    q.syntax = Some(Syntax::Latex);
    assert_eq!(complete(&q).text, "x+2");
    q = Request::new("10", l, Kind::Integer);
    assert_eq!(
        convert(&q).unwrap_err().field.as_deref(),
        Some("word_digits")
    );
    q = Request::new("-2,05", l, Kind::Decimal);
    assert_eq!(complete(&q).text, "neg du vir nul pan");
    q = Request::new("007", l, Kind::Code);
    q.context.insert("marker".into(), "tag".into());
    let a = complete(&q);
    assert_eq!(a.text, "tag nul nul sep");
    assert_eq!(
        convert_json(&serde_json::to_vec(&q).unwrap()),
        Response::from(convert(&q))
    );
    q.direction = Direction::Parse;
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::Unsupported);
    q = Request::new("2", l, Kind::Ordinal);
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::Unsupported);
    let v = catalog();
    assert_eq!(v["limits"]["word_digits"]["qaa"], 1);
    let data = v["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["locale"] == "qaa")
        .collect::<Vec<_>>();
    assert_eq!(data.len(), 5);
    assert!(data.iter().all(|e| e["kind"] != "date"));
    let code = data.iter().find(|e| e["kind"] == "code").unwrap();
    assert_eq!(code["profiles"][0]["parse"], false);
    assert_eq!(code["profiles"][0]["fields"][0]["field"], "marker");
    let schema = schemas();
    assert!(
        schema["request"]["$defs"]["Locale"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l == "qaa")
    );
    assert!(serde_json::to_vec(&schema).unwrap().len() <= crate::limits::RESPONSE_BYTES);
}
