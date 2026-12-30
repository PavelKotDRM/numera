use numera::*;
use std::collections::{BTreeMap, BTreeSet};

fn run(req: &Request) -> Box<Output> {
    let output = convert(req).unwrap_or_else(|e| panic!("{req:?} -> {e:?}"));
    let Outcome::Complete(a) = output else {
        panic!("{req:?} -> {output:?}")
    };
    a
}

fn unit(s: &str, locale: Locale) -> Box<Output> {
    run(&Request::new(s, locale, Kind::Unit))
}

fn check_inverse(q: &Request, expected: &str) {
    match convert(q) {
        Ok(Outcome::Complete(x)) => assert_eq!(x.value, expected, "{q:?}"),
        Err(e) if e.code == ErrorCode::Ambiguous => assert!(
            e.candidates.iter().any(|c| c.value == expected),
            "{expected} {e:?} {q:?}"
        ),
        other => panic!("Missing {expected} in {other:?} for {q:?}"),
    }
}

#[test]
fn classification_has_all_three_sections_and_the_separate_annex() {
    let mut ids = BTreeMap::new();
    let mut symbols = BTreeSet::new();
    for u in units(Locale::Ru) {
        for s in std::iter::once(u.code).chain(u.aliases.iter().map(String::as_str)) {
            assert!(symbols.insert(s), "{s}");
        }
        for id in u.okei {
            assert!(id.len() == 3 || id.len() == 4);
            assert!(ids.insert(id.as_str(), u.code).is_none());
        }
    }
    assert_eq!(ids.len(), 597);
    assert_eq!(ids.keys().filter(|s| s.len() == 4).count(), 98);
    eprintln!(
        "{} entries, {} distinct symbols, {} OKEI codes",
        units(Locale::Ru).len(),
        symbols.len(),
        ids.len()
    );
    for (id, code) in ids {
        for &l in Locale::ALL {
            let a = unit(&format!("2 ОКЕИ:{id}"), l);
            assert_eq!(a.value, format!("2 {code}"), "{id} {l}");
            assert_eq!(a.text, unit(&format!("2 {code}"), l).text, "{id} {l}");
        }
    }
}

#[test]
fn reverse_unlisted_products_and_rates() {
    for &l in Locale::ALL {
        let catalog = units(l).map(|u| u.code).collect::<BTreeSet<_>>();
        for code in [
            "kW/cm²", "µA/mm²", "kPa/min", "mSv/mo", "J·s", "kV·s", "mg/ft²",
        ] {
            assert!(!catalog.contains(code));
            for amount in ["", "1 ", "2 ", "5 ", "13.05 "] {
                let v = format!("{amount}{code}");
                let a = unit(&v, l);
                let mut q = Request::new(a.text, l, Kind::Unit);
                q.direction = Direction::Parse;
                check_inverse(&q, &a.value);
            }
        }
    }
    // The spoken multiplier also has a natural numeric parse. Prefer it
    // when unique and retain the user's chosen scale with explicit context.
    let mut q = Request::new("один миллион киловатт-часов", Locale::Ru, Kind::Unit);
    q.direction = Direction::Parse;
    assert_eq!(run(&q).value, "1000000 kWh");
    q.context.insert("unit".into(), "million kWh".into());
    assert_eq!(run(&q).value, "1 million kWh");
    for (l, s) in [
        (Locale::Ru, "две киловатт на квадратный сантиметр"),
        (Locale::Ru, "пять киловатт в квадратный сантиметр"),
        (Locale::En, "one kilowatts per square centimeter"),
    ] {
        let mut q = Request::new(s, l, Kind::Unit);
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err());
    }
}

#[test]
fn scientific_quantities_shift_decimal_digits_exactly() {
    for &l in Locale::ALL {
        for (s, expected) in [
            ("10³ м", "1000 m"),
            ("10⁻³ A", "0.001 A"),
            ("2×10³ шт", "2000 pcs"),
            ("1.20·10^-3 kg", "0.00120 kg"),
            ("5 10³ шт.", "5 thousand pcs"),
            ("0.1 × 10^{3} мм", "100 mm"),
            ("−3.25e-2 V", "-0.0325 V"),
            ("2E3 Hz", "2000 Hz"),
        ] {
            let got = unit(s, l);
            assert_eq!(got.value, expected, "{s} {l}");
            assert_eq!(got.text, unit(expected, l).text, "{s} {l}");
            assert_eq!(
                run(&Request::new(format!("{s},"), l, Kind::Text)).text,
                format!("{},", got.text),
                "{s} {l}"
            );
        }
        let err = convert(&Request::new("10⁹⁹⁹⁹ m", l, Kind::Unit)).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("digits"));
    }
}

#[test]
fn all_spellings_in_continuous_text() {
    // Decimal input avoids the separate thousands-group convention "2 100".
    // A following comma distinguishes an abbreviation dot from a sentence stop.
    for &l in Locale::ALL {
        let mut bad = Vec::new();
        for entry in units(l) {
            let reading = unit(&format!("2.0 {}", entry.code), l).text;
            for symbol in
                std::iter::once(entry.code).chain(entry.aliases.iter().map(String::as_str))
            {
                let input = format!("• 2.0 {symbol},");
                let r = Request::new(input, l, Kind::Text);
                if let Ok(Outcome::Complete(a)) = convert(&r)
                    && a.text == format!("• {reading},")
                {
                    continue;
                }
                bad.push((entry.code, symbol));
            }
        }
        assert!(
            bad.is_empty(),
            "{l}: {} failures {:?}",
            bad.len(),
            &bad[..bad.len().min(20)]
        );
    }
}

#[test]
fn shared_symbols_can_be_selected_explicitly() {
    for &l in Locale::ALL {
        let mut alternatives = BTreeSet::new();
        for entry in units(l) {
            for alias in entry.context_aliases {
                let mut q = Request::new(format!("2.0 {alias}"), l, Kind::Unit);
                q.context.insert("unit".into(), entry.code.into());
                let selected = run(&q);
                let explicit = unit(&format!("2.0 {}", entry.code), l);
                assert_eq!(selected.value, explicit.value, "{alias} {}", entry.code);
                assert_eq!(selected.text, explicit.text);
                assert_ne!(selected.value, unit(&format!("2.0 {alias}"), l).value);
                alternatives.insert((entry.code, alias.as_str()));
            }
        }
        assert!(alternatives.contains(&("pcs", "pc")));
        assert!(alternatives.contains(&("µg", "MG")));
        for record in include_str!("../src/measure/okei.tsv").lines().skip(1) {
            let fields = record.split('\t').collect::<Vec<_>>();
            for spelling in fields[2].split('|').filter(|s| !s.is_empty()) {
                let mut q = Request::new(format!("2.0 {spelling}"), l, Kind::Unit);
                q.context
                    .insert("unit".into(), format!("ОКЕИ:{}", fields[0]));
                assert_eq!(run(&q).value, format!("2.0 {}", fields[1]), "{q:?}");
            }
        }
        for (symbol, code) in [
            ("Тл", "T"),
            ("град", "°"),
            ("磅", "lb"),
            ("мА·ч", "mAh"),
            ("мА/ч", "mA/h"),
            ("Гс", "G"),
            ("кВАр·ч", "kvarh"),
        ] {
            assert_eq!(unit(&format!("2 {symbol}"), l).value, format!("2 {code}"));
        }
    }
}

#[test]
fn si_prefixes_and_binary_scales_keep_case_and_dimension() {
    // SI attaches prefixes of mass to g. The kilogram is already prefixed.
    let roots = [
        "m", "g", "s", "A", "K", "mol", "cd", "rad", "sr", "Hz", "N", "Pa", "J", "W", "C", "V",
        "F", "Ω", "S", "Wb", "T", "H", "°C", "lm", "lx", "Bq", "Gy", "Sv", "kat",
    ];
    for &l in Locale::ALL {
        let map: BTreeMap<_, _> = units(l).map(|u| (u.code, u.name)).collect();
        let data = include_str!("../src/measure/prefixes.tsv");
        let mut counts = [0; 2];
        for line in data.lines().filter(|s| !s.starts_with('#')) {
            let rule = line.split('\t').collect::<Vec<_>>();
            let binary = rule[5].starts_with('b');
            counts[usize::from(binary)] += 1;
            let name = match l {
                Locale::Ru => rule[2],
                Locale::Zh => rule[4],
                _ => rule[3],
            };
            let symbols: &[&str] = if binary { &["B", "bit"] } else { &roots };
            for &base in symbols {
                let key = format!("{}{base}", rule[0].split('|').next().unwrap());
                let expected = match (l, key.as_str()) {
                    (Locale::En, "kΩ") => "kilohm".into(),
                    (Locale::En, "MΩ") => "megohm".into(),
                    _ => format!("{name}{}", map[base]),
                };
                assert_eq!(map[key.as_str()], expected, "{key} {l}");
                assert_eq!(unit(&key, l).value, key);
            }
        }
        assert_eq!(counts, [24, 10]);
    }
}

#[test]
fn phases_of_dictionary_search_are_consistent() {
    for &l in Locale::ALL {
        for (query, expected) in [
            ("кВт", "kW"),
            ("千瓦", "kW"),
            ("kilowatt", "kW"),
            ("796", "pcs"),
            ("мА", "mA"),
            ("МА", "MA"),
            ("MHz", "MHz"),
            ("MiB/s", "MiB/s"),
            ("μF", "µF"),
        ] {
            assert_eq!(search_units(l, query)[0].code, expected, "{query} {l}");
        }
        let mut offset = 0;
        let mut result = Vec::new();
        loop {
            let page = unit_page(l, "", offset).unwrap();
            let items = page["items"].as_array().unwrap();
            assert!(items.len() <= 64);
            assert_eq!(page["total"], units(l).len());
            result.extend(
                items
                    .iter()
                    .map(|item| item["code"].as_str().unwrap().to_owned()),
            );
            if page["next"].is_null() {
                break;
            }
            offset = page["next"].as_u64().unwrap() as usize;
            assert_eq!(offset, result.len());
        }
        assert_eq!(result, units(l).map(|u| u.code).collect::<Vec<_>>());
        assert_eq!(
            unit_page(l, "", usize::MAX).unwrap()["items"],
            serde_json::json!([])
        );
        assert!(unit_page(l, &"a".repeat(129), 0).is_err());
    }
}

#[test]
fn explicit_classification_overrides_numeric_grouping() {
    for &locale in Locale::ALL {
        let mut q = Request::new("5 100 шт", locale, Kind::Unit);
        assert_eq!(run(&q).value, "5100 pcs");
        q.context.insert("unit".into(), "ОКЕИ:797".into());
        let a = run(&q);
        assert_eq!(a.value, "5 hundred pcs");
        assert_eq!(a.text, unit("5 OKEI:797", locale).text);
        for row in include_str!("../src/measure/okei.tsv")
            .lines()
            .filter(|s| !s.starts_with('#'))
        {
            let mut fields = row.split('\t');
            let id = fields.next().unwrap();
            let code = fields.next().unwrap();
            assert_eq!(
                unit(&format!("OKEI:{id}"), locale).value,
                code,
                "{locale} {id}"
            );
        }
    }
}

#[test]
fn scientific_products_and_ambiguous_suffixes() {
    for (number, canonical, spellings) in [
        ("5", "N/m²", &["Н·м⁻²", "N m^-2", "N·m^{-2}", "N/m2"][..]),
        ("3", "kg/m²", &["кг м-2", "кг·м⁻²", "kg m^-2", "кг/кв.м"]),
        (
            "0.1",
            "W/(m²·K)",
            &["W m^-2 K^-1", "Вт·м⁻²·К⁻¹", "Вт/(м²·К)", "W/m2/K"],
        ),
        (
            "1",
            "m/s²",
            &["м·с⁻²", "м·с^{-2}", "м/с²", "m/s^2", "m/s/s"],
        ),
        ("4", "kg·m/s²", &["кг·м/с²", "kg m s^-2", "кг·м·с⁻²"]),
        ("3", "Mbit/s", &["Мбит/с", "Mbps", "Мб/с", "Mb/s"]),
        ("3", "MB/s", &["МБ/с", "MBps", "MB/s", "MB/sec"]),
    ] {
        for &l in Locale::ALL {
            let expected = unit(&format!("{number} {canonical}"), l);
            assert_eq!(expected.applied_context["unit"], canonical);
            for s in spellings {
                let got = unit(&format!("{number} {s}"), l);
                assert_eq!(got.value, expected.value, "{s} {l}");
                assert_eq!(got.text, expected.text, "{s} {l}");
            }
            let mut q = Request::new(expected.text, l, Kind::Unit);
            q.direction = Direction::Parse;
            match convert(&q) {
                Ok(Outcome::Complete(x)) => assert_eq!(x.value, expected.value),
                Err(e) if e.code == ErrorCode::Ambiguous => {
                    assert!(e.candidates.iter().any(|c| c.value == expected.value))
                }
                x => panic!("{q:?} {x:?}"),
            }
        }
    }
    for (s, reading) in [
        ("2 км/сут", "два километра в сутки"),
        ("2 сут", "двое суток"),
        ("2 т/сут", "две тонны в сутки"),
        ("1 мкг/сут", "один микрограмм в сутки"),
        ("1 ОКЕИ:554", "один центнер переработки в сутки"),
    ] {
        assert_eq!(unit(s, Locale::Ru).text, reading, "{s}");
    }
    assert_eq!(unit("1,234.50 kg", Locale::En).value, "1234.50 kg");
    assert_eq!(unit("1\u{202f}234,50 кг", Locale::Ru).value, "1234.50 kg");
    for &l in Locale::ALL {
        assert_eq!(unit("2,5 кг", l).value, "2.5 kg");
        assert_eq!(unit("1/с", l).value, "s⁻¹");
    }
}

#[test]
fn every_listed_spelling_resolves_in_every_language() {
    let mut mismatches = Vec::new();
    for &l in Locale::ALL {
        for u in units(l) {
            assert!(!u.name.trim().is_empty());
            // A decimal boundary is intentional. In "5 100 шт" the prefix
            // may also be a space-grouped integer (5100 pieces).
            let expected = unit(&format!("5.0 {}", u.code), l);
            assert_eq!(expected.value, format!("5.0 {}", u.code));
            assert_eq!(unit(u.code, l).text, u.name, "{} {l}", u.code);
            for alias in u.aliases {
                let mut req = Request::new(format!("5.0 {alias}"), l, Kind::Unit);
                if let Ok(Outcome::Complete(x)) = convert(&req)
                    && expected.value == x.value
                    && expected.text == x.text
                {
                    req.input = "5.0".into();
                    req.context.insert("unit".into(), alias.clone());
                    if let Ok(Outcome::Complete(y)) = convert(&req)
                        && y.value == expected.value
                        && y.text == expected.text
                    {
                        continue;
                    }
                }
                mismatches.push((l, u.code, alias));
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} failures: {:?}",
        mismatches.len(),
        &mismatches[..mismatches.len().min(30)]
    );
}

#[test]
fn catalog_roundtrips_with_agreement() {
    let mut mismatches = Vec::new();
    for &l in Locale::ALL {
        for u in units(l) {
            for number in ["1", "2", "5", "11", "21", "31.50", "-2.05"] {
                let a = unit(&format!("{number} {}", u.code), l);
                let mut q = Request::new(a.text.clone(), l, Kind::Unit);
                q.direction = Direction::Parse;
                if matches!(number, "1" | "2" | "31.50") {
                    check_inverse(&q, &a.value);
                }
                q.context = a.applied_context;
                if !matches!(convert(&q),Ok(Outcome::Complete(b)) if a.value == b.value) {
                    mismatches.push((l, a.value, a.text));
                }
            }
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} failures: {:?}",
        mismatches.len(),
        &mismatches[..mismatches.len().min(25)]
    );
}

#[test]
fn independent_language_examples() {
    for (symbol, readings) in [
        ("2 мА", ["два миллиампера", "two milliamperes", "两毫安培"]),
        ("5 МА", ["пять мегаампер", "five megaamperes", "五兆安培"]),
        (
            "2 МПа",
            ["два мегапаскаля", "two megapascals", "两兆帕斯卡"],
        ),
        (
            "1 kWh",
            ["один киловатт-час", "one kilowatt-hour", "一千瓦时"],
        ),
        ("5 MiB", ["пять мебибайт", "five mebibytes", "五梅比字节"]),
        (
            "21 ℃",
            [
                "двадцать один градус Цельсия",
                "twenty-one degrees Celsius",
                "二十一摄氏度",
            ],
        ),
        ("2 ft", ["два фута", "two feet", "两英尺"]),
        (
            "2 тыс. руб.",
            ["две тысячи рублей", "two thousand rubles", "两千卢布"],
        ),
        (
            "1.5 m²",
            [
                "одна целая пять десятых квадратного метра",
                "one point five square meters",
                "一点五平方米",
            ],
        ),
        ("5 公里", ["пять километров", "five kilometers", "五千米"]),
        (
            "30 mmHg",
            [
                "тридцать миллиметров ртутного столба",
                "thirty millimeters of mercury",
                "三十毫米汞柱",
            ],
        ),
        ("2 µF", ["два микрофарада", "two microfarads", "两微法拉"]),
        ("2 pc", ["два парсека", "two parsecs", "两秒差距"]),
        ("2 pcs", ["две штуки", "two pieces", "两件"]),
        ("2 Ω", ["два ома", "two ohms", "两欧姆"]),
        ("5 %", ["пять процентов", "five percent", "百分之五"]),
    ] {
        for (locale, text) in [Locale::Ru, Locale::En, Locale::Zh]
            .into_iter()
            .zip(readings)
        {
            assert_eq!(unit(symbol, locale).text, text, "{locale} {symbol}");
        }
    }
}
