use numera::*;

fn run(q: &Request) -> Box<Output> {
    match convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        x => panic!("{q:?}: {x:?}"),
    }
}

#[test]
fn units_and_money_both_ways() {
    for &l in Locale::ALL {
        for kind in [Kind::Currency, Kind::Unit] {
            if !forms(kind, l, Direction::Parse).contains(&Form::Words) {
                continue;
            }
            let field = context_fields(kind, l, Form::Words).remove(0);
            // Unit expressions are open-ended. Keep the original regression
            // matrix explicit even when the schema offers an editable field.
            let names = if kind == Kind::Unit {
                [
                    "m", "km", "cm", "mm", "kg", "g", "L", "s", "min", "h", "°C", "m²", "m³",
                    "km/h", "m/s", "m/s²", "kg/m³",
                ]
                .map(str::to_owned)
                .to_vec()
            } else {
                field.allowed
            };
            for name in names {
                for n in [
                    "0", "-1", "1", "2", "4", "5", "11", "21", "31.50", "-2.05", "0.00", "+02.01",
                    "12.02", "1234.99",
                ] {
                    let text = format!("{n} {name}");
                    let mut q = Request::new(text.clone(), l, kind);
                    let a = run(&q);
                    assert_eq!(a.value, text);
                    assert_eq!(a.applied_context[&field.field], name);
                    q.input = a.text.into();
                    q.direction = Direction::Parse;
                    if let Err(e) = convert(&q) {
                        assert_eq!(e.code, ErrorCode::Ambiguous, "{q:?} {e:?}");
                        assert!(e.candidates.iter().any(|c| c.value == text));
                        q.context = a.applied_context;
                    }
                    assert_eq!(run(&q).value, text, "{q:?}");
                }
            }
        }
    }
}

#[test]
fn chinese_unit_boundary() {
    for (text, values) in [
        ("一千米", ["1000 m", "1 km"]),
        ("一千克", ["1000 g", "1 kg"]),
        ("两千米", ["2000 m", "2 km"]),
        ("二千克", ["2000 g", "2 kg"]),
    ] {
        let mut q = Request::new(text, Locale::Zh, Kind::Unit);
        q.direction = Direction::Parse;
        let e = convert(&q).unwrap_err();
        assert_eq!(e.code, ErrorCode::Ambiguous);
        assert_eq!(e.candidates.len(), 2);
        for value in values {
            assert!(e.candidates.iter().any(|c| c.value == value));
            q.context
                .insert("unit".into(), value.split_once(' ').unwrap().1.into());
            assert_eq!(run(&q).value, value);
        }
    }
}

#[test]
fn unit_examples() {
    for (s, l, expected) in [
        (
            "1,5 м²",
            Locale::Ru,
            "одна целая пять десятых квадратного метра",
        ),
        ("2 м^3", Locale::Ru, "два кубических метра"),
        ("2 km/h", Locale::Zh, "两千米每小时"),
        (
            "2.50 m/s^2",
            Locale::En,
            "two point five zero meters per second squared",
        ),
        ("22 с", Locale::Ru, "двадцать две секунды"),
        ("5 °C", Locale::Ru, "пять градусов Цельсия"),
    ] {
        assert_eq!(run(&Request::new(s, l, Kind::Unit)).text, expected);
    }
}

#[test]
fn currency_examples() {
    for (s, l, expected) in [
        ("1,02 ₽", Locale::Ru, "один рубль две копейки"),
        ("$1.05", Locale::En, "one dollar and five cents"),
        ("-€21.1", Locale::En, "minus twenty-one euros and ten cents"),
        ("CNY 2.05", Locale::Zh, "两元零五分"),
        ("2.50 ¥", Locale::Zh, "两元五角"),
        ("12.34 USD", Locale::Zh, "十二美元三十四美分"),
    ] {
        assert_eq!(run(&Request::new(s, l, Kind::Currency)).text, expected);
    }
}

#[test]
fn needs_and_conflicts() {
    for (kind, key, code, other) in [
        (Kind::Unit, "unit", "km", "1 m"),
        (Kind::Currency, "currency", "RUB", "$1"),
    ] {
        let mut req = Request::new("1", Locale::En, kind);
        let Outcome::NeedsContext { fields, .. } = convert(&req).unwrap() else {
            panic!()
        };
        assert_eq!(fields[0].field, key);
        req.context.insert(key.into(), code.into());
        assert_eq!(run(&req).value, format!("1 {code}"));
        req.input = other.into();
        assert_eq!(convert(&req).unwrap_err().code, ErrorCode::Conflict);
    }
    assert!(convert(&Request::new("1.234 USD", Locale::En, Kind::Currency)).is_err());
    assert!(convert(&Request::new("5 USDT", Locale::En, Kind::Currency)).is_err());
}
