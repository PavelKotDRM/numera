use numera::*;

fn run(q: &Request) -> Box<Output> {
    let Outcome::Complete(a) = convert(q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) else {
        panic!("Unexpected clarification for {q:?}")
    };
    a
}

fn formula(input: &str, locale: Locale) -> Request {
    Request::new(input, locale, Kind::Expression)
}

#[test]
fn same_tree_speech_and_serialization() {
    for s in [
        r"\frac{1}{\sqrt{x^{2}+1}}",
        r"\sqrt[3+1]{x^{2}}",
        r"\(\sin\left(\pi\right) \cdot 2\)",
        r"\[x \leq \sqrt[3]{8}\]",
        r"$$\dfrac{-(x+y)}{3^{2}+1}$$",
        r"$\tfrac{3}{2}\approx 1.5$",
        r"\abs{-2}",
        r"\operatorname{abs}(x_2)-\alpha",
        r"\mathrm{ABC\_01}\ne 02.30",
        r"\mathrm{sin}(x)+\mathit{cos}(y)",
        r"\cos(x)^{2}+\sin(x)^{2}=1",
        r"\log{\sqrt{x}}>\ln{y}",
        r"1\;+\quad 2\!\times\ 3\qquad \ge -4",
        r"\sqrt[2^{3}]{\frac{x}{y}}",
        "x<y",
        "x>=y",
        "A!=B",
        "x<=2",
        "-2^2",
        "2^3^2",
        "(2^3)^2",
        "2^-3",
        "x^-2^3",
        "(-a)^(-x+y)",
        "x²+10⁻³",
        "2/(1/3)",
        "sin((π))",
        "x_2",
        "root(3,27)",
        "foo_bar_2/α",
        "sqrt(x^2+2*x+1)",
        "a+(b+c)",
        "x=(y<z)",
    ] {
        for &l in Locale::ALL {
            if !forms(Kind::Expression, l, Direction::Render).contains(&Form::Words)
                || limits::word_digits(l) < 2
            {
                continue;
            }
            let a = run(&formula(s, l));
            let n = a.notation.as_ref().unwrap();
            assert!(
                n.mathml
                    .starts_with(r#"<math xmlns="http://www.w3.org/1998/Math/MathML">"#)
            );
            for (syntax, text) in [(Syntax::Latex, &n.latex), (Syntax::Mathml, &n.mathml)] {
                let mut q = formula(text, l);
                q.syntax = Some(syntax);
                let b = run(&q);
                assert_eq!(a.ast, b.ast, "{s} → {text}");
                assert_eq!(a.value, b.value, "{s} → {text}");
                assert_eq!(a.text, b.text, "{s} → {text}");
                assert_eq!(a.notation, b.notation, "{s} → {text}");
                assert_eq!(b.source, *text);
            }
        }
    }
}

#[test]
fn latex_subscripts_are_lowered_in_text_and_recovered_from_words() {
    for (locale, words, legacy) in [
        (
            Locale::Ru,
            "Икс с индексом два.",
            "Икс с индексом два, конец индекса.",
        ),
        (
            Locale::En,
            "Ex subscript two.",
            "Ex subscript two, end subscript.",
        ),
        (Locale::Zh, "艾克斯下标二。", "艾克斯下标二，下标结束。"),
    ] {
        let expected = run(&formula("x₂", locale));
        for input in [
            "x_2",
            "x_{2}",
            "x _ 2",
            "$x_2$",
            r"\(x_2\)",
            r"\mathrm{x}_2",
            r"\mathrm{x_2}",
            r"\mathit{x_{2}}",
        ] {
            let mut q = formula(input, locale);
            q.syntax = Some(Syntax::Latex);
            let a = run(&q);
            assert_eq!(a.source, input);
            assert_eq!(a.value, "x₂");
            assert_eq!(a.text, words);
            assert_eq!(a.ast, expected.ast);
            let n = a.notation.unwrap();
            assert_eq!(n.latex, "x_{2}");
            assert_eq!(n.unicode, "x₂");
            assert!(n.mathml.contains("<msub><mi>x</mi><mn>2</mn></msub>"));
            assert!(n.content_mathml.contains("<selector/>"));
            for (syntax, value) in [
                (Some(Syntax::Latex), n.latex),
                (Some(Syntax::ContentMathml), n.content_mathml),
                (Some(Syntax::Mathml), n.mathml),
                (Some(Syntax::Unicode), n.unicode),
                (Some(Syntax::Text), a.value.clone()),
                (None, a.value),
            ] {
                for phrase in [words, legacy] {
                    let mut read = formula(phrase, locale);
                    read.syntax = syntax;
                    read.direction = Direction::Parse;
                    let b = run(&read);
                    assert_eq!(b.text, value, "{phrase} → {syntax:?}");
                    assert_eq!(b.ast, expected.ast);
                }
            }
        }
    }
}

#[test]
fn lower_indices_keep_scope_and_distinguish_escaped_names() {
    for (input, plain) in [
        ("x_02", "x₀₂"),
        ("x_{-2}", "x₋₂"),
        ("a_{ij}", "aᵢⱼ"),
        ("x_{i+1}", "xᵢ₊₁"),
        (r"\mathsf{x_{i+1}}", "xᵢ₊₁"),
        ("x_{1}₂", "x₁_{2}"),
        ("CO_2", "CO₂"),
        ("CO_{2}", "CO₂"),
        (r"\alpha_2", "α₂"),
        ("x_2^2", "x₂^2"),
        ("x^{2}_2", "x₂^2"),
        ("x_2+3", "x₂+3"),
        ("x_2=4", "x₂=4"),
    ] {
        for &l in Locale::ALL {
            let a = run(&formula(input, l));
            assert_eq!(a.value, plain, "{input}");
            let mut read = formula(&a.text, l);
            read.direction = Direction::Parse;
            assert_eq!(run(&read).ast, a.ast, "{input} → {}", a.text);
            assert_eq!(run(&formula(plain, l)).ast, a.ast);
        }
    }
    let variable = run(&formula("x_2", Locale::Ru));
    let literal = run(&formula(r"\mathrm{x\_2}", Locale::Ru));
    assert_ne!(variable.ast, literal.ast);
    assert_eq!(literal.value, "`x_2`");
    assert_eq!(run(&formula(&literal.value, Locale::Ru)).ast, literal.ast);
    for input in ["AA_{1{,}20}", "CO_{1{,}20}^3", "x_1,20"] {
        let a = run(&formula(input, Locale::Ru));
        assert!(a.value.contains("1{,}20"), "{input} → {}", a.value);
        assert_eq!(run(&formula(&a.value, Locale::Ru)).ast, a.ast);
    }
    assert_eq!(
        run(&formula("x_2=4", Locale::Ru)).text,
        "Икс с индексом два равен четырём."
    );
    assert_eq!(
        run(&formula("α_2=1", Locale::Ru)).text,
        "Альфа с индексом два равна одному."
    );
}

#[test]
fn postfix_chains_and_superscripts_preserve_distinct_operators() {
    for &locale in Locale::ALL {
        for source in [
            "3!‼",
            "3‼!",
            "x‼‼",
            "x!!!",
            "x!‼!",
            "x!‼=6",
            "(3!)!",
            "x′⁗",
            "x‴⁗",
            "x⁗′",
            "x″‴",
            "x!′⁗",
            "x′°",
            "x°′",
            "x°°",
            "x²!",
            "x²°",
            "x²′",
            "x→∞⁺",
            "x→-∞⁺",
            "x→+∞⁻",
            "x→y²⁺",
            "∅₂",
            "∞³",
            "x²₂²",
            "x₂²₂",
            "x_{1}₂₂",
            "x_{1}₂²",
            "x^x^2",
            "x^{x_1}",
            "x^{x_1!}",
            "x^{x_{i+1}}",
            "x^{x₂′(a)}",
            "x^{x^{x_1}}",
            "aBc_{x}",
            "aBc_{1.20}",
            "foo_bar_{n+1}",
            "foo_bar₂",
            "`x_1`",
            "`x_1`_{2}",
            "x_{`x_1`}",
            "x^{x^2}",
            "lim_{x→0}{x}²",
            "lim_{x→0}{x}₂",
            "lim_{x→0}{x}′",
            "lim_{x→0}{x}!",
            "∀x∈ℝ:{x}²",
            "x+∀x∈ℝ:x²≥0",
            "f′(x)",
            "x₂!",
        ] {
            let a = run(&formula(source, locale));
            let mut spoken = formula(&a.text, locale);
            spoken.direction = Direction::Parse;
            assert_eq!(a.ast, run(&spoken).ast, "{source} → {}", a.text);
            let n = a.notation.unwrap();
            for (syntax, text) in [
                (Syntax::Text, a.value),
                (Syntax::Latex, n.latex),
                (Syntax::Unicode, n.unicode),
                (Syntax::Mathml, n.mathml),
                (Syntax::ContentMathml, n.content_mathml),
            ] {
                let mut q = formula(&text, locale);
                q.syntax = Some(syntax);
                let b = run(&q);
                assert_eq!(a.ast, b.ast, "{locale:?} {syntax:?} {source} → {text}");
                assert_eq!(a.text, b.text, "{locale:?} {syntax:?} {source} → {text}");
            }
        }
    }
}

#[test]
fn xml_namespaces_layout_and_entities() {
    let cases = [
        (
            r#"<?xml version="1.0"?><m:math xmlns:m="http://www.w3.org/1998/Math/MathML" display="block">
        <m:mroot><m:mn>２７</m:mn><m:mn>3</m:mn></m:mroot></m:math>"#,
            r"\sqrt[3]{27}",
        ),
        (
            "<math><msqrt><mi>x</mi><mo>+</mo><mn>2</mn></msqrt></math>",
            r"\sqrt{x+2}",
        ),
        (
            "<math><mi>α</mi><mo>&lt;</mo><mn>1</mn></math>",
            r"\alpha<1",
        ),
        ("<math><mi>x</mi><mo>&gt;=</mo><mn>−1</mn></math>", "x>=-1"),
        ("<math><mi>&alpha;</mi></math>", r"\alpha"),
        (
            "<math><mi>sin</mi><mo>&ApplyFunction;</mo><mi>&pi;</mi></math>",
            r"\sin(\pi)",
        ),
        (
            "<math><mn>2</mn><mo>&InvisibleTimes;</mo><mi>x</mi></math>",
            "2*x",
        ),
        (
            "<math><mi>sin</mi><mo>&#x2061;</mo><mi>π</mi></math>",
            r"\sin(\pi)",
        ),
        (
            "<math><mi>sin</mi><mo>&#x2061;</mo><mrow><mo>(</mo><mi>x</mi><mo>)</mo></mrow></math>",
            r"\sin(x)",
        ),
        ("<math><mn>2</mn><mo>&#8290;</mo><mi>x</mi></math>", "2*x"),
        (
            "<math><mi>x</mi><mo>⋅</mo><mn>0<!--inert-->1,20</mn></math>",
            "x*01,20",
        ),
        (
            r#"<math><semantics><mn>7</mn><annotation encoding="application/x-tex">\input{whatever}</annotation></semantics></math>"#,
            "7",
        ),
        (
            "<math><msup><mrow><mi>x</mi><mo>+</mo><mn>1</mn></mrow><mn>2</mn></msup></math>",
            "(x+1)^2",
        ),
        ("<math><msup><mn>-2</mn><mn>2</mn></msup></math>", "(-2)^2"),
    ];
    for (xml, tex) in cases {
        let a = run(&formula(xml, Locale::Ru));
        let b = run(&formula(tex, Locale::Ru));
        assert_eq!(a.ast, b.ast, "{xml}");
        assert_eq!(a.text, b.text);
        assert!(a.rules.iter().any(|r| r == "math.mathml"));
    }
}

#[test]
fn evaluate_xml_preserves_precedence_and_exactness() {
    for (doc, expected) in [
        (
            "<mfrac><mn>1</mn><mn>2</mn></mfrac><mo>+</mo><mfrac><mn>1</mn><mn>3</mn></mfrac>",
            "5/6",
        ),
        (
            "<msup><msup><mn>2</mn><mn>3</mn></msup><mn>2</mn></msup>",
            "64",
        ),
        (
            "<msup><mn>2</mn><msup><mn>3</mn><mn>2</mn></msup></msup>",
            "512",
        ),
        (
            "<mn>4</mn><mo>×</mo><mrow><mn>1</mn><mo>+</mo><mn>2</mn></mrow>",
            "12",
        ),
        ("<mn>0.1</mn><mo>+</mo><mn>0.2</mn>", "3/10"),
        ("<mo>−</mo><msup><mn>2</mn><mn>2</mn></msup>", "-4"),
        (
            "<msup><mrow><mrow><mn>1</mn><mo>+</mo><mn>2</mn></mrow></mrow><mn>2</mn></msup>",
            "9",
        ),
        (
            "<msup><mrow><semantics><mn>−2</mn></semantics></mrow><mn>2</mn></msup>",
            "4",
        ),
        (
            "<msup><mrow><msup><mn>2</mn><mn>3</mn></msup></mrow><mn>2</mn></msup>",
            "64",
        ),
        (
            "<mn>4</mn><mo>×</mo><mrow><mrow><mn>1</mn><mo>+</mo><mn>2</mn></mrow></mrow>",
            "12",
        ),
    ] {
        let mut q = formula(&format!("<math>{doc}</math>"), Locale::En);
        q.form = Form::Evaluate;
        let a = run(&q);
        assert_eq!(a.value, expected);
        let markup = a.notation.unwrap();
        for source in [markup.latex, markup.mathml] {
            q.input = source.into();
            let recovered = run(&q);
            assert_eq!(recovered.value, expected);
            assert_eq!(recovered.ast, a.ast);
        }
    }
}

#[test]
fn numeric_types_regain_their_own_grammar() {
    for &l in Locale::ALL {
        for (kind, input) in [
            (Kind::Integer, "+0004"),
            (Kind::Decimal, "-00.120"),
            (Kind::Percent, "+1.00%"),
            (Kind::Ratio, "-01:+3"),
            (Kind::Fraction, "+01/3"),
            (Kind::MixedFraction, "-02 1/3"),
            (Kind::Power, "10^-004"),
            (Kind::Scientific, "-01.20e+03"),
            (Kind::Identifier, "x_10"),
            (Kind::Identifier, "π"),
            (Kind::Identifier, "sin"),
        ] {
            if !forms(kind, l, Direction::Render).contains(&Form::Words) {
                continue;
            }
            for mode in [Mode::Source, Mode::Value] {
                let mut q = Request::new(input, l, kind);
                q.mode = mode;
                let original = run(&q);
                let n = original.notation.as_ref().unwrap();
                for (syntax, s) in [
                    (Syntax::Latex, &n.latex),
                    (Syntax::Mathml, &n.mathml),
                    (Syntax::Unicode, &n.unicode),
                ] {
                    q.syntax = Some(syntax);
                    q.input = Input::from(s.as_str());
                    let b = run(&q);
                    assert_eq!(b.text, original.text, "{q:?}");
                    assert_eq!(b.value, original.value, "{q:?}");
                    assert_eq!(b.notation, original.notation, "{q:?}");
                }
            }
        }
    }
    for (kind, source) in [
        (Kind::Integer, r"\frac{1}{2}"),
        (Kind::Integer, "<math><mn>1.0</mn></math>"),
        (Kind::Fraction, r"\frac{2+1}{4}"),
        (Kind::Fraction, r"\frac{2}{0}"),
        (Kind::MixedFraction, r"2\,\frac{3}{2}"),
        (Kind::Identifier, r"\input{file}"),
        (Kind::Percent, "<math><mn>50</mn></math>"),
        (Kind::Power, "2^{10}"),
        (Kind::Ratio, "<math><mn>1</mn><mo>:</mo><mn>0</mn></math>"),
    ] {
        let mut q = Request::new(source, Locale::Ru, kind);
        q.mode = Mode::Value;
        assert!(convert(&q).is_err(), "{q:?}");
    }
}

#[test]
fn choose_input_and_output_independently() {
    let mut q = formula(r"\frac{1}{2}", Locale::Ru);
    q.syntax = Some(Syntax::Text);
    assert!(convert(&q).is_err());
    q.syntax = Some(Syntax::Mathml);
    assert!(convert(&q).is_err());
    q.input = "<math><mn>42</mn></math>".into();
    q.syntax = Some(Syntax::Latex);
    assert!(convert(&q).is_err());
    q.syntax = None;
    q.form = Form::Latex;
    assert_eq!(run(&q).text, "42");
    q.form = Form::Words;
    q.direction = Direction::Parse;
    q.input = "икс умножить на два".into();
    assert_eq!(run(&q).text, "x*2");
    q.syntax = Some(Syntax::Latex);
    assert_eq!(run(&q).text, r"x\times 2");
    q.syntax = Some(Syntax::Mathml);
    let a = run(&q);
    assert_eq!(a.text, a.notation.unwrap().mathml);
    assert_eq!(
        run(&formula(&a.text, Locale::Ru)).text,
        "Икс умножить на два."
    );
    q.kind = Kind::Fraction;
    q.input = "три четвёртых".into();
    q.syntax = Some(Syntax::Latex);
    assert_eq!(run(&q).text, r"\frac{3}{4}");
    assert_eq!(run(&q).value, "3/4");
}

#[test]
fn reject_unsupported_or_malformed_markup() {
    for s in [
        "<math/>",
        "<math><mrow/></math>",
        "<math>12</math>",
        "<math><mn>1</math>",
        "<math><mn>1+2</mn></math>",
        "<math><mi>foo</mi><mi>bar</mi></math>",
        "<math><mo>+1</mo></math>",
        "<math><mo>&#x2061;</mo><mi>x</mi></math>",
        "<math><mn>1</mn><mrow><mo>+</mo><mn>4</mn></mrow><mn>2</mn></math>",
        "<math><mfrac><mn>1</mn></mfrac></math>",
        "<math><msqrt/></math>",
        "<math><msup><mn>1</mn><mn>2</mn><mn>3</mn></msup></math>",
        "<math><mroot><mn>1</mn></mroot></math>",
        "<math><mi><mn>2</mn></mi></math>",
        "<math><apply><divide/><cn>2</cn></apply></math>",
        "<math><script>1</script></math>",
        r#"<math onclick="alert(1)"><mn>1</mn></math>"#,
        r#"<math xmlns="urn:other"><mn>1</mn></math>"#,
        r#"<math><mn xmlns="urn:other">1</mn></math>"#,
        r#"<math><mi href="https://invalid.example">x</mi></math>"#,
        r#"<math><semantics><mn>1</mn><annotation encoding="application/x-tex"><mi>y</mi></annotation></semantics></math>"#,
        r#"<!DOCTYPE math [<!ENTITY x SYSTEM "file:///missing">]><math><mn>&x;</mn></math>"#,
        r#"<?style href="missing"?><math><mn>1</mn></math>"#,
        "<math><math><mn>1</mn></math></math>",
        "<math><mi>&unknownEntity;</mi></math>",
        r"$1+2",
        r"\[x\)",
        r"\operatorname{input}{x}",
        r"\mathrm{a<b}",
        r"\mathrm{sin}()",
        r"\mathit{sqrt}()",
        r"\frac12",
    ] {
        assert!(convert(&formula(s, Locale::En)).is_err(), "{s}");
    }
}

#[test]
fn serialization_does_not_double_count_nested_fractions_or_collections() {
    for (open, close) in [
        (r"\frac{1}{", "}"),
        ("{1,", "}"),
        ("⟨1;", "⟩"),
        ("[1;", "]"),
    ] {
        let nested = |n: usize| format!("{}x{}", open.repeat(n), close.repeat(n));
        let source = nested(limits::DEPTH - 1);
        let a = run(&formula(&source, Locale::En));
        let n = a.notation.unwrap();
        for (syntax, value) in [(Syntax::Unicode, n.unicode), (Syntax::Mathml, n.mathml)] {
            let mut req = formula(&value, Locale::En);
            req.syntax = Some(syntax);
            let b = run(&req);
            assert_eq!(a.ast, b.ast, "{syntax:?} {source}");
            assert_eq!(a.text, b.text, "{syntax:?} {source}");
        }
        let err = convert(&formula(&nested(limits::DEPTH), Locale::En)).unwrap_err();
        assert_eq!(err.code, ErrorCode::LimitExceeded);
        assert_eq!(err.field.as_deref(), Some("depth"));
    }
}

#[test]
fn xml_limits_and_long_markup() {
    let wrap = |n: usize| {
        format!(
            "<math>{}<mn>2</mn>{}</math>",
            "<mrow>".repeat(n),
            "</mrow>".repeat(n)
        )
    };
    assert_eq!(
        run(&formula(&wrap(limits::XML_DEPTH - 2), Locale::Ru)).value,
        "2"
    );
    for (doc, field) in [
        (wrap(limits::XML_DEPTH - 1), "xml_depth"),
        (
            format!(
                "<math>{}<mn>1</mn></math>",
                "<!--ok-->".repeat(limits::XML_NODES as usize)
            ),
            "xml_nodes",
        ),
        (
            format!("<math>{}<mn>1</mn></math>", " ".repeat(limits::INPUT_BYTES)),
            "input_bytes",
        ),
    ] {
        let err = convert(&formula(&doc, Locale::Zh)).unwrap_err();
        assert_eq!(err.code, ErrorCode::LimitExceeded);
        assert_eq!(err.field.as_deref(), Some(field));
    }
    let long = format!("<math>{}<mn>1</mn></math>", " ".repeat(11000));
    assert_eq!(run(&formula(&long, Locale::En)).text, "One.");
    let digits = "8".repeat(1000);
    let mut q = formula(&format!(r"\frac{{{digits}}}{{{digits}}}"), Locale::En);
    q.form = Form::Mathml;
    let xml = run(&q).text;
    assert!(xml.len() > limits::FORMULA_BYTES);
    q.input = xml.into();
    q.form = Form::Latex;
    assert_eq!(run(&q).text, format!(r"\frac{{{digits}}}{{{digits}}}"));
}
