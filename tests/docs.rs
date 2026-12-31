use numera::*;
use serde_json::Value;

fn inline_code(cell: &str) -> impl Iterator<Item = &str> {
    cell.split('`').skip(1).step_by(2)
}

fn outcome(r: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(r).unwrap_or_else(|e| panic!("{r:?} {e:?}")) else {
        panic!("{r:?}")
    };
    a
}

#[test]
fn offline_unit_reference_matches_all_installed_locales() {
    let html = include_str!("../Docs/units.html");
    assert!(!html.contains("<script src="));
    assert!(!html.contains("{{records}}"));
    let data = html
        .split_once(r#"id="data">"#)
        .unwrap()
        .1
        .split_once("</script>")
        .unwrap()
        .0;
    let rows: Vec<Value> = serde_json::from_str(data).unwrap();
    let mut count = 0;
    for (column, l) in [Locale::Ru, Locale::En, Locale::Zh].into_iter().enumerate() {
        assert_eq!(rows.len(), units(l).len());
        for (u, r) in units(l).zip(&rows) {
            assert_eq!(r["code"], u.code);
            assert_eq!(r["names"][column], u.name);
            if column == 0 {
                count += 1 + u.aliases.len();
                assert_eq!(r["aliases"], serde_json::json!(u.aliases));
                assert_eq!(r["context_aliases"], serde_json::json!(u.context_aliases));
                assert_eq!(r["okei"], serde_json::json!(u.okei));
            }
            let a = outcome(&Request::new(format!("2 {}", u.code), l, Kind::Unit));
            assert_eq!(r["examples"][column], a.text);
        }
    }
    assert!(html.contains(&format!(r#"data-spellings="{count}""#)));
    let codes: usize = units(Locale::Ru).map(|u| u.okei.len()).sum();
    assert!(html.contains(&format!(r#"data-codes="{codes}""#)));
}

#[test]
fn offline_gallery_contains_real_math_and_reusable_source() {
    let html = include_str!("../Docs/examples.html");
    let cards = html.split("<article ").skip(1);
    let mut count = 0;
    for body in cards {
        let body = body.split_once("</article>").unwrap().0;
        count += 1;
        let mut displayed = 0;
        for math in body.split("<math ").skip(1) {
            let xml = format!("<math {}</math>", math.split_once("</math>").unwrap().0);
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let root = doc.root_element();
            assert_eq!(
                root.tag_name().namespace(),
                Some("http://www.w3.org/1998/Math/MathML")
            );
            assert_eq!(root.attribute("display"), Some("block"));
            assert!(root.first_element_child().is_some());
            displayed += 1;
        }
        assert_eq!(displayed, 2, "{count}");
        let codes = body
            .split("<pre tabindex=\"0\"><code>")
            .skip(1)
            .map(|p| {
                let source = p.split_once("</code>").unwrap().0;
                let xml = format!("<code>{source}</code>");
                roxmltree::Document::parse(&xml)
                    .unwrap()
                    .root_element()
                    .text()
                    .unwrap()
                    .to_string()
            })
            .collect::<Vec<_>>();
        assert_eq!(codes.len(), 6);
        assert!(body.contains("Strict Content MathML"));
        assert!(!body.contains("<div>≈<math"));
        assert!(!body.contains("</mn><mo>&#x2062;</mo><mn>"));
        for locale in [Locale::Ru, Locale::En, Locale::Zh] {
            let words = outcome(&Request::new(&codes[0][..], locale, Kind::Expression));
            assert!(body.contains(&words.text), "{count} {}", words.text);
            let mut inverse = Request::new(words.text.as_str(), locale, Kind::Expression);
            inverse.direction = Direction::Parse;
            assert_eq!(
                outcome(&inverse).ast,
                words.ast,
                "{count} {locale} {}",
                words.text
            );
            for bad in ["  ", ",,", ",.", "..", " ,", " .", "，，", "，。", "。。"] {
                assert!(!words.text.contains(bad), "{count} {locale} {}", words.text);
            }
            for (syntax, code) in [
                Syntax::Latex,
                Syntax::Mathml,
                Syntax::ContentMathml,
                Syntax::ContentMathml,
                Syntax::Unicode,
            ]
            .into_iter()
            .zip(&codes[1..])
            {
                let mut r = Request::new(&code[..], locale, Kind::Expression);
                r.syntax = Some(syntax);
                assert_eq!(outcome(&r).ast, words.ast, "{count} {locale} {code}");
            }
        }
    }
    assert_eq!(count, 30);
}

#[test]
fn evaluation_guide_examples() {
    let chapter = include_str!("../Docs/evaluation.md")
        .split("## Calculation coverage")
        .nth(1)
        .unwrap();
    let mut count = 0;
    for row in chapter
        .lines()
        .take_while(|line| !line.starts_with("## Assumptions"))
        .filter(|s| s.starts_with('|'))
        .skip(2)
    {
        let fields = row.split('|').collect::<Vec<_>>();
        let input = inline_code(fields[2]).collect::<Vec<_>>();
        let expected = inline_code(fields[3]).collect::<Vec<_>>();
        assert_eq!(input.len(), expected.len(), "{row}");
        for (src, want) in input.into_iter().zip(expected) {
            for &locale in Locale::ALL {
                let mut r = Request::new(src, locale, Kind::Expression);
                r.form = Form::Evaluate;
                let a = outcome(&r);
                assert_eq!(a.text, want, "{r:?}");
            }
            count += 1;
        }
    }
    assert!(count >= 30);
}

#[test]
fn notation_guide_examples() {
    let guide = include_str!("../Docs/notation-v1.md").replace("\r\n", "\n");
    let mut count = 0;
    for row in guide
        .split("## LaTeX and Unicode")
        .nth(1)
        .unwrap()
        .lines()
        .take_while(|line| !line.starts_with("## MathML"))
        .filter(|s| s.starts_with('|'))
        .skip(2)
    {
        let fields = row.split('|').collect::<Vec<_>>();
        let tex = inline_code(fields[2]).collect::<Vec<_>>();
        let unicode = inline_code(fields[3]).collect::<Vec<_>>();
        assert!(tex.len() == unicode.len() || tex.len() == 1, "{row}");
        for (a, b) in tex.into_iter().cycle().zip(unicode) {
            let mut r = Request::new(a, Locale::En, Kind::Expression);
            r.syntax = Some(Syntax::Latex);
            let left = outcome(&r);
            r.syntax = Some(Syntax::Unicode);
            r.input = b.into();
            let right = outcome(&r);
            assert_eq!(left.ast, right.ast, "{row}");
            count += 1;
        }
    }
    assert!(count >= 14);
    for block in guide.split("```xml\n").skip(1) {
        let src = block.split("```").next().unwrap();
        let mut r = Request::new(src, Locale::En, Kind::Expression);
        r.form = Form::Evaluate;
        assert_eq!(outcome(&r).value, "1/3");
    }
}

#[test]
fn russian_guide_subscripts() {
    let guide = include_str!("../Docs/math-ru.md");
    let section = guide
        .split_once("## Как ввести нижний индекс")
        .unwrap()
        .1
        .split("## ")
        .next()
        .unwrap();
    let mut count = 0;
    for row in section.lines().filter(|s| s.starts_with("| `")) {
        let fields = row.split('|').collect::<Vec<_>>();
        let input = inline_code(fields[1]).next().unwrap();
        let unicode = inline_code(fields[2]).next().unwrap();
        let mut q = Request::new(input, Locale::Ru, Kind::Expression);
        q.syntax = Some(Syntax::Latex);
        let rendered = outcome(&q);
        assert_eq!(rendered.text, fields[3].trim(), "{input}");
        assert_eq!(rendered.notation.unwrap().unicode, unicode, "{input}");
        q.input = rendered.text.into();
        q.direction = Direction::Parse;
        q.syntax = Some(Syntax::Unicode);
        let recovered = outcome(&q);
        assert_eq!(recovered.ast, rendered.ast, "{input}");
        assert_eq!(recovered.text, unicode, "{input}");
        count += 1;
    }
    assert_eq!(count, 5);
}

#[test]
fn russian_guide_examples() {
    let guide = include_str!("../Docs/math-ru.md");
    let rows = guide
        .lines()
        .skip_while(|line| !line.starts_with("## Примеры для редактора"))
        .take_while(|line| !line.starts_with("## Один интеграл"))
        .filter(|s| s.starts_with('|'))
        .skip(2);
    let mut count = 0;
    for row in rows {
        let fields = row.split('|').collect::<Vec<_>>();
        let src = inline_code(fields[2]).next().unwrap();
        let mut r = Request::new(src, Locale::Ru, Kind::Expression);
        r.form = Form::Evaluate;
        if let Some(defs) = inline_code(fields[3]).next() {
            r.context.insert("bindings".into(), defs.into());
        }
        let want = inline_code(fields[4]).next().unwrap();
        assert_eq!(outcome(&r).text, want, "{r:?}");
        count += 1;
    }
    assert_eq!(count, 25);
}

#[test]
fn published_readings_recover_the_displayed_formula() {
    let ru = include_str!("../Docs/math-ru.md");
    let math = include_str!("../Docs/math-v1.md");
    let check = |src: &str, locale: Locale| {
        let mut r = Request::new(src, locale, Kind::Expression);
        let rendered = outcome(&r);
        r.direction = Direction::Parse;
        r.input = rendered.text.clone().into();
        assert_eq!(outcome(&r).ast, rendered.ast, "{src}");
        rendered.text
    };
    for &locale in Locale::ALL {
        let reading = check("∫₀¹ x² dx", locale);
        assert!(
            ru.contains(&reading) && math.contains(&reading),
            "{reading}"
        );
    }

    let examples = ru
        .split_once("## Как читать вложенные выражения")
        .unwrap()
        .1
        .split("## ")
        .next()
        .unwrap();
    let mut count = 0;
    for row in examples.lines().filter(|s| s.starts_with("| `")) {
        let mut fields = row.split('|').skip(1);
        let src = inline_code(fields.next().unwrap()).next().unwrap();
        let expected = fields.next().unwrap().trim();
        assert_eq!(check(src, Locale::Ru), expected, "{src}");
        count += 1;
    }
    assert!(count >= 8);
}

#[test]
fn documented_queries_and_results() {
    let contract = include_str!("../Docs/api-v1.md").replace("\r\n", "\n");
    let mut previous = Value::Null;
    let mut pairs = 0;
    for block in contract.split("```json\n").skip(1) {
        let snippet = block.split("```").next().unwrap();
        let data = serde_json::from_str::<Value>(snippet).unwrap();
        if data.get("status").is_some() {
            assert_eq!(previous, data);
            pairs += 1;
        } else {
            let response = convert_json(snippet.as_bytes());
            assert!(matches!(response, Response::Outcome(_)), "{snippet}");
            previous = serde_json::to_value(response).unwrap();
        }
    }
    assert_eq!(pairs, 2);
}

#[test]
fn telephone_guide_lists_reversible_examples() {
    let rows = include_str!("../Docs/phones-ru.md")
        .lines()
        .filter(|s| s.starts_with('|'))
        .skip(2);
    let mut locales = std::collections::BTreeSet::new();
    for row in rows {
        let fields = row.split('|').map(str::trim).collect::<Vec<_>>();
        assert_eq!(fields.len(), 6);
        let l: Locale = fields[1].parse().unwrap();
        locales.insert(l);
        let source = inline_code(fields[2]).next().unwrap();
        let value = inline_code(fields[4]).next().unwrap();
        let mut q = Request::new(source, l, Kind::Code);
        q.context.insert("purpose".into(), "phone".into());
        let a = outcome(&q);
        assert_eq!(a.text, fields[3], "{row}");
        assert_eq!(a.value, value, "{row}");
        q.input = a.text.into();
        q.direction = Direction::Parse;
        assert_eq!(outcome(&q).value, value);
    }
    assert_eq!(locales.len(), 3);
}

#[test]
fn batch_examples() {
    let expected = [
        "-0012.50",
        "2",
        "4",
        "21",
        "1.12",
        "2.05 CNY",
        "2 km",
        "sqrt(x^2+1)",
        "5/6",
        "frac(x;2)",
        "sqrt(x^2+1)",
        "3/4",
        "1/3",
        "1/3",
        "6*x*y^2",
        "12",
        "1",
        "10",
        "120",
        "1/3",
        "true",
        "{1, 2, 3}",
        "⟨2*x, 2*y⟩",
        "x=2, y=1",
        "-2",
        "59",
        "49",
        "1/3",
        "25",
        "6",
        "ВП14-12М2",
        "Unit X12β3, 5 kg, 2 µF.",
        "额定功率12千瓦，电压220V。",
        "ДТ-12/24α",
        "2 kWh",
        "5 km/h",
        "10 W/(m²·K)",
        "2 pcs",
        "14 Mbit/s",
        "3 MiB",
        "2 thousand RUB",
        "14-12",
        "α=30°",
        "ВП14-12М2, α=30°.",
        "ОТК",
        "РД14",
        "+74951230400;ext=005",
        "+12025550100;ext=1",
        "+8613800138000;ext=105",
        "+74951230400",
        "14:05",
        "0.05 CNY",
    ];
    let lines = include_str!("../examples/queries.jsonl").lines();
    assert_eq!(lines.clone().count(), expected.len());
    for (line, value) in lines.zip(expected) {
        let Response::Outcome(Outcome::Complete(data)) = convert_json(line.as_bytes()) else {
            panic!("{line}")
        };
        assert_eq!(data.value, value);
    }
}

#[test]
fn dictionary_guide_examples_are_executable() {
    let guide = include_str!("../Docs/dictionaries-ru.md").replace("\r\n", "\n");
    let demo = parse_dictionaries(include_bytes!("../examples/dictionaries.json")).unwrap();
    let library = DictionarySet::compile(&demo).unwrap();
    let mut count = 0;
    for row in guide.lines().filter(|l| l.starts_with("| `")) {
        let fields = row
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        let s = inline_code(fields[0]).next().unwrap();
        let kind = match s {
            "ОТК" => Kind::Text,
            "2 сб.ед." => Kind::Unit,
            _ => Kind::Marking,
        };
        assert_eq!(fields.len(), 4);
        for (&locale, &text) in Locale::ALL.iter().zip(&fields[1..]) {
            let q = Request::new(s, locale, kind);
            let Outcome::Complete(a) = library.convert(&q).unwrap() else {
                panic!("{q:?}")
            };
            assert_eq!(a.text, text, "{s} {locale}");
            count += 1;
        }
    }
    assert_eq!(count, 12);
    let (_, rest) = guide.split_once("```json\n").unwrap();
    let (json, _) = rest.split_once("```").unwrap();
    let library = DictionarySet::compile(&parse_dictionaries(json.as_bytes()).unwrap()).unwrap();
    for (l, want) in [
        (
            Locale::Ru,
            "серия четырнадцать, исполнение двенадцать, модификация два",
        ),
        (
            Locale::En,
            "series fourteen, variant twelve, modification two",
        ),
        (Locale::Zh, "十四系列，十二型，第二次改型"),
    ] {
        let Outcome::Complete(a) = library
            .convert(&Request::new("ВП14-12М2", l, Kind::Marking))
            .unwrap()
        else {
            panic!()
        };
        assert_eq!(a.text, want, "{l}");
    }
}

#[test]
fn trilingual_unit_guide() {
    let source = include_str!("../Docs/units-ru.md");
    let mut count = 0;
    let mut kind = Kind::Text;
    for row in source.lines() {
        match row {
            "### Маркировки" => {
                kind = Kind::Marking;
                continue;
            }
            "### Текст" => {
                kind = Kind::Text;
                continue;
            }
            _ if !row.starts_with("| `") => continue,
            _ => {}
        }
        let cells = row
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>();
        let s = inline_code(cells[0]).next().unwrap();
        for (l, expected) in [Locale::Ru, Locale::En, Locale::Zh]
            .into_iter()
            .zip(&cells[1..])
        {
            assert_eq!(
                outcome(&Request::new(s, l, kind)).text,
                *expected,
                "{l} {s}"
            );
            count += 1;
        }
    }
    assert_eq!(count, 42);
}
