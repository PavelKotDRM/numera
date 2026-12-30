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
fn subunit_amounts_are_unambiguous_and_zeros_are_preserved() {
    for (s, value, ru, en, zh) in [
        ("0.01 ₽", "0.01 RUB", "одна копейка", "one kopeck", "一戈比"),
        (
            "-0.02 RUB",
            "-0.02 RUB",
            "минус две копейки",
            "minus two kopecks",
            "负两戈比",
        ),
        (
            "0.05 RUB",
            "0.05 RUB",
            "пять копеек",
            "five kopecks",
            "五戈比",
        ),
        (
            "0.05 USD",
            "0.05 USD",
            "пять центов США",
            "five US cents",
            "五美分",
        ),
        (
            "0.01 USD",
            "0.01 USD",
            "один цент США",
            "one US cent",
            "一美分",
        ),
        (
            "0.05 EUR",
            "0.05 EUR",
            "пять евроцентов",
            "five euro cents",
            "五欧分",
        ),
        (
            "0.01 EUR",
            "0.01 EUR",
            "один евроцент",
            "one euro cent",
            "一欧分",
        ),
        ("0.02 CNY", "0.02 CNY", "два фэня", "two fen", "两分"),
        ("0.05 CNY", "0.05 CNY", "пять фэней", "five fen", "五分"),
        (
            "0.25 CNY",
            "0.25 CNY",
            "двадцать пять фэней",
            "twenty-five fen",
            "两角五分",
        ),
        (
            "+0.5 CNY",
            "+0.50 CNY",
            "плюс пятьдесят фэней",
            "plus fifty fen",
            "正五角",
        ),
        (
            "2.02 CNY",
            "2.02 CNY",
            "два юаня два фэня",
            "two yuan and two fen",
            "两元零二分",
        ),
        (
            "10.00 CNY",
            "10.00 CNY",
            "десять юаней ноль фэней",
            "ten yuan and zero fen",
            "十元整",
        ),
        (
            "00.05 RUB",
            "00.05 RUB",
            "ноль ноль рублей пять копеек",
            "zero zero rubles and five kopecks",
            "零零卢布五戈比",
        ),
    ] {
        for (locale, text) in [(Locale::Ru, ru), (Locale::En, en), (Locale::Zh, zh)] {
            let mut q = Request::new(s, locale, Kind::Currency);
            let result = run(&q);
            assert_eq!(result.text, text, "{q:?}");
            assert_eq!(result.value, value);
            q.direction = Direction::Parse;
            for phrase in
                std::iter::once(result.text).chain(result.alternatives.into_iter().map(|a| a.text))
            {
                q.input = phrase.into();
                assert_eq!(run(&q).value, value, "{q:?}");
            }
        }
    }
}

#[test]
fn unqualified_cents_need_a_currency_and_legacy_amounts_still_parse() {
    for (l, s) in [(Locale::Ru, "пять центов"), (Locale::En, "five cents")] {
        let mut q = Request::new(s, l, Kind::Currency);
        q.direction = Direction::Parse;
        let Outcome::NeedsContext { fields, .. } = convert(&q).unwrap() else {
            panic!()
        };
        assert_eq!(fields[0].allowed, ["USD", "EUR"]);
        for code in ["USD", "EUR"] {
            q.context.insert("currency".into(), code.into());
            assert_eq!(run(&q).value, format!("0.05 {code}"));
        }
    }
    for (s, value) in [
        ("十元零分", "10.00 CNY"),
        ("零元零五分", "0.05 CNY"),
        ("二元二角", "2.20 CNY"),
        ("二分", "0.02 CNY"),
    ] {
        let mut q = Request::new(s, Locale::Zh, Kind::Currency);
        q.direction = Direction::Parse;
        assert_eq!(run(&q).value, value);
    }
    let cny = run(&Request::new("0.05 CNY", Locale::Zh, Kind::Currency));
    assert!(cny.alternatives.is_empty());
    for (l, phrase) in [
        (Locale::Ru, "сто центов"),
        (Locale::En, "one hundred cents"),
        (Locale::Ru, "минус минус пять центов"),
        (Locale::En, "minus minus five cents"),
    ] {
        let mut q = Request::new(phrase, l, Kind::Currency);
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err(), "{phrase}");
    }
}

#[test]
fn every_minor_amount_round_trips() {
    for l in Locale::ALL {
        for code in ["USD", "EUR", "RUB", "CNY"] {
            for whole in [0, 2] {
                for cents in 0..100 {
                    let input = format!("{whole}.{cents:02} {code}");
                    let mut q = Request::new(input.as_str(), *l, Kind::Currency);
                    q.input = run(&q).text.into();
                    q.direction = Direction::Parse;
                    assert_eq!(run(&q).value, input, "{q:?}");
                }
            }
        }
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
