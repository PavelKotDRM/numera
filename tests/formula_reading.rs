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
fn all_reported_decimal_commas_survive_spoken_round_trip() {
    let rows = include_str!("fixtures/formula_decimal_commas.tsv")
        .lines()
        .skip(1);
    let mut count = 0;
    for row in rows {
        let (source, decimals) = row.split_once('\t').unwrap();
        let mut request = Request::new(source, Locale::Ru, Kind::Expression);
        let original = complete(&request);
        request.direction = Direction::Parse;
        request.input = original.text.clone().into();
        let parsed = complete(&request);
        assert_eq!(parsed.ast, original.ast, "{source} via {}", original.text);
        assert_eq!(parsed.value, original.value, "{source}");
        assert_eq!(parsed.text, original.value, "{source}");
        let notation = parsed.notation.unwrap();
        for decimal in decimals.split_whitespace() {
            assert!(parsed.text.contains(decimal), "{source}: {}", parsed.text);
            assert!(notation.latex.contains(decimal), "{source}");
            assert!(notation.unicode.contains(decimal), "{source}");
            assert_eq!(
                notation
                    .mathml
                    .matches(&format!("<mn>{decimal}</mn>"))
                    .count(),
                decimals
                    .split_whitespace()
                    .filter(|&n| n == decimal)
                    .count(),
                "changed number of decimal literals in {source}"
            );
        }
        for (syntax, text) in [
            (Syntax::Text, parsed.text),
            (Syntax::Latex, notation.latex),
            (Syntax::Mathml, notation.mathml),
            (Syntax::Unicode, notation.unicode),
            (Syntax::ContentMathml, notation.content_mathml),
        ] {
            let mut probe = Request::new(text, Locale::Ru, Kind::Expression);
            probe.syntax = Some(syntax);
            assert_eq!(complete(&probe).ast, original.ast, "{syntax}: {source}");
        }
        count += 1;
    }
    assert_eq!(count, 83);
}

#[test]
fn each_number_keeps_its_own_separator_and_precision() {
    let l = Locale::Ru;
    for (input, expected) in [
        ("1,20", "Одна целая двадцать сотых."),
        ("1.20", "Один точка два ноль."),
        (
            "1,20+1.20",
            "Одна целая двадцать сотых плюс один точка два ноль.",
        ),
        ("x=1.5", "Икс равен числу один точка пять."),
        ("x=1,5", "Икс равен одной целой пяти десятым."),
        ("√1,2", "Квадратный корень из одной целой двух десятых."),
        ("√1.2", "Квадратный корень из числа один точка два."),
    ] {
        assert_eq!(reading(input, l), expected);
    }
    for input in [
        "+01,20-01.20",
        "-0,00+0.0",
        "x≤-1,01",
        "x≈-0.500",
        "x→0,50⁺",
        "x→-0.50⁺",
        "α=1,20°",
        "α=1.20°",
        "sin(30,50°)",
        "cos(30.50°)",
        "x^{1,20}",
        "x^{1.20}",
        "√√1.2",
        "∛2,500",
        "0,1234567890",
        "0.1234567890",
        "f((1,20);2.3)",
        r"\frac{0,0010}{0.0010}",
        r"\sqrt[1.20]{2,30}",
        "∂²/∂x²{x+01,0}",
        "1,20+1.20+1,20",
        r#""строка 1,2 и 1.2" + 1,20"#,
    ] {
        reading(input, l);
    }
    for (words, value) in [
        ("Один запятая два ноль.", "1,20"),
        ("Один точка два ноль.", "1.20"),
        ("Одна целая двадцать сотых.", "1,20"),
        (
            "Икс плюс один запятая два минус один точка два.",
            "x+1,2-1.2",
        ),
    ] {
        let mut request = Request::new(words, l, Kind::Expression);
        request.direction = Direction::Parse;
        assert_eq!(complete(&request).text, value);
    }
    let mut q = Request::new("01,20+01.20", l, Kind::Expression);
    q.mode = Mode::Value;
    assert_eq!(complete(&q).value, "1.2+1.2");
    round_trip(q.clone());
    q.mode = Mode::Source;
    q.form = Form::Evaluate;
    assert_eq!(complete(&q).value, "12/5");
}

#[test]
fn content_mathml_keeps_the_number_portable_and_the_spelling_local() {
    let source = "01,20+01.20";
    for strict in [false, true] {
        let mut q = Request::new(source, Locale::Ru, Kind::Expression);
        if strict {
            q.context.insert("content_profile".into(), "strict".into());
        }
        let original = complete(&q);
        q.direction = Direction::Parse;
        q.input = original.text.into();
        q.syntax = Some(Syntax::ContentMathml);
        let xml = complete(&q).text;
        assert_eq!(xml.matches("numera-decimal-comma").count(), 1);
        assert_eq!(xml.matches(">01.20</cn>").count(), 2);
        q.direction = Direction::Render;
        q.input = xml.into();
        assert_eq!(complete(&q).ast, original.ast);
        for &l in &[Locale::En, Locale::Zh] {
            q.locale = l;
            assert_eq!(complete(&q).value, "01.20+01.20");
        }
        q.locale = Locale::Ru;
        q.mode = Mode::Value;
        assert_eq!(complete(&q).value, "1.2+1.2");
    }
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
fn decimal_commas_in_argument_lists_rows_and_intervals_are_unambiguous() {
    for (source, expected) in [
        ("f(1,20;2.30)", "1,20"),
        ("f(1{,}20)", "1,20"),
        ("x∈[1{,}20;2.30]", "1,20"),
        ("x∈[-0.50;∞]", "0.50"),
        ("x_{1{,}20}", "1,20"),
        ("⟨1,20;2,30⟩", "2,30"),
        ("{1,20;2,30}", "2,30"),
        (r"\sqrt[1,20]{x}", "1,20"),
        ("root(1,20;3,5)", "1,20"),
        ("root(3,1,20)", "1,20"),
        (r"\frac{-001,20}{+001.20}", "001,20"),
        ("frac(1,20;2,30)", "1,20"),
        (r"\begin{pmatrix}1,20&2.30\\3.4&5,6\end{pmatrix}", "5,6"),
        (r"\begin{matrix}\frac{1,20}{3.4}&0\end{matrix}", "1,20"),
        (
            "<math><mrow><mi>f</mi><mo>(</mo><mn>1,20</mn><mo>)</mo></mrow></math>",
            "1,20",
        ),
    ] {
        let mut req = Request::new(source, Locale::Ru, Kind::Expression);
        let a = complete(&req);
        assert!(
            serde_json::to_string(&a.ast).unwrap().contains(expected),
            "{source}: {:?}",
            a.ast
        );
        round_trip(req.clone());
        let n = a.notation.unwrap();
        for (syntax, value) in [
            (Syntax::Text, a.value),
            (Syntax::Latex, n.latex),
            (Syntax::Unicode, n.unicode),
            (Syntax::Mathml, n.mathml),
            (Syntax::ContentMathml, n.content_mathml),
        ] {
            req.syntax = Some(syntax);
            req.input = value.into();
            assert_eq!(complete(&req).ast, a.ast, "{source} via {req:?}");
        }
    }
    let response = |source| {
        complete(&Request::new(source, Locale::Ru, Kind::Expression))
            .ast
            .unwrap()
    };
    assert!(matches!(response("f(1,2)"), Expr::Apply { args, .. } if args.len() == 2));
    assert!(matches!(response("[1,2;3,4]"), Expr::Matrix { rows, .. }
        if rows.len()==2 && rows.iter().all(|r| r.len()==2)));
}

#[test]
fn nested_structures_have_distinct_cues_even_where_the_names_coincide() {
    for (locale, vector, interval, then) in [
        (
            Locale::Ru,
            "Стрелка над вектором с координатами",
            "Отрезок с границами",
            "затем",
        ),
        (
            Locale::En,
            "Arrow over the vector with components",
            "Closed interval with endpoints",
            "then",
        ),
        (Locale::Zh, "上方带箭头的向量坐标", "闭区间的端点为", "然后"),
    ] {
        assert!(reading("vec(⟨1,2⟩)", locale).starts_with(vector));
        assert!(reading("[[1,2],2]", locale).starts_with(interval));
        for src in ["x∈[[1,2],2]", "[x+1,2]", "∀x∈[x+1,2]:x>0", "[[x+1,2],3]"] {
            reading(src, locale);
        }
        for src in ["+-±1", "-+∓1"] {
            let words = reading(src, locale);
            assert!(words.contains(then), "{src}: {words}");
        }
    }
}

#[test]
fn spoken_functions_intervals_derivatives_and_matrix_rows_use_local_word_order() {
    let matrix = r"\begin{pmatrix}1&2\\3&4\end{pmatrix}";
    for (locale, source, expected) in [
        (
            Locale::Ru,
            "x∈[1,2]",
            "Икс принадлежит отрезку от одного до двух.",
        ),
        (
            Locale::Ru,
            "x=1,20+2.30",
            "Икс равен выражению одна целая двадцать сотых плюс два точка три ноль.",
        ),
        (
            Locale::Ru,
            "x→-0.50⁺",
            "Икс стремится к числу минус ноль точка пять ноль справа.",
        ),
        (
            Locale::Ru,
            "∫₀¹ x² dx",
            "Интеграл от нуля до единицы, подынтегральная функция икс в квадрате по икс, конец интеграла.",
        ),
        (Locale::En, "log₂(8)", "Log base two of eight."),
        (Locale::En, "f′(2)", "Ef prime at two."),
        (Locale::En, "sin(x)", "Sine of ex."),
        (
            Locale::En,
            "sin(30°)",
            "Sine of an angle of thirty degrees.",
        ),
        (
            Locale::En,
            "x∈[1,2]",
            "Ex belongs to the closed interval from one to two.",
        ),
        (
            Locale::En,
            "∂²/∂x²{x³}",
            "Second partial derivative of ex cubed with respect to ex, end derivative.",
        ),
        (
            Locale::En,
            "∑_{i=1}^{3} i²",
            "Sum from eye equals one to three of eye squared, end sum.",
        ),
        (Locale::Zh, "f′(2)", "艾弗一撇在二处的值。"),
        (Locale::Zh, "log₂(8)", "以二为底，八的对数。"),
        (Locale::Zh, "x∈[1,2]", "艾克斯属于从一到二的闭区间。"),
        (
            Locale::Zh,
            "∂²/∂x²{x³}",
            "二阶偏导数，函数为艾克斯的立方，对艾克斯，求导结束。",
        ),
        (
            Locale::Zh,
            "∫₀¹ x² dx",
            "积分，下限为零，上限为一，被积函数为艾克斯的平方，积分变量为艾克斯，积分结束。",
        ),
    ] {
        assert_eq!(reading(source, locale), expected, "{locale} {source}");
    }
    for (locale, first, second, old_heading) in [
        (Locale::Ru, "первая строка", "вторая строка", "строка"),
        (Locale::En, "first row", "second row", "row"),
        (Locale::Zh, "第一行", "第二行", "行"),
    ] {
        let current = reading(matrix, locale);
        assert!(
            current.contains(first) && current.contains(second),
            "{current}"
        );
        let mut retry = Request::new(current.replace(second, first), locale, Kind::Expression);
        retry.direction = Direction::Parse;
        assert!(convert(&retry).is_err());
        retry.input = current
            .replace(first, old_heading)
            .replace(second, old_heading)
            .into();
        assert_eq!(
            complete(&retry).ast,
            complete(&Request::new(matrix, locale, Kind::Expression)).ast
        );
        for source in [
            "f(-2)",
            "g(+x)",
            "log₂(-8)",
            "log_{-2}(3)",
            "f(∞)",
            "x∈[-1,2]",
            "∀x∈[1,2]:x>0",
            "[1,2]∩[2,3]",
            "∫_{-∞}^{∞}1/(1+x²) dx",
            "∂²/∂x∂y{x*y}",
        ] {
            reading(source, locale);
        }
    }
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
        ("x<3,5", "Икс меньше трёх целых пяти десятых."),
        ("x<3.5", "Икс меньше числа три точка пять."),
        ("x≥0", "Икс больше или равно нулю."),
        ("x=2", "Икс равен двум."),
        ("α=0", "Альфа равна нулю."),
        ("β≠+3", "Бета не равна плюс трём."),
        (
            "y≈1,5",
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
