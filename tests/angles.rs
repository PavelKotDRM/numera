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
            "Альфа равна тридцати градусам",
            "Alpha equals thirty degrees",
            "阿尔法等于三十度",
        ),
        (
            "β = 1°",
            "Бета равна одному градусу",
            "Beta equals one degree",
            "贝塔等于一度",
        ),
        (
            "γ=2°",
            "Гамма равна двум градусам",
            "Gamma equals two degrees",
            "伽马等于两度",
        ),
        (
            "α=−21°",
            "Альфа равна минус двадцати одному градусу",
            "Alpha equals minus twenty-one degrees",
            "阿尔法等于负二十一度",
        ),
        (
            "α=30.5°",
            "Альфа равна тридцати целым пяти десятым градуса",
            "Alpha equals thirty point five degrees",
            "阿尔法等于三十点五度",
        ),
        (
            r"\alpha=30^{\circ}",
            "Альфа равна тридцати градусам",
            "Alpha equals thirty degrees",
            "阿尔法等于三十度",
        ),
    ] {
        for (l, expected) in [(Locale::Ru, ru), (Locale::En, en), (Locale::Zh, zh)] {
            assert_eq!(read(s, l, Kind::Text), expected, "{s} {l}");
            let q = Request::new(s, l, Kind::Expression);
            let a = run(&q);
            let stop = if l == Locale::Zh { '。' } else { '.' };
            let formula = if l == Locale::Ru && s == "α=30.5°" {
                "Альфа равна углу в тридцать точка пять градуса"
            } else {
                expected
            };
            assert_eq!(a.text, format!("{formula}{stop}"), "{s} {l}");
            let mut inv = Request::new(formula, l, Kind::Expression);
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
        ("α=1,1°", "Альфа равна одной целой одной десятой градуса"),
        ("α=11°", "Альфа равна одиннадцати градусам"),
        ("α≈30°", "Альфа приблизительно равна тридцати градусам"),
        ("α≠30°", "Альфа не равна тридцати градусам"),
        ("π=180°", "Пи равно ста восьмидесяти градусам"),
        ("α=0°", "Альфа равна нулю градусов"),
        ("α=32°", "Альфа равна тридцати двум градусам"),
        ("α=101°", "Альфа равна ста одному градусу"),
        ("α=30^\\circ", "Альфа равна тридцати градусам"),
        ("α=30\\degree", "Альфа равна тридцати градусам"),
    ] {
        assert_eq!(read(s, Locale::Ru, Kind::Text), w, "{s}");
        let a = run(&Request::new(s, Locale::Ru, Kind::Expression));
        assert_eq!(a.text, format!("{w}."), "{s}");
        let mut inv = Request::new(w, Locale::Ru, Kind::Expression);
        inv.direction = Direction::Parse;
        let parsed = run(&inv);
        assert_eq!(a.value, parsed.value, "{s}");
        assert_eq!(a.ast, parsed.ast, "{s}");
    }
    assert_eq!(
        read("30°", Locale::Ru, Kind::Expression),
        "Тридцать градусов."
    );
    for (s, w) in [
        ("30°", "тридцать градусов"),
        (
            "Здесь α = 30 °, β = 45°.\r\n",
            "Здесь альфа равна тридцати градусам, бета равна сорока пяти градусам.\r\n",
        ),
        (
            "Угол α=45°30′1″.",
            "Угол альфа равен сорока пяти градусам тридцати угловым минутам одной угловой секунде.",
        ),
        ("α=1 рад", "Альфа равна одному радиану"),
        ("β=2″.", "Бета равна двум угловым секундам."),
        ("Длина 2″.", "Длина два дюйма."),
        ("Альфа равна 30°.", "Альфа равна тридцати градусам."),
        ("𝛼＝３０°", "Альфа равна тридцати градусам"),
        ("α=30°C", "Альфа равна тридцати градусам Цельсия"),
        (
            "α=30° и 30°",
            "Альфа равна тридцати градусам и тридцать градусов",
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
            "Альфа равна тридцати градусам."
        );
    }
    let mut q = Request::new("sin(30°)", Locale::En, Kind::Expression);
    q.form = Form::Evaluate;
    let a = run(&q);
    assert!((a.value.parse::<f64>().unwrap() - 0.5).abs() < 1e-10);
    assert!(a.evaluation.unwrap().approximate);
}
