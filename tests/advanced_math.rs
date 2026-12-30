use numera::*;

fn run(s: &str, l: Locale, syntax: Option<Syntax>, form: Form) -> Box<Output> {
    let mut q = Request::new(s, l, Kind::Expression);
    q.syntax = syntax;
    q.form = form;
    let Outcome::Complete(a) =
        convert(&q).unwrap_or_else(|e| panic!("{s} {l} {syntax:?} {form}: {e:?}"))
    else {
        panic!("Unexpected clarification for {q:?}")
    };
    a
}

const EXAMPLES: &[&str] = &[
    "𝛛𝑥²/𝛛𝑥",
    "𝛁{𝑥²+𝑦²}",
    "∂f(x,y)/∂x",
    "sin′(x)",
    r"\vec{a}\perp\vec{b}",
    r"\vec{u}\parallel\vec{v}",
    "a×b",
    "a·b",
    "a*b",
    r"\cos^{\prime\prime}(x)",
    "df(x)/dx",
    "d sin(x)/dx",
    "dx²/dx",
    "∛27+∜16",
    "½+⅓",
    "2½",
    "𝑎𝑏₁+𝛼+𝝅",
    "∫₀¹ 𝑥² ⅆ𝑥",
    "∫₁² dx/x²",
    r"\int \frac{dx}{1+x^2}",
    r"\int \frac{x\,dx}{1+x^2}",
    "0≤x<3",
    "∫ₐᵇ x² dx",
    "∑ᵢ₌₁ⁿ i⁻²",
    "∂(x²)/∂x",
    "d(x^3+1)/dx",
    r"\iint_0^1 xy\,dxdy",
    r"\oint_C \vec{F}\cdot d\vec{r}",
    "∮_C F⃗·ⅆr⃗",
    "2+∇{x²+y²}",
    "a+2*b⃗",
    "∑ᵢ₌₁ⁿ i",
    "∇²{x^2+y^2}",
    "x^2_i",
    "lim x→0 sin(x)/x",
    "∀x∈ℝ x²≥0",
    "f⁽³⁾(x)",
    r"\int_0^1 x^2\,\mathrm d x",
    r"\int_0^1 x^2\,dx",
    r"\int (x+1)\,\mathrm{d}x",
    r"\iint_D x*y\,dx\,dy",
    r"\iiint_{0}^{1} x*y*z\,dx\,dy\,dz",
    r"\oint_C f(z)\,dz",
    r"\int_{-\infty}^{+\infty} \exp(-x^2)\,dx",
    r"\int_0^2\int_0^x y\,dy\,dx+1",
    r"\sum_{i=1}^{n} i^2",
    r"\prod_{k=1}^{5}{k+1}",
    r"\lim_{x\to 0}\frac{\sin x}{x}",
    r"\lim_{n\to\infty}\frac{1}{n}",
    r"\lim_{x\to 0^+} \ln(x)",
    r"\frac{dy}{dx}",
    r"\frac{d}{dx}x^3",
    r"\frac{d^2 y}{dx^2}",
    r"\frac{\partial f}{\partial x}",
    r"\frac{\partial^2}{\partial x\partial y}{x^2*y^3}",
    r"f'(x)",
    r"f''(x)",
    r"g^{\prime}(y)",
    r"(x^3)'",
    r"\partial_x {x^2+y^2}",
    r"\nabla{x^2+y^2+z^2}",
    r"\nabla\cdot\vec{F}",
    r"\nabla\times\vec{F}",
    r"\vec{a}\cdot\vec{b}",
    r"\overrightarrow{AB}",
    r"\langle 1,2,3\rangle\times\langle 4,5,6\rangle",
    r"\alpha_1^{2}+\Gamma+\varepsilon+\Psi+\Omega",
    r"a_{i,j}",
    r"x_{i+1}",
    r"\log_{2}(8)",
    r"\sin^2(x)+\cos^2(x)",
    r"5!",
    r"6!!",
    r"\binom{7}{3}",
    r"(a+b)!",
    r"\sqrt[3]{x_2^2}",
    r"\forall x\in\mathbb{R}:x^2\ge 0",
    r"\exists x\in\{1,2,3\}:x=2",
    r"\{1,2\}\cup\{2,3\}",
    r"\{1,2\}\cap\{2,3\}",
    r"x\notin A",
    r"A\subseteq B",
    r"\emptyset",
    r"\infty",
    r"\partial",
    r"\sum",
    r"\int",
    r"\nabla",
    r"\begin{pmatrix}1&2\\3&4\end{pmatrix}",
    r"\begin{bmatrix}1&2\\3&4\end{bmatrix}^2",
    r"\begin{matrix}x_1&\alpha\\0&1\end{matrix}",
    r"\begin{vmatrix}a&b\\c&d\end{vmatrix}",
    r"\begin{cases}x+y=3\\x-y=1\end{cases}",
    r"\left\{\begin{aligned}2x+y&=5\\ x-y&=1\end{aligned}\right.",
    r"\frac{1}{\sqrt{x^{2}+1}}",
    r"\frac{1}{2}+\frac{1}{3}",
    r"\cos(x)^{2}+\sin(x)^{2}=1",
    r"\sqrt[3]{27}",
    r"\abs{-2}",
];

#[test]
fn compact_unicode_fractions_match_numeric_and_mathml_forms() {
    for (input, plain, kind) in [
        ("½", "1/2", Kind::Fraction),
        ("−2⅓", "-2 1/3", Kind::MixedFraction),
    ] {
        for &locale in Locale::ALL {
            let expected = convert(&Request::new(plain, locale, kind)).unwrap();
            let Outcome::Complete(a) = expected else {
                panic!()
            };
            for source in [input.to_owned(), format!("<math><mn>{input}</mn></math>")] {
                let Outcome::Complete(b) = convert(&Request::new(source, locale, kind)).unwrap()
                else {
                    panic!()
                };
                assert_eq!(a.value, b.value);
                assert_eq!(a.text, b.text);
                assert_eq!(a.notation, b.notation);
            }
        }
    }
}

#[test]
fn all_greek_letters_variants_and_operator_names() {
    for symbol in "αβγδεζηθικλμνξοπρστυφχψωΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩϵϑϰϖϱςϕ".chars()
    {
        let s = symbol.to_string();
        for &l in Locale::ALL {
            for kind in [Kind::Identifier, Kind::Expression] {
                let mut r = Request::new(s.clone(), l, kind);
                let Outcome::Complete(a) = convert(&r).unwrap() else {
                    panic!()
                };
                let n = a.notation.unwrap();
                for src in [n.latex, n.mathml, n.unicode] {
                    r.input = src.into();
                    let Outcome::Complete(b) = convert(&r).unwrap() else {
                        panic!()
                    };
                    assert_eq!(a.text, b.text);
                    assert_eq!(b.value, s);
                }
                r.direction = Direction::Parse;
                r.input = a.text.into();
                let Outcome::Complete(b) = convert(&r).unwrap_or_else(|e| panic!("{r:?}: {e:?}"))
                else {
                    panic!()
                };
                assert_eq!(b.value, s, "{r:?}");
            }
        }
    }
    for s in [
        "∫", "∬", "∭", "∮", "∑", "∏", "∂", "∇", "∀", "∃", "∈", "∉", "∪", "∩", "⊂", "⊆", "∞", "∅",
        "→", "′", "″", "!", "lim", "+", "−", "*", "÷", "×", "·", "^", "<", ">", "=", "≠", "≈", "≤",
        "≥", "√", "sin", "cos", "tan", "ln", "log", "abs", "∛", "∜", "⁄", "‼", "∃!", "∇·", "∇×",
        "∇²", "d/dx", "∂/∂x", "d²/dx²",
    ] {
        for &l in Locale::ALL {
            let a = run(s, l, None, Form::Words);
            let n = a.notation.as_ref().unwrap();
            for src in [&n.mathml, &n.unicode, &n.latex] {
                assert_eq!(run(src, l, None, Form::Words).ast, a.ast, "{s} as {src}");
            }
            let mut r = Request::new(a.text, l, Kind::Expression);
            r.direction = Direction::Parse;
            let Outcome::Complete(b) = convert(&r).unwrap_or_else(|e| panic!("{s} {r:?}: {e:?}"))
            else {
                panic!()
            };
            assert_eq!(b.ast, a.ast, "{s} {l}");
        }
    }
}

#[test]
fn readings_roundtrip() {
    let mut errors = vec![];
    for &l in Locale::ALL {
        for &s in EXAMPLES {
            let a = run(s, l, None, Form::Words);
            let mut r = Request::new(a.text.clone(), l, Kind::Expression);
            r.direction = Direction::Parse;
            r.syntax = Some(Syntax::Latex);
            match convert(&r) {
                Ok(Outcome::Complete(b)) if a.ast == b.ast => {}
                Ok(Outcome::Complete(b)) => errors.push(format!(
                    "{s} via {}\n  {} != {}",
                    a.text,
                    a.notation.unwrap().latex,
                    b.text
                )),
                other => errors.push(format!("{s} via {} {other:?}", a.text)),
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn four_formats_roundtrip() {
    let mut errors = vec![];
    for s in EXAMPLES {
        let a = run(s, Locale::Ru, None, Form::Latex);
        let n = a.notation.as_ref().unwrap();
        for (syntax, input) in [
            (Syntax::Mathml, &n.mathml),
            (Syntax::ContentMathml, &n.content_mathml),
            (Syntax::Latex, &n.latex),
            (Syntax::Unicode, &n.unicode),
        ] {
            let mut r = Request::new(input.clone(), Locale::Ru, Kind::Expression);
            r.syntax = Some(syntax);
            r.form = Form::Latex;
            match convert(&r) {
                Ok(Outcome::Complete(b)) if a.ast == b.ast && a.notation == b.notation => {}
                Ok(Outcome::Complete(b)) => {
                    errors.push(format!("{s} via {input}\n  {} != {}", a.text, b.text))
                }
                other => errors.push(format!("{s} via {input} {other:?}")),
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}
