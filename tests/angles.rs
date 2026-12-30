use numera::*;

fn run(q: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(q).unwrap_or_else(|e| panic!("{q:?}: {e}")) else {
        panic!("{q:?}")
    };
    a
}

fn read(s: &str, locale: Locale, kind: Kind) -> String {
    run(&Request::new(s, locale, kind)).text
}

#[test]
fn shared_angular_reading() {
    for (s, ru, en, zh) in [
        (
            "α=30°",
            "альфа равна тридцати градусам",
            "alpha equals thirty degrees",
            "阿尔法等于三十度",
        ),
        (
            "β = 1°",
            "бета равна одному градусу",
            "beta equals one degree",
            "贝塔等于一度",
        ),
        (
            "γ=2°",
            "гамма равна двум градусам",
            "gamma equals two degrees",
            "伽马等于两度",
        ),
        (
            "α=−21°",
            "альфа равна минус двадцати одному градусу",
            "alpha equals minus twenty-one degrees",
            "阿尔法等于负二十一度",
        ),
        (
            "α=30.5°",
            "альфа равна тридцати целым пяти десятым градуса",
            "alpha equals thirty point five degrees",
            "阿尔法等于三十点五度",
        ),
        (
            r"\alpha=30^{\circ}",
            "альфа равна тридцати градусам",
            "alpha equals thirty degrees",
            "阿尔法等于三十度",
        ),
    ] {
        for (l, expected) in [(Locale::Ru, ru), (Locale::En, en), (Locale::Zh, zh)] {
            assert_eq!(read(s, l, Kind::Text), expected, "{s} {l}");
            let q = Request::new(s, l, Kind::Expression);
            let a = run(&q);
            assert_eq!(a.text, expected, "{s} {l}");
            let mut inv = Request::new(expected, l, Kind::Expression);
            inv.direction = Direction::Parse;
            assert_eq!(a.ast, run(&inv).ast, "{s} {l}");
            let f = a.notation.unwrap();
            for (syntax, text) in [
                (Syntax::Latex, f.latex),
                (Syntax::Unicode, f.unicode),
                (Syntax::Mathml, f.mathml),
                (Syntax::ContentMathml, f.content_mathml),
            ] {
                let mut next = Request::new(text, l, Kind::Expression);
                next.syntax = Some(syntax);
                assert_eq!(run(&next).ast, a.ast, "{next:?}");
            }
        }
    }
}

#[test]
fn russian_agreement_and_layout() {
    for (s, w) in [
        ("α=1,1°", "альфа равна одной целой одной десятой градуса"),
        ("α=11°", "альфа равна одиннадцати градусам"),
        ("α≈30°", "альфа приблизительно равна тридцати градусам"),
        ("α≠30°", "альфа не равна тридцати градусам"),
        ("π=180°", "пи равно ста восьмидесяти градусам"),
        ("α=0°", "альфа равна нулю градусов"),
        ("α=32°", "альфа равна тридцати двум градусам"),
        ("α=101°", "альфа равна ста одному градусу"),
        ("α=30^\\circ", "альфа равна тридцати градусам"),
        ("α=30\\degree", "альфа равна тридцати градусам"),
        ("30°", "тридцать градусов"),
    ] {
        assert_eq!(read(s, Locale::Ru, Kind::Text), w, "{s}");
        let a = run(&Request::new(s, Locale::Ru, Kind::Expression));
        assert_eq!(a.text, w, "{s}");
        let mut inv = Request::new(w, Locale::Ru, Kind::Expression);
        inv.direction = Direction::Parse;
        assert_eq!(a.value.replace(',', "."), run(&inv).value, "{s}");
    }
    for (s, w) in [
        (
            "Здесь α = 30 °, β = 45°.\r\n",
            "Здесь альфа равна тридцати градусам, бета равна сорока пяти градусам.\r\n",
        ),
        (
            "Угол α=45°30′1″.",
            "Угол альфа равен сорока пяти градусам тридцати угловым минутам одной угловой секунде.",
        ),
        ("α=1 рад", "альфа равна одному радиану"),
        ("Альфа равна 30°.", "Альфа равна тридцати градусам."),
        ("𝛼＝３０°", "альфа равна тридцати градусам"),
        ("α=30°C", "альфа равна тридцати градусам Цельсия"),
        (
            "α=30° и 30°",
            "альфа равна тридцати градусам и тридцать градусов",
        ),
    ] {
        assert_eq!(read(s, Locale::Ru, Kind::Text), w, "{s}");
    }
}

#[test]
fn degree_mathml_and_evaluation() {
    for suffix in [
        "<mn>30</mn><mo>°</mo>",
        "<msup><mn>30</mn><mo>°</mo></msup>",
        "<mn>30°</mn>",
        "<msup><mn>30</mn><mo>∘</mo></msup>",
    ] {
        let s = format!("<math><mi>α</mi><mo>=</mo>{suffix}</math>");
        assert_eq!(
            read(&s, Locale::Ru, Kind::Expression),
            "альфа равна тридцати градусам"
        );
    }
    let mut q = Request::new("sin(30°)", Locale::En, Kind::Expression);
    q.form = Form::Evaluate;
    let a = run(&q);
    assert!((a.value.parse::<f64>().unwrap() - 0.5).abs() < 1e-10);
    assert!(a.evaluation.unwrap().approximate);
}
