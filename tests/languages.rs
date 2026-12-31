//! Fixed language expectations, independent of the forward/reverse equivalence tests.
use numera::*;

fn complete(req: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(req).unwrap_or_else(|e| panic!("{req:?} {e:?}")) else {
        panic!("context was complete: {req:?}");
    };
    a
}

#[test]
fn russian_cases_and_ordinal_endings() {
    // R1, R3. Every oblique part of the cardinal changes, only the last
    // component of an ordinal changes. Include the soft stem of третий.
    let mut r = Request::new(243, Locale::Ru, Kind::Integer);
    r.context.insert("noun".into(), "стол".into());
    for (case, cardinal, ordinal, mixed) in [
        (
            "nominative",
            "двести сорок три стола",
            "двести сорок третий стол",
            "243-й стол",
        ),
        (
            "genitive",
            "двухсот сорока трёх столов",
            "двести сорок третьего стола",
            "243-го стола",
        ),
        (
            "dative",
            "двумстам сорока трём столам",
            "двести сорок третьему столу",
            "243-му столу",
        ),
        (
            "accusative",
            "двести сорок три стола",
            "двести сорок третий стол",
            "243-й стол",
        ),
        (
            "instrumental",
            "двумястами сорока тремя столами",
            "двести сорок третьим столом",
            "243-м столом",
        ),
        (
            "prepositional",
            "двухстах сорока трёх столах",
            "двести сорок третьем столе",
            "243-м столе",
        ),
    ] {
        r.context.insert("case".into(), case.into());
        for (f, want) in [
            (Form::Words, cardinal),
            (Form::Ordinal, ordinal),
            (Form::Mixed, mixed),
        ] {
            r.form = f;
            let out = complete(&r);
            assert_eq!(out.text, want);
            let mut inv = r.clone();
            inv.direction = Direction::Parse;
            inv.input = want.into();
            assert_eq!(complete(&inv).value, "243");
        }
    }
    for (n, word) in [
        (1000, "тысячный"),
        (3000, "трёхтысячный"),
        (40000, "сорокатысячный"),
        (100000, "стотысячный"),
        (120000, "стодвадцатитысячный"),
        (240000, "двухсотсорокатысячный"),
    ] {
        let mut r = Request::new(n, Locale::Ru, Kind::Ordinal);
        r.context.insert("profile".into(), "citation".into());
        assert_eq!(complete(&r).text, word);
        r.direction = Direction::Parse;
        r.input = word.into();
        assert_eq!(complete(&r).value, n.to_string());
    }
}

#[test]
fn spelling_of_rank_and_collective_forms() {
    for (n, case, gender, want) in [
        (4, "nominative", "feminine", "4-я"),
        (3, "nominative", "neuter", "3-е"),
        (3, "accusative", "feminine", "3-ю"),
        (4, "accusative", "feminine", "4-ю"),
        (4, "genitive", "neuter", "4-го"),
        (21, "prepositional", "masculine", "21-м"),
    ] {
        let mut q = Request::new(n, Locale::Ru, Kind::Ordinal);
        q.form = Form::Mixed;
        q.context = Context::from([
            ("case".into(), case.into()),
            ("gender".into(), gender.into()),
        ]);
        assert_eq!(complete(&q).text, want);
    }
    let mut q = Request::new(3, Locale::Ru, Kind::Integer);
    q.form = Form::Collective;
    for (case, word) in [
        ("nominative", "трое"),
        ("genitive", "троих"),
        ("dative", "троим"),
        ("instrumental", "троими"),
        ("prepositional", "троих"),
    ] {
        q.context.insert("case".into(), case.into());
        assert_eq!(complete(&q).text, word);
    }
}

#[test]
fn us_ordinal_exceptions_and_chinese_ranks() {
    for (n, word, mixed) in [
        (0, "zeroth", "0th"),
        (4, "fourth", "4th"),
        (8, "eighth", "8th"),
        (11, "eleventh", "11th"),
        (12, "twelfth", "12th"),
        (13, "thirteenth", "13th"),
        (20, "twentieth", "20th"),
        (21, "twenty-first", "21st"),
        (22, "twenty-second", "22nd"),
        (23, "twenty-third", "23rd"),
        (112, "one hundred twelfth", "112th"),
        (120, "one hundred twentieth", "120th"),
    ] {
        let mut q = Request::new(n, Locale::En, Kind::Ordinal);
        assert_eq!(complete(&q).text, word);
        q.form = Form::Mixed;
        assert_eq!(complete(&q).text, mixed);
    }
    for (s, n) in [
        ("两千二百二十二", "2222"),
        ("二千两百二十二", "2222"),
        ("一亿零二", "100000002"),
        ("一万亿零一", "1000000000001"),
        ("〇〇十二", "0012"),
    ] {
        let mut q = Request::new(s, Locale::Zh, Kind::Integer);
        q.direction = Direction::Parse;
        assert_eq!(complete(&q).value, n);
    }
    for s in ["两十", "第两", "第二十两"] {
        let mut q = Request::new(
            s,
            Locale::Zh,
            if s.starts_with('第') {
                Kind::Ordinal
            } else {
                Kind::Integer
            },
        );
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err());
    }
}

#[test]
fn operator_dictionary_in_every_locale() {
    // M1 and M2. Each row is a spoken reading, not only an AST comparison.
    for (op, ru, en, zh) in [
        ("+", "плюс", "plus", "加"),
        ("-", "минус", "minus", "减"),
        ("*", "умножить на", "times", "乘以"),
        ("/", "разделить на", "divided by", "除以"),
        ("=", "равно", "equals", "等于"),
        ("!=", "не равно", "does not equal", "不等于"),
        (
            "≈",
            "приблизительно равно",
            "approximately equals",
            "约等于",
        ),
        ("<", "меньше", "is less than", "小于"),
        (">", "больше", "is greater than", "大于"),
        (
            "<=",
            "меньше или равно",
            "is less than or equal to",
            "小于等于",
        ),
        (
            ">=",
            "больше или равно",
            "is greater than or equal to",
            "大于等于",
        ),
        ("^", "в степени", "to the power of", "的"),
    ] {
        for (locale, text) in [
            (
                Locale::Ru,
                match op {
                    "<" | ">" => format!("Два {ru} трёх."),
                    "<=" | ">=" => format!("Два {ru} трём."),
                    "^" => "Два в кубе.".into(),
                    _ => format!("Два {ru} три."),
                },
            ),
            (
                Locale::En,
                if op == "^" {
                    "Two cubed.".into()
                } else {
                    format!("Two {en} three.")
                },
            ),
            (
                Locale::Zh,
                if op == "^" {
                    "二的立方。".into()
                } else {
                    format!("二{zh}三。")
                },
            ),
        ] {
            let formula = format!("2{op}3");
            let mut req = Request::new(formula.clone(), locale, Kind::Expression);
            assert_eq!(complete(&req).text, text);
            req.input = text.into();
            req.direction = Direction::Parse;
            assert_eq!(complete(&req).value, formula);
        }
    }
}
