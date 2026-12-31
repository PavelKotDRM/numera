//! The reading is also input to the inverse parser. Check both the text a
//! person sees and what is recovered from it, including explicit groups.
use numera::*;

fn complete(q: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) else {
        panic!("Unexpected clarification for {q:?}");
    };
    a
}

fn round_trip(mut q: Request) -> String {
    let a = complete(&q);
    q.direction = Direction::Parse;
    q.syntax = None;
    q.input = a.text.clone().into();
    let b = complete(&q);
    assert_eq!(a.ast, b.ast, "{} via {}", a.source, a.text);
    a.text
}

fn reading(src: &str, l: Locale) -> String {
    round_trip(Request::new(src, l, Kind::Expression))
}

#[test]
fn one_pair_for_a_grouped_argument() {
    for (l, open, close) in [
        (Locale::Ru, "открывается скобка", "закрывается скобка"),
        (Locale::En, "open parenthesis", "close parenthesis"),
        (Locale::Zh, "左括号", "右括号"),
    ] {
        for src in [
            "∇{(x²+y²+z²)}",
            "∇(x+y)",
            "∇{x+y}",
            "x^(a+b)",
            "x^{a+b}",
            "x^(-2)",
            "sin((x+1))",
            "sqrt((x+1))",
            r"\sqrt[(a+b)]{(x+1)}",
            r"\vec{(x+y)}",
            "¬(x=y)",
            "f((x+1))",
            "f(g(x))",
            "((x+y))",
            "(((a+b)))",
            "sin(f(x))",
            "sin(sin(x))",
            "sqrt(sqrt(x))",
            "sin(sin(sin(1)))",
            "sin((sin(x)))",
            "√√16",
            "∛∛8",
            "∇∇f",
            "∇×{⟨-y;x;0⟩}",
            "∇·{⟨x;y⟩}",
            "⟨1;2⟩·⟨3;4⟩",
            "⟨1;2;3⟩×⟨4;5;6⟩",
            "¬¬x",
            "±±±x",
            "∓∓∓x",
            "x^(∇{(x+y)})",
            "sin((cos((x+y))))",
            "f(∜(-0.123))",
            "∜(∜(x²))",
            "x^{∜(2′)}",
            "√∜(∃y∈ℤ:{∜(∀x∈ℝ:x²≥0)})",
            r"∇×{\sqrt[01]{√16}}",
        ] {
            let s = reading(src, l).to_lowercase().replace([' ', ',', '，'], "");
            for label in [open, close] {
                assert!(!s.contains(&label.replace(' ', "").repeat(2)), "{src} {s}");
            }
        }
    }
}

#[test]
fn signs_differentiation_and_scopes_keep_their_meaning() {
    for &l in Locale::ALL {
        for src in [
            "x--y",
            "x++y",
            "x--1/2",
            "x++y*2",
            "x--y*2",
            "x±-y/2",
            "x+±y*3",
            "x∓+y/2",
            "--x",
            "+++x",
            "1---2",
            "x+-y",
            "±x",
            "x±±y",
            "x∓∓y",
            "x±-y",
            "x∓+y",
            "x±∓y",
            "+sin(x)",
            "x++sin(x)",
            "-+tan(x)",
            "y+-∓1",
            "5!!",
            "5!!!",
            "n!!!!",
            "n!!!!!",
            "x°°",
            "2°°",
            "f″(x)",
            "1′",
            "2′′",
            "3‴",
            "4⁗",
            "3‴‴",
            "4⁗⁗",
            "√2′′",
            "f⁗⁗(x)",
            "f⁗′(x)",
            "∂²/∂x²{x³}",
            "∂²/∂x∂y{x²*y³}",
            "∂³/∂x²∂y{x³*y}",
            "∂⁵/∂x²∂y²∂x{x}",
            "∬x dx dx",
            "{{1,2},{2,3}}",
            "{ℝ,2}",
            "{ℤ,ℕ,ℙ}",
            "binom(binom(3;2);2)",
            r"\frac{d^3 y}{dx^3}",
            r"\frac{\frac{a}{b}}{\frac{c}{d}}",
            r"\frac{\frac{x}{y}·z}{k}",
            r"\frac{k}{\frac{x}{y}·z}",
            r"\frac{k}{\frac{x}{y}²}",
            r"∇×{\sqrt[01]{√16}}",
            "a_{b_c}",
            "x+x+x",
            "x_{1}₂",
            "∅∖∅",
            r#"operator("operator")"#,
            r#"operator("diff")"#,
            "0≤x<3",
        ] {
            let s = reading(src, l);
            for duplicate in [
                "минус минус",
                "плюс плюс",
                "plus plus",
                "minus minus",
                "负负",
                "正正",
                "по икс по икс",
                "with respect to ex with respect to ex",
                "对艾克斯对艾克斯",
                "двойной факториал двойной факториал",
                "double factorial double factorial",
                "双阶乘双阶乘",
                "четыре штриха четыре штриха",
                "два два штриха",
                "три три штриха",
                "четыре четыре штриха",
                "三三撇",
                "四四撇",
                "плюс-минус плюс-минус",
                "минус-плюс минус-плюс",
                "множество множество",
                "конец скобок конец скобок",
                "конец выражения конец выражения",
                "end condition end condition",
                "end parentheses end parentheses",
                "括号结束括号结束",
                "математический оператор математический оператор",
                "mathematical operator mathematical operator",
                "数学算子数学算子",
                "set set",
                "集合集合",
                "дробь дробь",
                "конец дроби конец дроби",
                "fraction fraction",
                "end fraction end fraction",
                "分数分数",
                "分数结束分数结束",
                "конец индекса конец индекса",
                "end subscript end subscript",
                "下标结束下标结束",
            ] {
                assert!(
                    !s.to_lowercase()
                        .replace([',', '，'], "")
                        .contains(duplicate),
                    "{src} {s}"
                );
            }
        }
    }
    assert_eq!(reading("x--y", Locale::Ru), "Икс вычесть минус игрек.");
    assert_eq!(reading("x++y", Locale::En), "Ex plus positive why.");
    assert_eq!(reading("x--y", Locale::En), "Ex minus negative why.");
    assert_eq!(
        reading("x--1/2", Locale::Ru),
        "Икс вычесть минус один разделить на два."
    );
    assert_eq!(reading("x+x+x", Locale::Ru), "Икс плюс икс плюс икс.");
}

#[test]
fn domains_and_inflected_numbers() {
    for (src, expected) in [
        (
            "ℕ⊃ℙ",
            "Множество натуральных чисел включает множество простых чисел.",
        ),
        (
            "ℕ⊂ℝ",
            "Множество натуральных чисел содержится в множестве действительных чисел.",
        ),
        (
            "ℤ⊆ℚ",
            "Множество целых чисел является подмножеством множества рациональных чисел.",
        ),
        ("x∈ℝ", "Икс принадлежит множеству действительных чисел."),
        ("x∉∅", "Икс не принадлежит пустому множеству."),
        ("x→0⁺", "Икс стремится к нулю справа."),
        ("x→-∞", "Икс стремится к минус бесконечности."),
        ("x<3.5", "Икс меньше трёх целых пяти десятых."),
        ("x≥0", "Икс больше или равно нулю."),
        ("x=2", "Икс равен двум."),
        ("α=0", "Альфа равна нулю."),
        ("β≠+3", "Бета не равна плюс трём."),
        (
            "y≈1.5",
            "Игрек приблизительно равен одной целой пяти десятым.",
        ),
        ("√16", "Квадратный корень из шестнадцати."),
        ("root(3,27)", "Кубический корень из двадцати семи."),
        ("∜16", "Корень четвёртой степени из шестнадцати."),
        ("x^4", "Икс в четвёртой степени."),
        ("x^21", "Икс в двадцать первой степени."),
        ("sin(2)", "Синус двух."),
        ("sin(30°)", "Синус угла в тридцать градусов."),
        ("f′(2)", "Эф штрих от двух."),
        ("2″", "Два с двумя штрихами."),
        ("4⁗⁗", "Четыре с двумя группами по четыре штриха."),
        ("f(x)", "Эф от икс."),
        ("log₂(8)", "Логарифм по основанию два от восьми."),
        (
            "∇×{⟨-y;x;0⟩}",
            "Ротор вектора с координатами минус игрек, далее икс, далее ноль, конец вектора.",
        ),
        (
            "{x+y=3;x-y=1}",
            "Система уравнений, икс плюс игрек равно три, следующее уравнение икс минус игрек равно один, конец системы.",
        ),
        ("x^-3", "Икс в степени минус три."),
        ("√√16", "Дважды извлечь квадратный корень из шестнадцати."),
        ("x^2+y^3", "Икс в квадрате плюс игрек в кубе."),
        ("x+eulergamma", "Икс плюс постоянная Эйлера — Маскерони."),
    ] {
        assert_eq!(reading(src, Locale::Ru), expected, "{src}");
    }
    for &l in Locale::ALL {
        for src in [
            "x→0⁻",
            "x→+∞",
            "x≤-1.25",
            "x>2.7",
            "√1.5",
            "lim_{x→0⁺} x",
            "∀x∈ℝ:x²≥0",
            "∃!x∈ℕ:x²=4",
            "∀x∈{1,2}:x>0",
            "∄x∈∅:x<0",
            "x∈[1,2]",
            "ℕ⊃ℙ",
            "ℕ⊊ℝ",
            "ℝ⊇ℕ",
            "ℕ⊈ℙ",
            "{1,2}⊋{2}",
            "{1,2}∪{3}",
            "[1,4]∩[2,5]",
            "ℕ∖∅",
            "x+eulergamma",
        ] {
            let s = reading(src, l);
            for repeated in ["множество множество", "set set", "集合集合"] {
                assert!(!s.to_lowercase().contains(repeated), "{src} {s}");
            }
        }
    }
}

#[test]
fn postfix_and_collection_boundaries() {
    for &l in Locale::ALL {
        for src in [
            "x⁻²!",
            "x^{-3}!",
            "x^{+3}!",
            "x^{-y}!",
            "x^{-3!}",
            "x^{-y!}",
            "sin(30°)",
            "sin(30)°",
            "tan(-45°)",
            "cos(+2.5°)",
            "cos(2°)!",
        ] {
            reading(src, l);
        }
        for src in [
            "x²!",
            "x^{2!}",
            "x⁴!",
            "x^{4!}",
            "x²²!",
            "x²₂²",
            "x³′",
            "x²°",
            "x^03",
            "x^0.500",
            "x^2.0",
            "x^1000000",
            "x^999999",
            "α=30°+x",
            "α=30°!",
            "√([1,2])",
            "sin((1;2))",
            "x^(1;2)",
            "∇{(1;2)}",
            r"\sqrt[(1;2)]{2}",
            "A⊈{1,2}",
            "A⊋{1,2}",
            "A∋{1,2}",
            "x+((1;2))",
        ] {
            reading(src, l);
        }
        assert_ne!(reading("x²!", l), reading("x^{2!}", l));
        assert_ne!(reading("x⁴!", l), reading("x^{4!}", l));
    }
}

#[test]
fn sentences_and_data_are_distinct() {
    for (l, expected) in [
        (Locale::Ru, "Икс плюс два."),
        (Locale::En, "Ex plus two."),
        (Locale::Zh, "艾克斯加二。"),
    ] {
        assert_eq!(reading("x+2", l), expected);
        for src in [
            "x+2",
            "∫₀¹ x² dx",
            "∂²/∂x²{x³}",
            "{x+y=3;x-y=1}",
            "[1,2;3,4]",
            "∀x∈ℝ:x²≥0",
        ] {
            let s = reading(src, l);
            if l == Locale::Zh {
                assert!(s.ends_with('。'), "{s}");
                assert!(!s.contains(' '), "{s}");
            } else {
                assert!(s.starts_with(char::is_uppercase) && s.ends_with('.'), "{s}");
            }
            for bad in ["..", ",.", ",,", " ,", " .", "  ", "，，", "，。", "。。"] {
                assert!(!s.contains(bad), "{s}");
            }
        }
        let literal = r#""aBC,  x. \"Z\" !! + ..，。""#;
        assert_eq!(reading(literal, l), literal);
        let s = reading(&format!("x+{literal}"), l);
        assert!(s.contains(literal), "{s}");
        for src in ["aBc+X", "sin(aBc)+X", "x+Y", "α+Α", "(xY+z)"] {
            let mut q = Request::new(src, l, Kind::Expression);
            q.context.insert("pronunciation".into(), "literal".into());
            let s = round_trip(q);
            if src.starts_with("aBc") {
                assert!(s.starts_with("aBc"), "{s}");
            }
        }
    }
}

#[test]
fn counted_readings_keep_the_original_nesting_and_respect_limits() {
    for &l in Locale::ALL {
        for n in [2, 3, 5, 11, 21, 22, limits::DEPTH - 1] {
            for (open, close) in [("(", ")"), ("-", ""), ("x_{", "}"), ("sin(", ")")] {
                let src = format!("{}x{}", open.repeat(n), close.repeat(n));
                let s = reading(&src, l);
                if open != "x_{" {
                    assert!(s.chars().count() < 130, "{src} {s}");
                }
            }
        }
    }
    assert_eq!(
        reading("((x+y))", Locale::Ru),
        "Открываются две скобки, икс плюс игрек, закрываются две скобки."
    );
    for input in [
        "Открываются две скобки, икс, закрывается скобка.",
        "Частная производная второго порядка трижды по икс, конец производной.",
        "Дробь, числитель один, знаменатель два, конец двух дробей.",
    ] {
        let mut q = Request::new(input, Locale::Ru, Kind::Expression);
        q.direction = Direction::Parse;
        assert!(convert(&q).is_err(), "{input}");
    }
}

#[test]
fn unicode_collects_only_adjacent_differentiation_variables() {
    for (src, prefix) in [
        ("d²/dx²{x³}", "ⅆ²/ⅆx²"),
        ("∂³/∂x²∂y{x³*y}", "∂³/∂x²∂y"),
        ("∂⁵/∂x²∂y²∂x{x}", "∂⁵/∂x²∂y²∂x"),
    ] {
        for &l in Locale::ALL {
            let a = complete(&Request::new(src, l, Kind::Expression));
            let unicode = &a.notation.as_ref().unwrap().unicode;
            assert!(unicode.starts_with(prefix), "{src} {unicode}");
            let mut r = Request::new(unicode.as_str(), l, Kind::Expression);
            r.syntax = Some(Syntax::Unicode);
            assert_eq!(a.ast, complete(&r).ast, "{src} {unicode}");
        }
    }
}

#[test]
fn existing_readings_still_parse() {
    for (l, src, old) in [
        (Locale::Ru, "x--y", "икс минус минус игрек"),
        (Locale::Ru, "2″", "два два штриха"),
        (Locale::Ru, "x+2", "Икс,  плюс ,два. ."),
        (
            Locale::Ru,
            "{1;2}",
            "множество один далее два конец множества",
        ),
        (
            Locale::Ru,
            "{x+y=3;x-y=1}",
            "система уравнений уравнение икс плюс игрек равно три уравнение икс минус игрек равно один конец системы",
        ),
        (
            Locale::Ru,
            "x^(-2)",
            "икс в степени открывается скобка открывается скобка минус два закрывается скобка закрывается скобка",
        ),
        (
            Locale::Ru,
            "∂²/∂x²{x³}",
            "частная производная порядка два от функции икс в степени три по икс по икс конец производной",
        ),
        (
            Locale::Ru,
            r"\frac{x}{y}",
            "дробь икс делённое на игрек конец дроби",
        ),
        (Locale::Ru, "eulergamma", "постоянная эйлера маскерони"),
        (Locale::En, "eulergamma", "euler mascheroni constant"),
        (Locale::En, "x+2", "ex plus two"),
        (Locale::Zh, "x+2", "艾克斯加二"),
    ] {
        let mut q = Request::new(old, l, Kind::Expression);
        q.direction = Direction::Parse;
        assert_eq!(
            complete(&q).ast,
            complete(&Request::new(src, l, Kind::Expression)).ast
        );
    }
}
