use numera::*;

const EXAMPLE: &[u8] = include_bytes!("../examples/dictionaries.json");

#[test]
fn factory_spaces_work_for_greek_indices_without_merging_numbers() {
    let mut list = list();
    list[0].entries.push(DictionaryEntry::new(
        "РД14-03Кβ",
        EntryKind::Marking,
        "особый вариант",
        "custom variant",
        "特殊型号",
    ));
    let set = DictionarySet::compile(&list).unwrap();
    for &locale in Locale::ALL {
        let expected = read("РД14-03Кα", locale, Kind::Marking, &set);
        let exception = read("РД14-03Кβ", locale, Kind::Marking, &set);
        for sample in [
            "РД 14-03Кα",
            "РД 14 - 03 Кα",
            "РД 14 - 03 К α",
            "РД14-03 К α",
            "РД14-03 Кα",
            "РД14-03К α",
            "РД14 - 03 К α",
            "РД14‑03\u{202f}Кα",
        ] {
            assert_eq!(
                read(sample, locale, Kind::Marking, &set),
                expected,
                "{sample} {locale}"
            );
            let other = sample.replace('α', "β");
            assert_eq!(
                read(&other, locale, Kind::Marking, &set),
                exception,
                "{other} {locale}"
            );
        }
    }
    assert_eq!(
        read("ВП14-12М2 α=30°", Locale::Ru, Kind::Marking, &set),
        "выключатель путевой четырнадцать двенадцать модификация два альфа равна тридцати градусам"
    );
    assert_eq!(
        read("РД14-03К α=30°", Locale::Ru, Kind::Marking, &set),
        "РД четырнадцать ноль три К альфа равна тридцати градусам"
    );
    assert!(!read("РД 1 4-03Кα", Locale::Ru, Kind::Marking, &set).contains("реле давления"));
}

#[test]
fn variable_models_have_numbered_fields_and_exact_exceptions() {
    let mut list = list();
    list[0]
        .entries
        .push(entry("РД30-01К1", "редкое исполнение"));
    let mut custom = DictionaryEntry::new(
        "ВП{1}-{2}М{3}",
        EntryKind::Pattern,
        "серия {1}, индекс {2}, тип {3}",
        "type {3}, series {1}, number {2}",
        "{3}型{1}系列{2}号",
    );
    list[0].entries.push(custom.clone());
    let set = DictionarySet::compile(&list).unwrap();
    {
        let kind = Kind::Marking;
        assert_eq!(
            read("РД30-01К1", Locale::Ru, kind, &set),
            "редкое исполнение"
        );
        assert_eq!(
            read("РД30-01Кβ", Locale::Ru, kind, &set),
            "реле давления серии тридцать, исполнение ноль один, класс бета"
        );
        assert_eq!(
            read("ВП14-12М2", Locale::En, kind, &set),
            "type two, series fourteen, number twelve"
        );
        assert_eq!(
            read("ВП14‑12М2", Locale::Zh, kind, &set),
            "二型十四系列十二号"
        );
        assert_eq!(
            read("ВП 14 - 12 М2", Locale::Zh, kind, &set),
            "二型十四系列十二号"
        );
        assert_eq!(
            read("ВП14-12М2,5", Locale::Ru, kind, &set),
            "серия четырнадцать, индекс двенадцать, тип две целых пять десятых"
        );
    }
    assert_eq!(
        read(
            "Модель ВП14-12М2, угол α=30°.",
            Locale::Ru,
            Kind::Marking,
            &set
        ),
        "Модель серия четырнадцать, индекс двенадцать, тип два, угол альфа равен тридцати градусам."
    );
    assert!(!read("РД30-01К1Л", Locale::Ru, Kind::Marking, &set).contains("реле давления"));
    for bad in [
        "{0} {2} {3}",
        "{1} {2}",
        "{1}{1}{2}{3}",
        "{1}{2}{4}",
        "{1}{2}{3}{}",
    ] {
        custom.zh = bad.into();
        let mut d = UserDictionary::new("new");
        d.entries.push(custom.clone());
        assert!(DictionarySet::compile(&[d]).is_err(), "accepted {bad}");
    }
}

fn list() -> Vec<UserDictionary> {
    parse_dictionaries(EXAMPLE).unwrap()
}

fn run(set: &DictionarySet, q: &Request) -> Box<Output> {
    match set.convert(q) {
        Ok(Outcome::Complete(a)) => a,
        result => panic!("{q:?}: {result:?}"),
    }
}

fn read(s: &str, l: Locale, kind: Kind, d: &DictionarySet) -> String {
    run(d, &Request::new(s, l, kind)).text
}

#[test]
fn factory_entries_and_prose_in_every_language() {
    let set = DictionarySet::compile(&list()).unwrap();
    for kind in [Kind::Text, Kind::Marking] {
        assert_eq!(
            read("2 сб.ед. α=30°.", Locale::Ru, kind, &set),
            "Две сборочные единицы. Альфа равна тридцати градусам."
        );
    }
    assert_eq!(
        read("от 1 до 2 сб.ед.", Locale::Ru, Kind::Text, &set),
        "от одной до двух сборочных единиц."
    );
    for (l, device, dept, count) in [
        (
            Locale::Ru,
            "выключатель путевой четырнадцать двенадцать модификация два",
            "отдел технического контроля",
            "Две сборочные единицы",
        ),
        (
            Locale::En,
            "limit switch fourteen twelve modification two",
            "quality control department",
            "Two assemblies",
        ),
        (
            Locale::Zh,
            "行程开关 十四 十二 改型 二",
            "质量控制部",
            "两个组件",
        ),
    ] {
        for s in [
            "ВП14-12М2",
            "ВП14‑12М2",
            "ВП１４-１２М２",
            "ВП 14 - 12 М2",
            "ВП-14-12М2",
        ] {
            {
                let kind = Kind::Marking;
                let out = run(&set, &Request::new(s, l, kind));
                assert_eq!(out.text, device, "{kind} {s} {l}");
                assert!(out.rules.iter().any(|r| r == "dictionary.user"));
            }
        }
        let src = "ОТК, ВП14-12М2.\n2 сб.ед.";
        let out = run(&set, &Request::new(src, l, Kind::Marking));
        assert_eq!(out.text, format!("{dept}, {device}.\n{count}."));
        assert_eq!(out.source, src);
        assert_eq!(out.value, src);
        assert!(out.applied_context.is_empty());
        for kind in [Kind::Marking, Kind::Text] {
            assert_eq!(read("ОТК", l, kind, &set), dept);
        }
    }
    assert_eq!(
        read("ВП14-12М2, α=30°.", Locale::Ru, Kind::Marking, &set),
        "выключатель путевой четырнадцать двенадцать модификация два, альфа равна тридцати градусам."
    );
    assert_eq!(
        read("ВП007β2", Locale::Ru, Kind::Marking, &set),
        "выключатель путевой ноль ноль семь бета два"
    );
    assert_eq!(
        read("ОВП14-12М2", Locale::Ru, Kind::Marking, &set),
        "ОВП четырнадцать двенадцать модификация два"
    );
    assert_eq!(
        read(
            "ВП14-12М2",
            Locale::Ru,
            Kind::Marking,
            &DictionarySet::default()
        ),
        "ВП четырнадцать двенадцать М два"
    );
}

fn entry(key: &str, label: &str) -> DictionaryEntry {
    DictionaryEntry::new(key, EntryKind::Term, label, label, label)
}

#[test]
fn longest_whole_keys_override_fragments_and_do_not_recurse() {
    let mut list = list();
    list[0].entries.extend([
        entry("ВП14-12М2", "Опытный ВП17"),
        entry("ВП14", "короткий"),
        entry("ОТК ЦЕХ", "бригада"),
        entry("ЦЕХ", "ОТК"),
        entry("ТУ.", "условия"),
        entry("ДП", "пост"),
        entry("阀门", "阀"),
    ]);
    let set = DictionarySet::compile(&list).unwrap();
    let r = |s| read(s, Locale::Ru, Kind::Marking, &set);
    assert_eq!(
        r("ВП14-12М2, ВП14, ВП14‑12М3."),
        "Опытный ВП17, короткий, выключатель путевой четырнадцать двенадцать модификация три."
    );
    assert_eq!(
        r("ОТК ЦЕХ / ЦЕХ, ОТК."),
        "бригада / ОТК, отдел технического контроля."
    );
    assert_eq!(
        r("ОТКАЗ, СОТК, отк, ДПА, ДП."),
        "ОТКАЗ, СОТК, отк, ДПА, пост."
    );
    assert_eq!(r("ТУ. завода. ТУ."), "условия завода. условия.");
    assert_eq!(r("检查阀门。"), "检查阀。");
    assert_eq!(
        read("ВП14-12М2", Locale::Ru, Kind::Marking, &set),
        "Опытный ВП17"
    );
}

#[test]
fn units_agree_and_roundtrip() {
    let set = DictionarySet::compile(&list()).unwrap();
    for (s, ru, en, zh) in [
        ("1", "одна сборочная единица", "one assembly", "一个组件"),
        ("2", "две сборочные единицы", "two assemblies", "两个组件"),
        (
            "12",
            "двенадцать сборочных единиц",
            "twelve assemblies",
            "十二个组件",
        ),
        (
            "21",
            "двадцать одна сборочная единица",
            "twenty-one assemblies",
            "二十一个组件",
        ),
        (
            "2.5",
            "две целых пять десятых сборочной единицы",
            "two point five assemblies",
            "二点五个组件",
        ),
    ] {
        for (l, expected) in [(Locale::Ru, ru), (Locale::En, en), (Locale::Zh, zh)] {
            let mut q = Request::new(format!("{s}сб.ед."), l, Kind::Unit);
            let out = run(&set, &q);
            assert_eq!(out.text, expected);
            assert_eq!(out.value, format!("{s} сб.ед."));
            assert_eq!(out.applied_context["unit"], "сб.ед.");
            q.input = out.text.into();
            q.direction = Direction::Parse;
            assert_eq!(run(&set, &q).value, out.value);
            q.context = out.applied_context;
            assert_eq!(run(&set, &q).value, out.value);
            q.direction = Direction::Render;
            q.input = s.into();
            assert_eq!(run(&set, &q).text, expected);
        }
    }
    assert_eq!(
        read("от 1 сб.ед. до 5 сб.ед.", Locale::Ru, Kind::Text, &set),
        "от одной сборочной единицы до пяти сборочных единиц."
    );
    assert_eq!(
        read("через 1 сб.ед.", Locale::Ru, Kind::Text, &set),
        "через одну сборочную единицу."
    );
    let mut q = Request::new(21, Locale::Ru, Kind::Unit);
    q.context.insert("unit".into(), "сб.ед.".into());
    assert_eq!(run(&set, &q).text, "двадцать одна сборочная единица");
}

#[test]
fn factory_meanings_cannot_hide_ordinary_terms_or_units() {
    let mut shop = UserDictionary::new("Factory");
    for (key, label) in [
        ("ОТК", "серия"),
        ("сб.ед.", "модуль"),
        ("КТ.01", "контроллер"),
        ("АП12", "аппарат"),
        ("阀门", "клапан"),
    ] {
        shop.entries.push(DictionaryEntry::new(
            key,
            EntryKind::Marking,
            label,
            label,
            label,
        ));
    }
    let mut d = list();
    d.push(shop);
    for _ in 0..2 {
        let set = DictionarySet::compile(&d).unwrap();
        let text = |s| read(s, Locale::Ru, Kind::Text, &set);
        let model = |s| read(s, Locale::Ru, Kind::Marking, &set);
        assert_eq!(
            text("ОТК, 2 сб.ед."),
            "отдел технического контроля, две сборочные единицы."
        );
        assert_eq!(text("АП12"), "АП12");
        assert_eq!(model("ОТК"), "серия");
        assert_eq!(model("ОТК14"), "серия четырнадцать");
        assert_eq!(
            model("Марка КТ.01, АП₁₂ и 阀门."),
            "Марка контроллер, аппарат и клапан."
        );
        assert_eq!(model("АП123"), "АП сто двадцать три");
        assert_eq!(
            read("2 сб.ед.", Locale::En, Kind::Unit, &set),
            "two assemblies"
        );
        d.reverse();
    }
}

#[test]
fn order_and_scope_are_explicit() {
    let mut d = list();
    let mut other = UserDictionary::new("Сервис");
    other.entries.push(entry("ОТК", "приёмка"));
    d.insert(0, other);
    let set = DictionarySet::compile(&d).unwrap();
    let mut q = Request::new("ОТК", Locale::Ru, Kind::Text);
    assert_eq!(run(&set, &q).text, "приёмка");
    d[0].enabled = false;
    assert_eq!(
        run(&DictionarySet::compile(&d).unwrap(), &q).text,
        "отдел технического контроля"
    );
    q.dictionaries = d.clone();
    let json = serde_json::to_vec(&q).unwrap();
    let answer = run(&set, &parse_request(&json).unwrap());
    assert_eq!(answer.text, "отдел технического контроля");
    assert!(!serde_json::to_string(&answer).unwrap().contains("Сервис"));
    d[1].enabled = false;
    q.dictionaries = d;
    assert_eq!(run(&set, &q).text, "ОТК");
    q.dictionaries.clear();
    assert_eq!(run(&set, &q).text, "приёмка");
    assert_eq!(run(&DictionarySet::default(), &q).text, "ОТК");
    assert!(!serde_json::to_string(&q).unwrap().contains("dictionaries"));
}

#[test]
fn dictionaries_cannot_change_arithmetic_or_phone_numbers() {
    let mut d = UserDictionary::new("Shop");
    d.entries = vec![
        entry("R", "device"),
        entry("α", "alpha"),
        entry("12", "dozen"),
        entry("x", "special"),
    ];
    let set = DictionarySet::compile(&[d]).unwrap();
    let mut q = Request::new("12", Locale::En, Kind::Code);
    q.context.insert("purpose".into(), "phone".into());
    assert_eq!(run(&set, &q).text, "one two");
    q.context.clear();
    q.kind = Kind::Expression;
    q.input = "α=30°".into();
    assert_eq!(run(&set, &q).text, "Alpha equals thirty degrees.");
    q.input = "12+12".into();
    q.form = Form::Evaluate;
    assert_eq!(run(&set, &q).value, "24");
}

#[test]
fn malformed_and_oversized_dictionaries_never_partly_apply() {
    for (j, expected) in [
        (
            r#"{"name":"new","entries":[{"key":"ABC","ru":"РУ","en":"EN"}]}"#,
            ErrorCode::InvalidFormat,
        ),
        (
            r#"{"name":"new","entries":[{"key":"ABC","ru":"РУ","en":"EN","zh":"  "}]}"#,
            ErrorCode::InvalidContext,
        ),
        (
            r#"{"name":"bad","entries":[],"path":"external"}"#,
            ErrorCode::InvalidFormat,
        ),
        (
            r#"{"name":"bad","name":"second","entries":[]}"#,
            ErrorCode::InvalidFormat,
        ),
        (
            r#"{"name":"a","entries":[{"key":"x","ru":"а","en":"a","zh":"啊","forms":{}}]}"#,
            ErrorCode::InvalidContext,
        ),
        (
            r#"[{"name":"ABC","entries":[]},{"name":"abc","entries":[]}]"#,
            ErrorCode::Conflict,
        ),
    ] {
        assert_eq!(
            parse_dictionaries(j.as_bytes()).unwrap_err().code,
            expected,
            "{j}"
        );
    }
    let mut d = UserDictionary::new("Дубликат");
    d.entries = vec![entry("ВП-14", "первый"), entry("ВП‑14", "второй")];
    let mut q = Request::new("ВП-14", Locale::En, Kind::Text);
    q.dictionaries.push(d);
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::Conflict);
    q.dictionaries[0].entries = vec![entry("A", &"б".repeat(257))];
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::LimitExceeded);
    q.dictionaries[0].entries = vec![entry("A", &"б".repeat(256))];
    q.input = "A ".repeat(512).into();
    assert_eq!(
        convert(&q).unwrap_err().field.as_deref(),
        Some("response_bytes")
    );
    let bytes = vec![0; limits::DICTIONARY_BYTES + 1];
    assert_eq!(
        read_dictionaries(bytes.as_slice())
            .unwrap_err()
            .field
            .as_deref(),
        Some("dictionary_bytes")
    );
    let bytes = [b"\xef\xbb\xbf" as &[u8], EXAMPLE].concat();
    assert_eq!(read_dictionaries(bytes.as_slice()).unwrap(), list());
}
