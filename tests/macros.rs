use numera::*;

fn run(s: &str, defs: &str, bindings: &str, form: Form) -> Result<Box<Output>, Error> {
    let mut q = Request::new(s, Locale::En, Kind::Expression);
    q.form = form;
    for (key, value) in [("bindings", bindings), ("macros", defs)] {
        if !value.is_empty() {
            q.context.insert(key.to_string(), value.to_string());
        }
    }
    let Outcome::Complete(a) = convert(&q)? else {
        unreachable!()
    };
    Ok(a)
}

#[test]
fn expands_local_macros_before_parsing() {
    for (src, want) in [
        (r"\newcommand{\sq}[1]{{#1}^2}\sq{2+1}", "9"),
        (r"\newcommand{\sq}[1]{#1^2}\sq4", "16"),
        (r"\newcommand{\sq}[1]{#1^2}\sq{2}\sq{3}", "36"),
        (r"\newcommand{\sq}[1]{{#1}^2}\sq{2}\sq{3}", "36"),
        (r"\newcommand{\sq}[1]{{#1}^{2}}\sq{2}\sq{3}", "36"),
        (r"\newcommand{\sq}[1]{#1^2}\sq2 \sq3", "36"),
        (r"\def\ten{10}2^\ten", "1024"),
        (r"\newcommand{\sq}[1]{{#1}^2}\sq{\alpha}\sq{\alpha}", "2401"),
        (r"\DeclareMathOperator*{\amax}{m\,ax}\amax(2,7)", "7"),
        (r"\newcommand*{\pow}[2][3]{#2^{#1}}\pow{2}+\pow[4]2", "24"),
        (r"\newcommand{\f}[2]{\frac{#1}{#2}}\f{\f{2}{3}}{4}", "1/6"),
        (r"\def\pair#1,#2;{#1+#2}\pair 3,4;", "7"),
        (r"\def\a{2}\let\prev=\a\renewcommand\a{5}\prev+\a", "7"),
        (r"\def\a{3}\edef\b{\a+1}\def\a{5}\b+\a", "9"),
        (r"\def\a{3}\begingroup\def\a{9}\a\endgroup +\a", "12"),
        (r"\def\a{3}{\gdef\a{2}\a}+\a", "4"),
        (r"\providecommand{\pi}{5}\providecommand{\a}{2}\a+1", "3"),
        (r"\renewcommand{\sqrt}[1]{#1+3}\sqrt{9}", "12"),
        (
            r"\let\old\sqrt\renewcommand{\sqrt}[1]{\old{#1}+1}\sqrt{9}",
            "4",
        ),
        (r"\NewDocumentCommand{\cub}{O{3}m}{#2^{#1}}\cub{3}", "27"),
        (
            r"\NewDocumentCommand{\f}{om}{\IfNoValueTF{#1}{#2}{#1+#2}}\f2+\f[2]3",
            "7",
        ),
        (
            r"\NewDocumentCommand{\f}{sm}{\IfBooleanTF{#1}{-#2}{#2}}\f*2+\f3",
            "1",
        ),
        (
            r"\DeclarePairedDelimiter{\abs}{\lvert}{\rvert}\abs*{-3}",
            "3",
        ),
        (
            r"\newenvironment{mat}{\begin{pmatrix}}{\end{pmatrix}}\det\begin{mat}1&2\\3&4\end{mat}",
            "-2",
        ),
        (r"\def\A{\alpha}\A-\A+2", "2"),
        (r"\newcommand{\dd}{\,\mathrm{d}}\int_0^1 x^2\dd x", "1/3"),
        (r"\newcommand{\sq}[1]{{#1}^2}\int_0^1\sq{x}\,dx", "1/3"),
        (r"\newcommand{\sq}[1]{{#1}^2}\sum_{k=1}^3\sq{k}", "14"),
        (r"\newcommand{\scale}[1]{{#1}x}\int_0^1\scale2\,dx", "1"),
        (r"\newcommand{\sq}[1]{{#1}^2}\frac{d}{dx}\sq{x}", "2*x"),
        (r"\def\pow#1#2{#1^{#2}}\pow23", "8"),
        (
            r"\newcommand\R{\mathbb{R}}\forall x \in \R : x^2\geq 0",
            "true",
        ),
        (r"\DeclareMathOperator{\mySin}{sin}\mySin(0)", "0"),
        (r"\newcommand{\one}{1} $\one+1$", "2"),
    ] {
        let a = run(src, "", "α=7", Form::Evaluate).unwrap_or_else(|e| panic!("{src} {e:?}"));
        assert_eq!(a.value, want, "{src}");
    }
}

#[test]
fn preamble_bindings_and_all_languages() {
    let preamble = "\\newcommand{\\sq}[1]{{#1}^2}% comment\n\\DeclareMathOperator{\\op}{square}\n";
    for src in [r"\op{4}", r"\op(4)", r"\sq{4}"] {
        assert_eq!(
            run(src, preamble, r"square(x)=\sq{x}", Form::Evaluate)
                .unwrap()
                .value,
            "16"
        );
    }
    for &locale in Locale::ALL {
        let mut r = Request::new(r"\sq{1+2}", locale, Kind::Expression);
        r.context.insert("macros".into(), preamble.into());
        let Outcome::Complete(a) = convert(&r).unwrap() else {
            panic!()
        };
        let n = a.notation.unwrap();
        for other in [&n.latex, &n.unicode, &n.mathml, &n.content_mathml] {
            assert_eq!(run(other, "", "", Form::Evaluate).unwrap().value, "9");
        }
        r.direction = Direction::Parse;
        r.input = a.text.into();
        r.form = Form::Evaluate;
        let Outcome::Complete(b) = convert(&r).unwrap() else {
            panic!()
        };
        assert_eq!(b.value, "9")
    }
    assert!(run(r"\sq{4}", "", "", Form::Words).is_err());
}

#[test]
fn groups_delimiters_and_operators() {
    for (src, want) in [
        (r"\newcommand{\mul}[2]{#1#2}\mul{x}{y}", "6"),
        (r"\def\A{x}\def\B{y}\A\B", "6"),
        (r"\def\A{x}\A y", "6"),
        (r"\newcommand{\квадрат}[1]{(#1)^2}\квадрат{3}", "9"),
        (r"\newcommand{\平方}[1]{(#1)^2}\平方{5}", "25"),
        (
            r"\newenvironment{括号}{(}{)}\begin{括号}3+4\end{括号}^2",
            "49",
        ),
        (
            r"\newcommand{\Answer}[1]{\boxed{#1}}\Answer{\frac{1}{3}+x}",
            "7/3",
        ),
        (
            r"\newcommand{\dd}{\mathop{}\!\mathrm{d}}\int_0^1 x^2\dd x",
            "1/3",
        ),
        (
            r"\def\der#1#2{\frac{\mathrm{d}#1}{\mathrm{d}#2}}\der{x^3}{x}",
            "12",
        ),
        (
            r"\def\der#1#2{\frac{\partial #1}{\partial #2}}\der{x^3}{x}",
            "12",
        ),
        (
            r"\DeclarePairedDelimiterXPP{\twice}[1]{2\cdot}{\lvert}{\rvert}{+1}{#1}\twice*{-3}",
            "7",
        ),
        (
            r"\NewDocumentEnvironment{power}{O{2}}{(}{)^{#1}}\begin{power}[3]1+2\end{power}",
            "27",
        ),
        (
            r"\NewDocumentEnvironment{twice}{+b}{(#1)+(#1)}{}\begin{twice}2+3\end{twice}",
            "10",
        ),
        (
            r"\NewDocumentEnvironment{plus}{mb}{(#2)}{+#1}\begin{plus}{2}\begin{plus}{3}4\end{plus}\end{plus}",
            "9",
        ),
        (
            r"\NewDocumentEnvironment{nested}{m}{(#1+}{+#1)}\begin{nested}{1}\begin{nested}{2}3\end{nested}\end{nested}",
            "9",
        ),
        (
            r"\DeclarePairedDelimiter{\ceil}{\lceil}{\rceil}\ceil*{-1.2}+\ceil[\Big]{3.2}",
            "3",
        ),
        (
            r"\DeclarePairedDelimiter{\floor}{\lfloor}{\rfloor}\floor{-0.5}",
            "-1",
        ),
        (
            r"\DeclarePairedDelimiterX{\dist}[2]{\lvert}{\rvert}{#1-#2}\dist{4}{8}",
            "4",
        ),
        (
            r"\newcommand{\abs}[1]{\left\lvert #1\right\rvert}\abs{-8}",
            "8",
        ),
        (
            r"\newcommand{\norm}[1]{\left\lVert #1\right\rVert}\norm{\langle 3, 4\rangle}",
            "5",
        ),
        (r"\def\pair#1#2{\gcd{#1,#2}}\pair{18}{42}", "6"),
        (
            r"\def\pair#1#2{\operatorname*{max}(#1,#2)}\pair{18}{42}",
            "42",
        ),
        (r"\DeclareMathOperator*{\mn}{min}\mn(7, 4, 9)", "4"),
        (
            r"\NewDocumentCommand{\my}{d()m}{\IfValueTF{#1}{#1+#2}{#2}}\my(2){3}+\my{4}",
            "9",
        ),
        (r"\NewDocumentCommand{\foo}{D(){5}m}{#1+#2}\foo{3}", "8"),
        (r"\NewDocumentCommand{\foo}{r()m}{#1+#2}\foo(4){5}", "9"),
        (
            r"\NewDocumentCommand{\foo}{t+ m}{\IfBooleanTF{#1}{#2+1}{#2}}\foo+{3}",
            "4",
        ),
        (
            r"\NewDocumentEnvironment{power}{O{2}}{\def\p{#1}(}{)^\p}\begin{power}[3]1+2\end{power}",
            "27",
        ),
        (
            r"\newenvironment{scope}{\def\a{8}}{}\def\a{2}\begin{scope}\a\end{scope}+\a",
            "10",
        ),
        (r"\def\make#1{\def\f##1{##1+#1}}\make{4}\f{5}", "9"),
        (r"\def\A{3}\edef\B{\noexpand\A}\def\A{7}\B", "7"),
        (
            r"\def\A{3}\begingroup\def\A{5}\xdef\B{\A}\endgroup\A+\B",
            "8",
        ),
        (r"\def\A{3}\begingroup\global\def\A{5}\endgroup\A", "5"),
        ("\\newcommand{\\a}{4}% explanation\n\\a + 3 % trailing", "7"),
        ("1+2 % trailing comment", "3"),
        (
            r"\left\lfloor 3.2\right\rfloor+\left\lceil 1.1\right\rceil",
            "5",
        ),
        ("⌊3.2⌋+⌈1.1⌉", "5"),
    ] {
        let out = run(src, "", "x=2;y=3", Form::Evaluate).unwrap_or_else(|e| panic!("{src} {e:?}"));
        assert_eq!(out.value, want, "{src}");
        let n = out.notation.unwrap();
        for s in [&n.latex, &n.unicode, &n.mathml, &n.content_mathml] {
            let back = run(s, "", "x=2;y=3", Form::Evaluate)
                .unwrap_or_else(|e| panic!("{src} -> {s} {e:?}"));
            assert_eq!(out.ast, back.ast, "{src} -> {s}");
            assert_eq!(back.value, want);
        }
    }
}

#[test]
fn operator_scripts_bind_to_the_operand() {
    let src = r"\DeclareMathOperator*{\argmax}{argmax}\argmax_{x\in X} f(x)";
    let data = run(src, "", "", Form::Words).unwrap();
    let n = data.notation.unwrap();
    assert!(matches!(data.ast, Some(Expr::Apply { .. })), "{}", n.latex);
    for form in [&n.latex, &n.unicode, &n.mathml, &n.content_mathml] {
        assert_eq!(
            run(form, "", "", Form::Words).unwrap().ast,
            data.ast,
            "{form}"
        );
    }
}

#[test]
fn typed_notation_uses_macros_without_evaluating_arbitrary_expressions() {
    for (kind, src, want) in [
        (Kind::Integer, "42", "42"),
        (Kind::Decimal, "1.25", "1.25"),
        (Kind::Fraction, r"\frac{1}{3}", "1/3"),
        (Kind::MixedFraction, r"2\frac{1}{3}", "2 1/3"),
        (Kind::Percent, r"25\%", "25%"),
        (Kind::Ratio, "1:2", "1:2"),
        (Kind::Power, r"10^{3}", "10^3"),
        (Kind::Scientific, r"1.2\times 10^{3}", "1.2e3"),
        (Kind::Identifier, r"\alpha", "α"),
    ] {
        let mut q = Request::new(r"\given", Locale::En, kind);
        q.context
            .insert("macros".into(), format!(r"\newcommand{{\given}}{{{src}}}"));
        q.form = Form::ContentMathml;
        let Outcome::Complete(a) = convert(&q).unwrap_or_else(|e| panic!("{kind} {e:?}")) else {
            panic!()
        };
        assert_eq!(a.value, want, "{kind}");
        q.input = a.text.into();
        q.context.clear();
        let Outcome::Complete(b) = convert(&q).unwrap_or_else(|e| panic!("{kind} {e:?}")) else {
            panic!()
        };
        assert_eq!(a.value, b.value);
    }
    assert!(
        convert(&Request::new(
            r"\def\answer{41+1}\answer",
            Locale::En,
            Kind::Integer
        ))
        .is_err()
    );
}

#[test]
fn macro_limits_cover_definitions_arguments_and_expanded_text() {
    let mut defs = String::from("\\newcommand{\\a}{4}\n%");
    defs.push_str(&" ".repeat(limits::MACRO_BYTES - defs.len()));
    assert_eq!(run(r"\a+3", &defs, "", Form::Evaluate).unwrap().value, "7");
    defs.push(' ');
    assert_eq!(
        run(r"\a", &defs, "", Form::Words).unwrap_err().code,
        ErrorCode::LimitExceeded
    );
    let mut declarations = r"\def\a{2}".repeat(limits::MACRO_DEFINITIONS);
    assert_eq!(
        run(r"\a", &declarations, "", Form::Evaluate).unwrap().value,
        "2"
    );
    declarations.push_str(r"\def\b{3}");
    assert_eq!(
        run(r"\b", &declarations, "", Form::Words).unwrap_err().code,
        ErrorCode::LimitExceeded
    );
    let expanded = format!(r"\def\large{{{}}}", "1".repeat(limits::FORMULA_BYTES + 1));
    assert_eq!(
        run(r"\large", &expanded, "", Form::Words).unwrap_err().code,
        ErrorCode::LimitExceeded
    );
    let mut prefixed = String::from("%");
    prefixed.push_str(&".".repeat(limits::FORMULA_BYTES));
    prefixed.push_str("\n\\newcommand{\\a}{3}\\a+1");
    assert_eq!(run(&prefixed, "", "", Form::Evaluate).unwrap().value, "4");
    let literal = r#""\u2212 20% \u03b1 \\newcommand{\\x}{1}""#;
    let a = run(literal, r"\def\x{10}", "", Form::Words).unwrap();
    assert!(matches!(a.ast, Some(Expr::Text {text}) if text == r"− 20% α \newcommand{\x}{1}"));
}

#[test]
fn malformed_and_unbounded_definitions_fail_closed() {
    for bad in [
        r"\newcommand{\x}[1]{#2}\x{1}",
        r"\newcommand{\a}[10]{0}\a",
        r"\NewDocumentCommand{\a}{b}{#1}\a",
        r"\NewDocumentEnvironment{a}{b m}{#1}{}\begin{a}1\end{a}",
        r"\NewDocumentEnvironment{a}{b}{#1}{}\begin{a}1",
        r"\NewDocumentEnvironment{a}{m}{#1}{#2}\begin{a}1\end{a}",
        r"\newcommand{\a}[0][1]{2}\a",
        r"\renewcommand\xyz{1}\xyz",
        r"\newcommand\sin{1}\sin",
        r"\def\a#2{#2}\a{3}",
        r"\newcommand{\a}[2]{#1+#2}\a{3}",
        r"\def\x{\input{file}}1",
        r"\def\x{\write18{bad}}\x",
        r"\def\x{\csname foo\endcsname}\x",
        r"\def\bad{1}",
        r"\def\a#1{#1}\a{3",
        r"\newcommand\abc{2}\newcommand\abc{3}\abc",
        r"\def\x{2}\endgroup\x",
        r"\newenvironment{a}{(}{)}\begin{a}1)",
        r"\newenvironment{a}{(}{)}(1\end{a}",
        r"\lfloor 1.2\rceil",
        r"\def\a{2}{\def\b{3}\a}+\b",
    ] {
        assert!(run(bad, "", "", Form::Words).is_err(), "{bad}");
    }
    for bad in [
        r"\def\a{\a}\a",
        r"\def\a{\b}\def\b{\a}\a",
        r"\def\f#1{\f{#1#1}}\f1",
    ] {
        assert_eq!(
            run(bad, "", "", Form::Words).unwrap_err().code,
            ErrorCode::LimitExceeded
        );
    }
    assert_eq!(
        run("1", "x+1", "", Form::Words).unwrap_err().code,
        ErrorCode::InvalidContext
    );
}
