use numera::*;

fn run(q: &Request) -> Box<Output> {
    let start = std::time::Instant::now();
    let output = convert(q).unwrap_or_else(|e| panic!("{q:?} after {:?}: {e:?}", start.elapsed()));
    let Outcome::Complete(out) = output else {
        panic!("{q:?}: {output:?}")
    };
    out
}

fn read(s: &str, l: Locale) -> String {
    run(&Request::new(s, l, Kind::Text)).text
}

fn model(s: &str, l: Locale) -> String {
    let out = run(&Request::new(s, l, Kind::Marking));
    assert_eq!(out.source, s);
    assert_eq!(out.value, s);
    assert!(out.notation.is_none());
    out.text
}

#[test]
fn calendar_fields_in_running_text_use_the_date_and_clock_readers() {
    assert_eq!(read("Call 12:30.", Locale::En), "Call twelve thirty PM.");
    for (l, input, expected) in [
        (
            Locale::Ru,
            "Сегодня 1 сентября.",
            "Сегодня первое сентября.",
        ),
        (
            Locale::Ru,
            "Родился 1 сентября 2000 г.",
            "Родился первого сентября двухтысячного года.",
        ),
        (
            Locale::Ru,
            "К 03.03.2001 г.",
            "К третьему марта две тысячи первого года.",
        ),
        (
            Locale::Ru,
            "Встреча состоится 2 сентября 2025 г. в 14:31.",
            "Встреча состоится второго сентября две тысячи двадцать пятого года в четырнадцать часов тридцать одну минуту.",
        ),
        (
            Locale::Ru,
            "Звоните с 08:00 до 19:45.",
            "Звоните с восьми часов до девятнадцати часов сорока пяти минут.",
        ),
        (
            Locale::Ru,
            "В 14:01:21",
            "В четырнадцать часов одну минуту двадцать одну секунду",
        ),
        (
            Locale::Ru,
            "Телефон +7 (495) 123-45-67. Звоните в 14:30.",
            "Телефон плюс семь, четыреста девяносто пять, сто двадцать три, сорок пять, шестьдесят семь. Звоните в четырнадцать часов тридцать минут.",
        ),
        (
            Locale::En,
            "Meeting on 12/24/2025 at 3:05 p.m.",
            "Meeting on December twenty-fourth, two thousand twenty-five at three oh five PM.",
        ),
        (
            Locale::En,
            "Phone +1 (202) 555-0100. Call at 9:05 am.",
            "Phone plus one two zero two five five five zero one zero zero. Call at nine oh five AM.",
        ),
        (
            Locale::Zh,
            "2024年2月29日14:30。",
            "二零二四年二月二十九日十四点三十分。",
        ),
        (
            Locale::Zh,
            "电话：+86 138 0013 8000，联系时间14:30。",
            "电话：加八六幺三八零零幺三八零零零，联系时间十四点三十分。",
        ),
        (
            Locale::Ru,
            "Отношение 12:30 и масштаб 1:10.",
            "Отношение двенадцать к тридцати и масштаб один к десяти.",
        ),
        (
            Locale::En,
            "Ratio: 12:30, scale 1:10.",
            "Ratio: twelve to thirty, scale one to ten.",
        ),
        (
            Locale::Zh,
            "比例12:30和时间08:05",
            "比例十二比三十和时间八点零五分",
        ),
        (Locale::Ru, "2∶3", "два к трём"),
    ] {
        assert_eq!(read(input, l), expected, "{input:?}");
    }
    for &l in Locale::ALL {
        for (kind, token) in [
            (Kind::Date, "2024-02-29"),
            (Kind::Date, "29.02.2024"),
            (Kind::Time, "08:05"),
            (Kind::Time, "12:00 AM"),
            (Kind::Time, "03:00:00Z"),
            (Kind::Time, "14:01 UTC+03:00"),
        ] {
            let expected = run(&Request::new(token, l, kind)).text;
            assert_eq!(read(token, l), expected, "{l} {token}");
        }
    }
    assert!(!read("03/04/2025", Locale::En).contains("April"));
    assert!(!read("Version 12.04.2009.6", Locale::En).contains("April"));
    assert!(!read("Score 21:20", Locale::En).contains("PM"));
}

#[test]
fn model_boundaries_are_not_arithmetic() {
    for s in [
        "ВП14-12М2",
        "ВП14‑12М2",
        "ВП14−12М2",
        "ВП14–12М2",
        "ВП14_12М2",
        "ВП１４-１２М２",
    ] {
        for (l, w) in [
            (Locale::Ru, "ВП четырнадцать двенадцать М два"),
            (Locale::En, "ВП fourteen twelve М two"),
            (Locale::Zh, "ВП 十四 十二 М 二"),
        ] {
            let out = run(&Request::new(s, l, Kind::Marking));
            assert_eq!(out.text, w, "{l} {s}");
            assert!(out.notation.is_none());
        }
    }
    for (s, w) in [
        ("МТЗ-82", "МТЗ восемьдесят два"),
        ("X007β12", "X ноль ноль семь бета двенадцать"),
        ("ТУ-103А2", "ТУ сто три А два"),
        ("Δ12γ03", "дельта двенадцать гамма ноль три"),
        (
            "КМ-14β3, μ=0,5 и 20 мкм.",
            "КМ четырнадцать бета три, мю=ноль целых пять десятых и двадцать микрометров.",
        ),
        ("Серия 3М-42Б7", "Серия три М сорок два Б семь"),
        ("R1C2", "R один C два"),
        ("ДТ-12/24α", "ДТ двенадцать дробь двадцать четыре альфа"),
        (
            "ГП-24-УХЛ4,5",
            "ГП двадцать четыре УХЛ четыре целых пять десятых",
        ),
        (
            "R₁, β₂, 𝛼12, Ω12, ϑ3",
            "R один, бета два, альфа двенадцать, омега двенадцать, тета три",
        ),
    ] {
        assert_eq!(model(s, Locale::Ru), w, "{s}");
    }
}

#[test]
fn field_dots_and_spaces_preserve_nearby_quantities_and_stops() {
    for (s, expected) in [
        ("ВП 14-12", "ВП четырнадцать двенадцать"),
        ("ВП 14 - 12", "ВП четырнадцать двенадцать"),
        ("ВП14 - 12", "ВП четырнадцать двенадцать"),
        ("ВП - 14", "ВП четырнадцать"),
        ("ВП 14 М 2", "ВП четырнадцать М два"),
        ("ВП 14 12 М2", "ВП четырнадцать двенадцать М два"),
        (
            "ВП 14-12 220В",
            "ВП четырнадцать двенадцать двести двадцать вольт",
        ),
        (
            "ГОСТ 2.105-2019",
            "ГОСТ два сто пять две тысячи девятнадцать",
        ),
        (
            "ГОСТ Р 7.0.100-2018.",
            "ГОСТ Р семь ноль сто две тысячи восемнадцать.",
        ),
        (
            "ГОСТ 12.1.005-88",
            "ГОСТ двенадцать один ноль ноль пять восемьдесят восемь",
        ),
        ("КТ.01 20 В", "КТ ноль один двадцать вольт"),
        ("Модель Mk.14-007", "Модель Mk четырнадцать ноль ноль семь"),
        ("K1.2.3", "K один два три"),
        ("TX-1.25M", "TX одна целая двадцать пять сотых M"),
        (
            "A1.B2-C3, α=30°.",
            "A один B два C три, альфа равна тридцати градусам.",
        ),
    ] {
        assert_eq!(model(s, Locale::Ru), expected, "{s}");
    }
    assert_eq!(
        model("Mk.14-007.", Locale::En),
        "Mk fourteen zero zero seven."
    );
    assert_eq!(model("K1.2.3", Locale::Zh), "K 一 二 三");
}

#[test]
fn mixed_prose_keeps_layout_and_resolves_symbols_by_context() {
    for (s, w) in [
        (
            " ВП14-12М2,\t220 В, 50 Гц.\r\nα=30°.\n",
            " ВП четырнадцать двенадцать М два,\tдвести двадцать вольт, пятьдесят герц.\r\nАльфа равна тридцати градусам.\n",
        ),
        (
            "Масса 500 г. Выпуск в 2025 г.",
            "Масса пятьсот граммов. Выпуск в две тысячи двадцать пятом году.",
        ),
        (
            "45°30′15″",
            "сорок пять градусов тридцать угловых минут пятнадцать угловых секунд",
        ),
        ("230 В/50 Гц", "двести тридцать вольт/пятьдесят герц"),
        (
            "2 тыс. руб. и 5 млн руб.",
            "Две тысячи рублей и пять миллионов рублей.",
        ),
        ("2 шт., 3 кг.", "Две штуки, три килограмма."),
        (
            "−20 °C, 0,5 л и 2 м²",
            "минус двадцать градусов Цельсия, ноль целых пять десятых литра и два квадратных метра",
        ),
        ("Длина 2 м и 3 см.", "Длина два метра и три сантиметра."),
        (
            "Ω12, 12 Ω и 12 мкА",
            "омега двенадцать, двенадцать ом и двенадцать микроампер",
        ),
        (
            "Буквы Φ φ ϕ Σ ς ϵ Π θ ϑ Ρ ϱ µ Δ ∆",
            "Буквы фи фи фи сигма сигма эпсилон пи тета тета ро ро мю дельта дельта",
        ),
        ("км/ч", "километр в час"),
        ("м^2", "квадратный метр"),
        ("MΩ", "мегаом"),
        ("Ω", "омега"),
        (
            "Обычный текст без изменений.",
            "Обычный текст без изменений.",
        ),
    ] {
        assert_eq!(model(s, Locale::Ru), w, "{s}");
    }
    assert_eq!(
        model("Unit X12β3, 5 kg, 2 µF.", Locale::En),
        "Unit X twelve beta three, five kilograms, two microfarads."
    );
    assert_eq!(
        read("功率为12千瓦，电压为220V。", Locale::Zh),
        "功率为十二千瓦，电压为二百二十伏特。"
    );
    assert_eq!(
        read("5 kg / 5 кг / 5 千克", Locale::Zh),
        "五千克 / 五千克 / 五千克"
    );
    assert_eq!(
        read("5 kg / 5 кг / 5 千克", Locale::En),
        "five kilograms / five kilograms / five kilograms"
    );
}

#[test]
fn all_modern_greek_letters_and_variants_work_in_codes() {
    let names = "альфа бета гамма дельта эпсилон дзета эта тета йота каппа лямбда мю ню кси омикрон пи ро сигма тау ипсилон фи хи пси омега";
    for (c, name) in "αβγδεζηθικλμνξοπρστυφχψω".chars().zip(names.split(' '))
    {
        let upper = c.to_uppercase().next().unwrap();
        let symbol = format!("B{upper}31{c}14");
        assert_eq!(
            model(&symbol, Locale::Ru),
            format!("B {name} тридцать один {name} четырнадцать")
        );
        for l in [Locale::En, Locale::Zh] {
            let a = model(&symbol, l);
            assert!(!a.contains([upper, c, '1', '4', '3']));
            assert_eq!(
                a.split_whitespace().nth(1),
                Some(read(&c.to_string(), l).as_str())
            );
        }
    }
}

#[test]
fn scientific_e_requires_a_measurement_in_prose() {
    assert_eq!(
        model("Модель 3E12 серии А", Locale::Ru),
        "Модель три E двенадцать серии А"
    );
    assert_eq!(
        read("Питание 2E3 В.", Locale::Ru),
        "Питание две тысячи вольт."
    );
    assert_eq!(
        model("Model 3E12345", Locale::En),
        "Model three E twelve thousand three hundred forty-five"
    );
    let mut q = Request::new("0.25e3", Locale::Ru, Kind::Unit);
    q.context.insert("unit".into(), "mA".into());
    assert_eq!(run(&q).value, "250 mA");
}

#[test]
fn longest_abbreviations_and_separated_markings() {
    for s in [
        "ВП 14 - 12 М2",
        "ВП14 - 12М2",
        "ВП - 14 - 12 М 2",
        "ВП-14-12М2",
        "ВП 14-12 М2",
    ] {
        assert_eq!(
            model(s, Locale::Ru),
            "ВП четырнадцать двенадцать М два",
            "{s}"
        );
    }
    for (s, w) in [
        (
            "Расход 5 л/100 км.",
            "Расход пять литров на сто километров.",
        ),
        (
            "Давление 760 мм. рт. ст.",
            "Давление семьсот шестьдесят миллиметров ртутного столба.",
        ),
        ("2 шт., 2 шт. Склад", "Две штуки, две штуки. Склад"),
        ("Модели Ω2 и Ω3", "Модели омега два и омега три"),
        ("5 10³ шт.", "Пять тысяч штук."),
        ("2 кВт·ч/100 км", "два киловатт-часа на сто километров"),
    ] {
        assert_eq!(model(s, Locale::Ru), w, "{s}");
    }
}

#[test]
fn numeric_codes_phones_and_mathematical_names_stay_distinct() {
    let mut q = Request::new("14-12", Locale::Ru, Kind::Code);
    assert_eq!(run(&q).text, "один четыре один два");
    q.context.insert("purpose".into(), "marking".into());
    assert_eq!(convert(&q).unwrap_err().code, ErrorCode::InvalidContext);
    q.context.clear();
    q.kind = Kind::Marking;
    assert_eq!(run(&q).text, "четырнадцать двенадцать");
    q.form = Form::Digits;
    q.input = "А14-12Б".into();
    assert_eq!(run(&q).text, "А один четыре один два Б");
    q.kind = Kind::Code;
    q.context.insert("purpose".into(), "phone".into());
    assert!(convert(&q).is_err());
    q.input = "+001-12".into();
    assert_eq!(run(&q).value, "+00112");
    let id = run(&Request::new("x_2", Locale::Ru, Kind::Identifier));
    assert_eq!(id.text, "икс подчёркивание два");
    assert!(id.notation.is_some());
    let mut unparseable = Request::new("ВП14-12М2", Locale::Ru, Kind::Marking);
    unparseable.direction = Direction::Parse;
    assert_eq!(
        convert(&unparseable).unwrap_err().code,
        ErrorCode::Unsupported
    );
}

#[test]
fn spaced_models_dimensions_and_names() {
    for (s, w) in [
        ("ВП 14-12 М2", "ВП четырнадцать двенадцать М два"),
        (
            "Серия ВП 14-12М2, № 012",
            "Серия ВП четырнадцать двенадцать М два, номер ноль двенадцать",
        ),
        ("ДЛИНА 10–12 мм", "ДЛИНА десять–двенадцать миллиметров"),
        (
            "2×3 м, 4x5см, 20х30х40 мм.",
            "Два на три метра, четыре на пять сантиметров, двадцать на тридцать на сорок миллиметров.",
        ),
        (
            "Единицы: км, кг, см², м/с, кВт·ч.",
            "Единицы: километр, килограмм, квадратный сантиметр, метр в секунду, киловатт-час.",
        ),
        (
            "Номинал 4,7кОм ±5%.",
            "Номинал четыре целых семь десятых килоома плюс-минус пять процентов.",
        ),
        (
            "Ток (мА), ёмкость (μF).",
            "Ток (миллиампер), ёмкость (микрофарад).",
        ),
        (
            "Δ, Ω, μ, М2, Ω12, β₁.",
            "Дельта, омега, мю, М два, омега двенадцать, бета один.",
        ),
        ("X\\alpha12 и Q\\beta3", "X альфа двенадцать и Q бета три"),
        (
            "Маркировка R12, напряжение 220В/50Гц",
            "Маркировка R двенадцать, напряжение двести двадцать вольт/пятьдесят герц",
        ),
        (
            "В 2024 г. 1 ГВт и 6 МВт.",
            "В две тысячи двадцать четвёртом году один гигаватт и шесть мегаватт.",
        ),
        ("10 W m^-2 K^-1.", "Десять ватт на квадратный метр-кельвин."),
        (
            "От 1 до 2 с, от 2 до 3 м.",
            "От одной до двух секунд, от двух до трёх метров.",
        ),
        (
            "до 21 кВт·ч и около 11 кг.",
            "до двадцати одного киловатт-часа и около одиннадцати килограммов.",
        ),
        (
            "от 1,1 до 3,5 мм",
            "от одной целой одной десятой до трёх целых пяти десятых миллиметра",
        ),
        ("Через 1 мин. за 1 с.", "Через одну минуту за одну секунду."),
    ] {
        assert_eq!(model(s, Locale::Ru), w, "{s}");
    }
    assert_eq!(
        model("№12, 4x5 mm, 3 mA, Δ13-42.", Locale::En),
        "Number twelve, four by five millimeters, three milliamperes, delta thirteen forty-two."
    );
    assert_eq!(
        model("№12, 4x5 mm, 3 mA, Δ13-42.", Locale::Zh),
        "编号十二, 四乘五毫米, 三毫安培, 德尔塔 十三 四十二."
    );
    assert_eq!(
        read("12,5 кВт·ч ±2%", Locale::En),
        "twelve point five kilowatt-hours plus or minus two percent"
    );
    assert_eq!(
        read("12,5 кВт·ч ±2%", Locale::Zh),
        "十二点五千瓦时 正负百分之二"
    );
    assert_eq!(
        read("2.5 kW at 10 V in 5 s.", Locale::En),
        "Two point five kilowatts at ten volts in five seconds."
    );
    assert_eq!(
        run(&Request::new("А 14 – 12 М 2", Locale::Ru, Kind::Marking)).text,
        "А четырнадцать двенадцать М два"
    );
    assert_eq!(
        run(&Request::new("Δ", Locale::Ru, Kind::Marking)).text,
        "дельта"
    );
}

#[test]
fn exceeding_limits_cannot_partially_expand_a_number() {
    for &l in Locale::ALL {
        for (kind, input) in [
            (Kind::Text, "1".repeat(1025)),
            (Kind::Unit, format!("{} kg", "2".repeat(1025))),
            (Kind::Marking, format!("A{}-B", "3".repeat(1025))),
            (Kind::Text, format!("№{}.{}", "1".repeat(1023), "22")),
        ] {
            let req = Request::new(input, l, kind);
            assert_eq!(
                convert(&req).unwrap_err().field.as_deref(),
                Some("digits"),
                "{kind} {l}"
            );
        }
    }
}

#[test]
fn ordinary_text_is_independent_of_model_rules() {
    for &l in Locale::ALL {
        let mut d = UserDictionary::new("Factory");
        d.entries.push(DictionaryEntry::new(
            "ВП",
            EntryKind::Marking,
            "путь",
            "path",
            "路",
        ));
        d.entries.push(DictionaryEntry::new(
            "РТ{1}",
            EntryKind::Pattern,
            "реле {1}",
            "relay {1}",
            "继电器{1}",
        ));
        let set = DictionarySet::compile(&[d]).unwrap();
        for word in [
            "ВП14-12М2",
            "ВП14–12М2",
            "РТ12",
            "X007β12",
            "R1C2",
            "М2",
            "Ω12",
            "ВП",
            "3М-42Б7",
            "3E12",
            "КТ.01",
            "Mk.14-007",
            "v.2",
        ] {
            let q = Request::new(word, l, Kind::Text);
            let Outcome::Complete(a) = set.convert(&q).unwrap() else {
                panic!()
            };
            assert_eq!(a.text, word, "{l} {word}");
            assert_eq!(a, run(&q));
            assert!(!a.rules.iter().any(|r| r.contains("marking")));
        }
        for kind in [Kind::Code, Kind::Identifier] {
            let q = Request::new("ВП14-12М2", l, kind);
            assert!(set.convert(&q).is_err());
        }
        assert!(forms(Kind::Marking, l, Direction::Parse).is_empty());
        assert_eq!(
            forms(Kind::Marking, l, Direction::Render),
            [Form::Words, Form::Digits]
        );
        assert_eq!(
            context_fields(Kind::Code, l, Form::Words)[0].allowed,
            ["code", "phone"]
        );
    }
    assert_eq!(
        read("Двигатель ВП14-12М2, 220 В, α=30°.", Locale::Ru),
        "Двигатель ВП14-12М2, двести двадцать вольт, альфа равна тридцати градусам."
    );
    assert_eq!(
        read("КМ-14β3, μ=0,5 и 20 мкм.", Locale::Ru),
        "КМ-14β3, мю равно нулю целым пяти десятым и двадцать микрометров."
    );
    assert_eq!(
        read("X007β12, 12 Ω и β-излучение.", Locale::Ru),
        "X007β12, двенадцать ом и бета-излучение."
    );
}

#[test]
fn inline_indices_are_read_without_consuming_names_or_neighboring_punctuation() {
    for (s, expected) in [
        ("x_2", "Икс с индексом два"),
        ("x_{2}.", "Икс с индексом два."),
        ("x₂=4.", "Икс с индексом два равен четырём."),
        ("x_-2.", "Икс с индексом минус два."),
        (
            "x_2,50=8.",
            "Икс с индексом две целых пятьдесят сотых равен восьми.",
        ),
        ("x_2.50.", "Икс с индексом два точка пять ноль."),
        ("x_2=1 с.", "Икс с индексом два составляет одну секунду."),
        ("x₂=20°.", "Икс с индексом два равен двадцати градусам."),
        ("α_2=30°.", "Альфа с индексом два равна тридцати градусам."),
        (
            "Угол α_2 = 30° 15′.",
            "Угол альфа с индексом два равен тридцати градусам пятнадцати угловым минутам.",
        ),
        (
            "f_2(x,y).",
            "Эф с индексом два, открывается скобка, икс, далее игрек, закрывается скобка.",
        ),
        (
            "Вычтем x_2 из y_3.",
            "Вычтем икс с индексом два из игрек с индексом три.",
        ),
        (
            "x_{2}^{3} + y_3.",
            "Икс с индексом два в кубе плюс игрек с индексом три.",
        ),
        (
            "Здесь x₂, а там x_3.",
            "Здесь икс с индексом два, а там икс с индексом три.",
        ),
        ("Файл x_2.txt, код item_2.", "Файл x_2.txt, код item_2."),
        ("Файл x_2.50.txt.", "Файл x_2.50.txt."),
        ("x_2_tag и abc_2", "x_2_tag и abc_2"),
    ] {
        let a = run(&Request::new(s, Locale::Ru, Kind::Text));
        assert_eq!(a.text, expected, "{s}");
        assert_eq!(a.value, s);
    }
    assert_eq!(
        read("Use x_2 and x_1.", Locale::En),
        "Use ex subscript two and ex subscript one."
    );
    assert_eq!(read("第x_2项。", Locale::Zh), "第艾克斯下标二项。");
    assert_eq!(
        read("x_2.50.", Locale::En),
        "Ex subscript two point five zero."
    );
    assert_eq!(
        read("x_2=20°.", Locale::En),
        "Ex subscript two equals twenty degrees."
    );
    assert_eq!(
        read("f_2(x)。", Locale::Zh),
        "艾弗下标二左括号艾克斯右括号。"
    );
}

#[test]
fn equations_in_prose_share_the_sentence_punctuation() {
    for (s, w) in [
        ("x+2=5.", "Икс плюс два равно пять."),
        ("x+2, y+3.", "Икс плюс два, игрек плюс три."),
        ("2+2.", "Два плюс два."),
        ("x--1/2.", "Икс вычесть минус один разделить на два."),
        (
            "Формула x²+y².",
            "Формула икс в квадрате плюс игрек в квадрате.",
        ),
        ("2 кг. x+2=5.", "Два килограмма. Икс плюс два равно пять."),
        (
            "Масса 2 кг. $x=3$.",
            "Масса два килограмма. Икс равен трём.",
        ),
        ("3+4=7 кг.", "Три плюс четыре равно семь килограммов."),
        (
            "x + 2 = 5. x--y=1.",
            "Икс плюс два равно пять. Икс вычесть минус игрек равно один.",
        ),
        (
            "Дано x+2=5, тогда x=3.",
            "Дано икс плюс два равно пять, тогда икс равен трём.",
        ),
        (
            r"Запишем \(x^2+y^2\).",
            "Запишем икс в квадрате плюс игрек в квадрате.",
        ),
        (
            "$x--y$, затем $x++y$.",
            "Икс вычесть минус игрек, затем икс прибавить плюс игрек.",
        ),
        (r"\[\sqrt{16}\]!", "Квадратный корень из шестнадцати!"),
        (
            "$((x+y))$?",
            "Открываются две скобки, икс плюс игрек, закрываются две скобки?",
        ),
        ("Стоимость $5 и $10.", "Стоимость $пять и $десять."),
        ("ВП14-12М2, 220 В.", "ВП14-12М2, двести двадцать вольт."),
    ] {
        let out = run(&Request::new(s, Locale::Ru, Kind::Text));
        assert_eq!(out.text, w, "{s}");
        assert_eq!(out.value, s);
    }
    assert_eq!(
        read("Use $x+2$. $x^2$!", Locale::En),
        "Use ex plus two. Ex squared!"
    );
    assert_eq!(read("计算$x+2$。", Locale::Zh), "计算艾克斯加二。");
}

#[test]
fn sentence_boundaries_do_not_turn_the_next_number_into_a_unit_exponent() {
    for (input, expected) in [
        ("2 кг. 3 кг.", "Два килограмма. Три килограмма."),
        ("2 кг. 3 кг", "Два килограмма. Три килограмма"),
        ("2 кг.\n3 кг", "Два килограмма.\nТри килограмма"),
        (
            "2 кг! 3 кг? 4 кг… 5 кг.",
            "Два килограмма! Три килограмма? Четыре килограмма… Пять килограммов.",
        ),
        ("2 кг. −3 °C.", "Два килограмма. Минус три градуса Цельсия."),
        (
            "1 мм. рт. ст. 2 Па.",
            "Один миллиметр ртутного столба. Два паскаля.",
        ),
        ("α=30°. 3 В.", "Альфа равна тридцати градусам. Три вольта."),
        (
            "α=30°. β=45°, γ=90°!",
            "Альфа равна тридцати градусам. Бета равна сорока пяти градусам, гамма равна девяноста градусам!",
        ),
        (
            "Угол α=30°. x=20°.",
            "Угол альфа равен тридцати градусам. x равен двадцати градусам.",
        ),
        (
            "На рис. 2 показаны 3 точки.",
            "На рис. два показаны три точки.",
        ),
        ("2 кг и 3 г", "два килограмма и три грамма"),
    ] {
        assert_eq!(read(input, Locale::Ru), expected, "{input}");
    }
    assert_eq!(
        read("2 kg. 3 kg.", Locale::En),
        "Two kilograms. Three kilograms."
    );
}

#[test]
fn ordinary_measurements_work_in_both_readers() {
    for (s, w) in [
        (
            "50 Гц. α=30°.",
            "Пятьдесят герц. Альфа равна тридцати градусам.",
        ),
        (
            "50 Гц.\t\\alpha=30^\\circ.",
            "Пятьдесят герц.\tАльфа равна тридцати градусам.",
        ),
        (
            "В 2025 г.\nна складе 2 шт.",
            "В две тысячи двадцать пятом году.\nна складе две штуки.",
        ),
        ("5км-10км", "пять километров-десять километров"),
        ("ДЛИНА 10–12 мм", "ДЛИНА десять–двенадцать миллиметров"),
        (
            "Ток (мА), площадь (см²).",
            "Ток (миллиампер), площадь (квадратный сантиметр).",
        ),
        ("220В/50Гц", "двести двадцать вольт/пятьдесят герц"),
        (
            "ПИТАНИЕ 220В/50Гц",
            "ПИТАНИЕ двести двадцать вольт/пятьдесят герц",
        ),
        (
            "ПИТАНИЕ 220 В/50Гц",
            "ПИТАНИЕ двести двадцать вольт/пятьдесят герц",
        ),
        (
            "ПИТАНИЕ 380В 50Гц",
            "ПИТАНИЕ триста восемьдесят вольт пятьдесят герц",
        ),
        (
            "ПИТАНИЕ 380 В 50Гц",
            "ПИТАНИЕ триста восемьдесят вольт пятьдесят герц",
        ),
        (
            "4x5см, 20х30х40 мм.",
            "Четыре на пять сантиметров, двадцать на тридцать на сорок миллиметров.",
        ),
        (
            "Масса 500 г. Выпуск в 2025 г.",
            "Масса пятьсот граммов. Выпуск в две тысячи двадцать пятом году.",
        ),
        (
            "От 1 до 2 с, от 2 до 3 м.",
            "От одной до двух секунд, от двух до трёх метров.",
        ),
        (
            "Расход 5 л/100 км.",
            "Расход пять литров на сто километров.",
        ),
        ("Через 1 мин. за 1 с.", "Через одну минуту за одну секунду."),
    ] {
        assert_eq!(read(s, Locale::Ru), w, "{s}");
        assert_eq!(model(s, Locale::Ru), w, "{s}");
    }
}
