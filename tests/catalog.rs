//! A human-written oracle, independent of the language tables in src/.
use numera::*;
use std::collections::BTreeSet;

#[path = "support/reference.rs"]
mod reference;

fn check(req: &Request, text: &str, value: &str) {
    let out = convert(req).unwrap_or_else(|e| panic!("{req:?}: {e:?}"));
    let Outcome::Complete(a) = out else {
        panic!("{out:?} for {req:?}")
    };
    assert_eq!(a.text, text, "{req:?}");
    assert_eq!(a.value, value, "{req:?}");
    assert_eq!(a.rules_version, RULES_VERSION);
    assert!(!a.rules.is_empty());
    assert_eq!(a.ast.is_some(), req.kind == Kind::Expression);
    assert_eq!(req.input, Input::from(a.source));
    assert_eq!(
        convert_json(&serde_json::to_vec(req).unwrap()),
        Response::from(convert(req))
    );
}

#[test]
fn golden_catalog_both_directions() {
    let mut verified = BTreeSet::new();
    for (r, text, value) in reference::cases() {
        check(&r, text, value);
        verified.insert((r.locale, r.kind, r.form, r.direction));
    }
    let mut listed = BTreeSet::new();
    for &locale in Locale::ALL {
        for &kind in Kind::ALL {
            for &direction in Direction::ALL {
                for form in forms(kind, locale, direction) {
                    listed.insert((locale, kind, form, direction));
                }
            }
        }
    }
    assert_eq!(
        verified, listed,
        "Every catalog entry needs its own golden test"
    );
    let baseline = verified
        .iter()
        .filter(|(l, ..)| matches!(l, Locale::Ru | Locale::En | Locale::Zh));
    assert_eq!(baseline.count(), 311);
}

#[test]
fn forms_outside_catalog_are_rejected() {
    for &locale in Locale::ALL {
        for &kind in Kind::ALL {
            for &direction in Direction::ALL {
                for &form in Form::ALL {
                    if forms(kind, locale, direction).contains(&form) {
                        continue;
                    }
                    let mut r = Request::new("1", locale, kind);
                    r.direction = direction;
                    r.form = form;
                    assert_eq!(
                        convert(&r).unwrap_err().code,
                        ErrorCode::Unsupported,
                        "{r:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn sections_have_unique_kinds_and_match_the_public_catalog() {
    let listing = catalog();
    let sections = listing["sections"].as_array().unwrap();
    assert_eq!(sections.len(), Section::ALL.len());
    let mut seen = std::collections::BTreeSet::new();
    for (&s, item) in Section::ALL.iter().zip(sections) {
        assert_eq!(item["section"], s.as_str());
        assert_eq!(item["kinds"], serde_json::json!(s.kinds()));
        assert!(!s.kinds().is_empty());
        for &k in s.kinds() {
            assert!(seen.insert(k));
            assert_eq!(s, k.section());
        }
    }
    assert_eq!(seen, Kind::ALL.iter().copied().collect());
}

#[test]
fn machine_catalog_exposes_bounds_and_schema_fits_http() {
    let v = catalog();
    assert_eq!(v["limits"]["input_bytes"], limits::INPUT_BYTES);
    assert_eq!(v["limits"]["time_ms"], 250);
    assert_eq!(v["limits"]["working_bytes"], limits::WORKING_BYTES);
    for &l in Locale::ALL {
        assert_eq!(
            v["limits"]["word_digits"][l.as_str()],
            limits::word_digits(l)
        );
    }
    let schemas = schemas();
    let fixed = &schemas["request"]["$defs"]["FloatPolicy"]["oneOf"][1];
    assert_eq!(
        fixed["properties"]["places"]["maximum"],
        limits::FLOAT_PLACES
    );
    for json in [&schemas, &v] {
        assert!(serde_json::to_vec(json).unwrap().len() <= limits::RESPONSE_BYTES);
    }
}
