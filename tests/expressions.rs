use numera::*;

fn run(q: &Request) -> Box<Output> {
    match convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        x => panic!("{q:?}: {x:?}"),
    }
}

fn formula(s: &str, l: Locale) -> Request {
    let mut q = Request::new(s, l, Kind::Expression);
    if s.contains('\\') {
        q.syntax = Some(Syntax::Latex);
    }
    q
}

#[test]
fn evaluation() {
    for &l in Locale::ALL {
        if !forms(Kind::Expression, l, Direction::Render).contains(&Form::Evaluate) {
            continue;
        }
        for (src, res) in [
            ("1+2*3", "7"),
            ("2^3^2", "512"),
            ("2¹⁰", "1024"),
            ("-2²", "-4"),
            ("(-3)⁺²", "9"),
            ("-2^2", "-4"),
            ("(-2)^2", "4"),
            ("1/2+1/3", "5/6"),
            ("2-3-4", "-5"),
            ("4/2/2", "1"),
            ("0.1+0.2", "3/10"),
            ("2^-2", "1/4"),
            ("sqrt(4)", "2"),
            ("1=1", "true"),
            ("-(-1.25)", "5/4"),
            (r"\frac{1+2}{3^2}", "1/3"),
            (r"\left(1+2\right)^{2}", "9"),
        ] {
            let mut q = formula(src, l);
            q.form = Form::Evaluate;
            let a = run(&q);
            assert!(a.ast.is_some());
            assert_eq!(a.value, res, "{src}");
        }
        for (s, code) in [
            ("1/(1-1)", ErrorCode::Undefined),
            ("0^0", ErrorCode::Undefined),
            ("2^33", ErrorCode::LimitExceeded),
            ("0^-2", ErrorCode::Undefined),
            ("sqrt(-4)", ErrorCode::Undefined),
            ("sin(x)", ErrorCode::Unsupported),
        ] {
            let mut q = formula(s, l);
            q.form = Form::Evaluate;
            assert_eq!(convert(&q).unwrap_err().code, code, "{s}");
        }
    }
}

#[test]
fn latex_and_unicode() {
    for &l in Locale::ALL {
        if !forms(Kind::Expression, l, Direction::Render).contains(&Form::Words)
            || limits::word_digits(l) < 2
        {
            continue;
        }
        for (a, b) in [
            (r"\sqrt{x^2+1}", "sqrt(x^2+1)"),
            (r"\sqrt{x^{2}+1}", "√(x² + 1)"),
            (r"10^{-3}", "10⁻³"),
            (r"\sin\left(\pi\right)", "sin(π)"),
            (r"\sqrt[3]{27}", "root(3,27)"),
            (r"\sin(\pi)\cdot 2", "sin(π)×2"),
            (r"\alpha \leq \beta", "α≤β"),
            (r"\log{x} \neq \ln{x}", "log(x)≠ln(x)"),
            (r"\cos(x)\div\tan(y)\ge 2", "cos(x)÷tan(y)≥2"),
            (r"\abs{-2}\approx 2", "abs(-2)≈2"),
        ] {
            let mut query = formula(a, l);
            query.syntax = Some(Syntax::Latex);
            let latex = run(&query);
            let text = run(&formula(b, l));
            assert_eq!(latex.ast, text.ast, "{a} {b}");
            assert_eq!(latex.text, text.text);
        }
    }
    let a = run(&formula(r"\frac{1}{\sqrt{x^{2}+1}}", Locale::En));
    assert_eq!(
        a.text,
        "fraction one over square root of open parenthesis ex to the power of two plus one close parenthesis end fraction"
    );
    let a = run(&formula("x+12,50", Locale::Ru));
    assert_eq!(a.text, "икс плюс двенадцать целых пятьдесят сотых");
}

#[test]
fn identifiers_and_bidirectional_math() {
    for &l in Locale::ALL {
        if !forms(Kind::Identifier, l, Direction::Parse).contains(&Form::Words)
            || !forms(Kind::Expression, l, Direction::Parse).contains(&Form::Words)
            || limits::word_digits(l) < 3
        {
            continue;
        }
        for name in [
            "x",
            "XYZ",
            "foo_2",
            "e",
            "α",
            "π",
            "ω",
            "t0",
            "W2w",
            "X_y0",
            "aBcDeFgHiJkLmNoPqRsTuVwXyZ",
        ] {
            let mut q = Request::new(name, l, Kind::Identifier);
            let a = run(&q);
            q.input = a.text.into();
            q.direction = Direction::Parse;
            assert_eq!(run(&q).value, name);
        }
        for s in [
            "x+2", "3-1", "12*4", "y/2", "α=π", "2<9", "Y2>17", "x", "314", "X_y2+42",
        ] {
            let mut q = formula(s, l);
            let a = run(&q);
            q.input = a.text.into();
            q.direction = Direction::Parse;
            assert_eq!(run(&q).value, s, "{q:?}");
        }
    }
}

#[test]
fn unknown_grammar() {
    for s in [
        r"\input{file}",
        r"\def\x{1}",
        r"\foo{2}",
        r"\frac{1}",
        r"\left(x)",
        r"(x\right)",
        "2⁺⁻³",
        "2²^3",
        "x⁻",
        "x²^y",
        r"\begin{proof}2\end{proof}",
        "2 3",
        "x()",
        "1+(2",
        "(1+2))",
        "1.2.3",
        "7<8<",
        "2..3",
        "2-",
        "sin()",
        "y ++",
        "sqrt()",
        "💥",
    ] {
        assert!(convert(&formula(s, Locale::En)).is_err(), "{s}");
    }
    let mut q = formula("one plus two plus three", Locale::En);
    q.direction = Direction::Parse;
    assert_eq!(run(&q).value, "1+2+3");
    q.input = "one plus two".into();
    q.context.insert("pronunciation".into(), "literal".into());
    let e = convert(&q).unwrap_err();
    assert_eq!(e.code, ErrorCode::Ambiguous);
    assert_eq!(e.candidates.len(), 4);
}

#[test]
fn bounded_depth() {
    for n in [31, 32, 256] {
        let q = formula(&format!("{}1{}", "(".repeat(n), ")".repeat(n)), Locale::Ru);
        if n < 32 {
            assert!(convert(&q).is_ok())
        } else {
            assert_eq!(convert(&q).unwrap_err().code, ErrorCode::LimitExceeded);
        }
    }
}

#[test]
fn reject_double_superscript_after_braces() {
    let mut req = Request::new("2^{3}^2", Locale::En, Kind::Expression);
    req.syntax = Some(Syntax::Latex);
    assert_eq!(convert(&req).unwrap_err().code, ErrorCode::InvalidFormat);
    req.form = Form::Evaluate;
    for (s, value) in [("(2^{3})^2", "64"), ("2^{3^2}", "512")] {
        req.input = s.into();
        let Outcome::Complete(a) = convert(&req).unwrap() else {
            panic!()
        };
        assert_eq!(a.value, value);
    }
}
