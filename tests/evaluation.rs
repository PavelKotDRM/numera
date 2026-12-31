//! Independent results for exact, symbolic and approximate evaluation.
use numera::*;

fn query(input: &str, bindings: &str) -> Request {
    let mut r = Request::new(input, Locale::Ru, Kind::Expression);
    r.form = Form::Evaluate;
    if !bindings.is_empty() {
        r.context.insert("bindings".into(), bindings.into());
    }
    r
}

fn result(r: &Request) -> Box<Output> {
    match convert(r).unwrap_or_else(|e| panic!("{r:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        other => panic!("Unexpected clarification {other:?}"),
    }
}

fn check_answer(a: &Output, l: Locale) {
    let e = a.evaluation.as_ref().unwrap();
    assert_eq!(e.approximate, a.text.starts_with("≈ "));
    for (direction, input) in [
        (Direction::Render, &e.notation.latex),
        (Direction::Render, &e.notation.mathml),
        (Direction::Render, &e.notation.content_mathml),
        (Direction::Render, &e.notation.unicode),
        (
            Direction::Parse,
            e.words
                .as_ref()
                .expect("a reading in the selected language"),
        ),
    ] {
        let mut r = Request::new(input.as_str(), l, Kind::Expression);
        r.direction = direction;
        let b = result(&r);
        assert_eq!(
            b.ast.as_ref(),
            Some(&e.ast),
            "{} computed as {input}",
            a.source
        );
    }
}

fn verify(cases: &[(&str, &str, &str)]) {
    for &(src, bindings, expected) in cases {
        let mut r = query(src, bindings);
        let a = result(&r);
        assert_eq!(a.value, expected, "{src}");
        assert_eq!(a.text, expected, "{src}");
        let n = a.notation.as_ref().unwrap();
        for (syntax, input, locale) in [
            (Syntax::Latex, &n.latex, Locale::Ru),
            (Syntax::Unicode, &n.unicode, Locale::En),
            (Syntax::Mathml, &n.mathml, Locale::Zh),
            (Syntax::ContentMathml, &n.content_mathml, Locale::En),
        ] {
            r.input = input.as_str().into();
            r.locale = locale;
            r.syntax = Some(syntax);
            let b = result(&r);
            check_answer(&b, locale);
            assert_eq!(b.value, expected, "{src} via {input}");
            assert_eq!(b.ast, a.ast, "{src} via {input}");
        }
    }
}

#[test]
fn derivative_rules_and_evaluation_points() {
    verify(&[
        ("∂x²/∂x", "", "2*x"),
        ("d sin(x)/dx", "", "cos(x)"),
        ("sin′(x)", "", "cos(x)"),
        (r"\cos^{\prime\prime}(0)", "", "-1"),
        ("exp′(0)", "", "1"),
        ("dx³/dx", "", "3*x^2"),
        ("∂f(x,y)/∂x", "f(x,y)=x*y", "y"),
        ("df(x)/dx", "f(t)=t³", "3*x^2"),
        ("dy/dx", "y(t)=t³", "3*x^2"),
        ("d/dx 2x", "", "2"),
        ("∂(x²)/∂x", "", "2*x"),
        ("d(x^3+1)/dx", "", "3*x^2"),
        ("d/dx log_2(x)", "", "1/(x*ln(2))"),
        ("d/dx x^x", "", "x^x*(ln(x)+1)"),
        ("dy/dx", "y(x)=x^3;x=2", "12"),
        ("∂f/∂x", "f(x,y)=x^2*y;x=4;y=3", "24"),
        (r"\frac{d}{dx}x^3", "", "3*x^2"),
        ("ⅆ/ⅆx{x³+2×x}", "", "3*x^2+2"),
        (r"\frac{d^2}{dx^2}x^3", "", "6*x"),
        ("dy/dx", "y=x^2+2*x+1", "2*x+2"),
        ("d²y/dx²", "y=x^3;x=2", "12"),
        ("f′(2)", "f(t)=t^3", "12"),
        ("f''(x)", "f(t)=t^3", "6*x"),
        (r"f^{\prime}(x)", "f(t)=t^2;x=3", "6"),
        ("(x^3)'", "", "3*x^2"),
        (
            r"\frac{\partial^2}{\partial x\partial y}{x^2*y^3}",
            "",
            "6*x*y^2",
        ),
        (
            r"\frac{\partial f}{\partial x}",
            "f=x^2*y+y^3;x=2;y=5",
            "20",
        ),
        ("∂f/∂x", "f=x*y;x=4;y=3", "3"),
        (r"\partial_{x}{x^2+y^2}", "", "2*x"),
        (r"\frac{d}{dx} \ln(x)", "", "1/x"),
        (r"\frac{d}{dx}e^x", "", "e^x"),
        (r"\frac{d}{dx}\sin(x)", "", "cos(x)"),
        (r"\frac{d}{dx}\sin(x^2)", "x=0", "0"),
        (r"\frac{d}{dx}\frac{x+1}{x-1}", "x=3", "-1/2"),
        (r"\frac{d}{dx}\sqrt{x}", "x=4", "1/4"),
    ]);
}

#[test]
fn short_fraction_answers_are_reversible() {
    for (locale, expected) in [
        (Locale::Ru, "Одна третья."),
        (Locale::En, "One third."),
        (Locale::Zh, "三分之一。"),
    ] {
        let mut r = query("∫₀¹ x² dx", "");
        r.locale = locale;
        let a = result(&r);
        assert_eq!(
            a.evaluation.as_ref().unwrap().words.as_deref(),
            Some(expected)
        );
        check_answer(&a, locale);
        for sample in [
            "-1/2", "1/10", "3/4", "5/8", "17/21", "1/100", "123/999", "1/1001",
        ] {
            r.input = sample.into();
            check_answer(&result(&r), locale);
        }
    }
}

#[test]
fn integrals_and_limits() {
    verify(&[
        ("∫₀¹ x² dx", "", "1/3"),
        ("∫ dx/x", "", "ln(abs(x))+C"),
        (r"\int \frac{dx}{1+x^2}", "", "arctan(x)+C"),
        (r"\int \frac{x\,dx}{1+x^2}", "", "ln(abs(1+x^2))/2+C"),
        ("∫₁² dx/x²", "", "1/2"),
        ("∫ 1/√(1-x²) dx", "", "arcsin(x)+C"),
        ("∫ sin²(x) dx", "", "x/2-sin(2*x)/4+C"),
        ("∫ cos²(x) dx", "", "x/2+sin(2*x)/4+C"),
        ("∫ tan(x) dx", "", "-ln(abs(cos(x)))+C"),
        ("∫ cot(x) dx", "", "ln(abs(sin(x)))+C"),
        ("∫ x*exp(x²) dx", "", "exp(x^2)/2+C"),
        ("∫ x e^x dx", "", "x*e^x-e^x+C"),
        ("∫ x² sin(x) dx", "", "-(x^2*cos(x))+2*x*sin(x)+2*cos(x)+C"),
        ("∬₀¹ xy dA", "", "1/4"),
        ("∭₀¹ xyz dV", "", "1/8"),
        (r"\int_0^{\pi}\sin(x)\,dx", "", "2"),
        ("∫_{0}^{π/2} cos(x) dx", "", "1"),
        ("∫₀¹ ln(x) dx", "", "-1"),
        ("∫₀¹ 1/√(x) dx", "", "2"),
        ("∫_a^b x² dx", "", "b^3/3-a^3/3"),
        ("∫ (x+1)*(x+2) dx", "", "x^3/3+3*x^2/2+2*x+C"),
        ("∫ 2*x*cos(x²) dx", "", "sin(x^2)+C"),
        ("∫ 2*x*sin(x²) dx", "", "-cos(x^2)+C"),
        (r"\iint_0^1 xy\,dxdy", "", "1/4"),
        (r"\iint_D x*y\,dx\,dy", "D=[0,1]×[0,2]", "1"),
        (r"\int_{0}^{1}2x\,dx", "", "1"),
        (r"\int_0^1 x^2\,\mathrm{d}x+2", "", "7/3"),
        (r"\int x^2\,dx", "", "x^3/3+C"),
        (r"\int \cos x\,dx", "", "sin(x)+C"),
        (r"\int_0^2\int_0^x y\,dy\,dx", "", "4/3"),
        (r"\iint_0^1 x*y\,dx\,dy", "", "1/4"),
        (r"\iint_{[0,2]\times[0,3]} 1\,dx\,dy", "", "6"),
        (r"\iiint_{[0,1]^3} x*y*z\,dx\,dy\,dz", "", "1/8"),
        (r"\oint_C z^2\,dz", "", "0"),
        (r"\lim_{x\to 0}\frac{\sin x}{x}", "", "1"),
        ("lim_{x→0} x*sin(1/x)", "", "0"),
        ("lim_{x→0} cos(1/x²)*x²", "", "0"),
        (r"\lim_{x\to 0}\frac{1-\cos x}{x^2}", "", "1/2"),
        (r"\lim_{x\to 1}\frac{x^2-1}{x-1}", "", "2"),
        (r"\lim_{n\to\infty}\frac{2*n^2+1}{n^2-1}", "", "2"),
        (r"\lim_{x\to 0^+}\ln(x)", "", "-∞"),
        (r"\lim_{x\to 0^-} 1/x", "", "-∞"),
        (r"\lim_{x\to 0} 1/x^2", "", "∞"),
        ("∞+2", "", "∞"),
        ("1/∞", "", "0"),
    ]);
}

#[test]
fn mixed_symbolic_values_keep_the_approximation_flag() {
    for expr in ["(d/dx x²)+√(2)", "sin((d/dx x²)+√(2))", "√((d/dx x²)+√(2))"] {
        let a = result(&query(expr, ""));
        assert!(a.text.starts_with("≈ "), "{expr} returned {}", a.text);
        assert!(a.rules.iter().any(|r| r == "math.approximate"));
        check_answer(&a, Locale::Ru);
    }
}

#[test]
fn numerical_answers_are_labelled() {
    for (s, b, expected) in [
        ("√(2)", "", 2f64.sqrt()),
        ("∑_{n=0}^∞ 1/n!", "", std::f64::consts::E),
        (r"\sum_{k=1}^\infty \frac{2^k}{k!}", "", 2_f64.exp_m1()),
        ("∫_{-∞}^{∞}1/(1+x²) dx", "", std::f64::consts::PI),
        ("∫₀¹ 1/√(1-x²) dx", "", std::f64::consts::FRAC_PI_2),
        ("∫₀¹ sin(x)/x dx", "", 0.946083070367183),
        ("∫₀¹ 4*x^3/(x^4+1) dx", "", std::f64::consts::LN_2),
        ("∬₀¹ exp(-x²-y²) dx dy", "", 0.7468241328124271f64.powi(2)),
        ("∭₀¹ exp(-x²-y²-z²) dV", "", 0.7468241328124271f64.powi(3)),
        ("∑_{i=1}^{∞}1/i²", "", std::f64::consts::PI.powi(2) / 6.),
        (
            r"\oint_C \vec{F}\cdot d\vec{r}",
            "C(t)=⟨cos(t),sin(t)⟩;F=⟨-y,x⟩",
            std::f64::consts::TAU,
        ),
        (r"\int_0^1\exp(-x^2)\,dx", "", 0.7468241328124271),
        (
            r"\int_{-\infty}^{\infty}\exp(-x^2)\,dx",
            "",
            std::f64::consts::PI.sqrt(),
        ),
        (r"\lim_{n\to\infty}(1+1/n)^n", "", std::f64::consts::E),
        (
            r"\oint_C \langle -y,x\rangle dr",
            "C(t)=⟨cos(t),sin(t)⟩",
            std::f64::consts::TAU,
        ),
        (r"\oint_{|z|=1}\frac{1}{z}\,dz", "", std::f64::consts::TAU),
    ] {
        let mut req = query(s, b);
        let out = result(&req);
        let notation = out.notation.unwrap();
        for copy in [notation.latex, notation.unicode, notation.mathml] {
            req.input = copy.into();
            let a = result(&req);
            check_answer(&a, req.locale);
            assert!(a.rules.iter().any(|r| r == "math.approximate"), "{s}");
            assert!(a.text.starts_with("≈ "), "{s}");
            let value = if s.contains("|z|") {
                a.value.strip_suffix('i').unwrap()
            } else {
                &a.value
            };
            assert!(
                (value.parse::<f64>().unwrap() - expected).abs() < 1e-9,
                "{s} = {value}"
            );
        }
    }
}

#[test]
fn series_constants_and_functions() {
    verify(&[
        ("∏_{n=2}^∞(1-1/n²)", "", "1/2"),
        ("∑_{n=2}^∞ 1/(n*(n+1))", "", "1/2"),
        ("∑ᵢ₌₁³ xᵢ", "x₁=1;x₂=2;x₃=3", "6"),
        ("∏ᵢ₌₁³ xᵢ", "x=⟨1,2,3⟩", "6"),
        ("𝟐×𝟛", "", "6"),
        ("𝑥²+𝑦²", "x=3;y=4", "25"),
        ("∛27+∜16", "", "5"),
        ("½+⅓", "", "5/6"),
        ("−1⅔", "", "-5/3"),
        ("<math><mo>∛</mo><mn>27</mn></math>", "", "3"),
        ("<math><mn>½</mn><mo>+</mo><mn>⅓</mn></math>", "", "5/6"),
        (
            "<math><msup><mi>𝑥</mi><mn>𝟐</mn></msup></math>",
            "x=4",
            "16",
        ),
        (r"\sum_{i=1}^{10}i^2", "", "385"),
        (r"\sum_{k=1}^n k", "n=100", "5050"),
        (r"\sum_{k=1}^n k", "", "n*(n+1)/2"),
        ("∑_{i=1}^{n} i²", "", "n*(n+1)*(2*n+1)/6"),
        ("∑_{i=1}^{n} i³", "", "(n*(n+1)/2)^2"),
        ("∑_{i=1}^{n} 3", "", "3*n"),
        (r"\prod_{i=1}^{5}i", "", "120"),
        (r"\prod_{i=1}^n i", "", "n!"),
        (r"\sum_{n=0}^\infty 1/2^n", "", "2"),
        (r"\sum_{i\in\{2,4,6\}} i", "", "12"),
        ("5!", "", "120"),
        ("6!!", "", "48"),
        ("3!‼", "", "48"),
        ("3‼!", "", "6"),
        (
            "<math><apply><factorial/><apply><factorial/><cn>3</cn></apply></apply></math>",
            "",
            "720",
        ),
        ("0!", "", "1"),
        (r"\binom{10}{4}", "", "210"),
        (r"\log_2(8)", "", "3"),
        (r"\sin(\pi)", "", "0"),
        (r"\cos(\pi)", "", "-1"),
        (r"\sin(\frac{\pi}{2})", "", "1"),
        (r"\sqrt[3]{-27}", "", "-3"),
        ("2^(-3)", "", "1/8"),
        ("x₁+α", "x_1=3;α=4", "7"),
        ("x_2+x_{2}", "x₂=7", "14"),
        ("x₂+x_2", "x_{2}=7", "14"),
        ("x₂+x_{2}", "x_2=7", "14"),
        ("CO₂+CO_{2}", "CO_2=7", "14"),
        ("α₁+x₂", "α₁=3;x₂=4", "7"),
        ("α₁+x₂", r"\alpha_{1}=3;x_2=4", "7"),
        ("2±√(9)", "", "{5, -1}"),
        ("1±2∓3", "", "{0, 2}"),
        ("±4", "", "{4, -4}"),
    ]);
}

#[test]
fn vectors_and_matrices() {
    verify(&[
        ("∇f", "f(x,y)=x^2+y^2", "⟨2*x, 2*y⟩"),
        ("det([1,2;3,4])", "", "-2"),
        ("{x+y=3; x-y=1}", "", "x=2, y=1"),
        ("∇²{x^2+y^2}", "", "4"),
        (r"\nabla{x^2+y^2+z^2}", "", "⟨2*x, 2*y, 2*z⟩"),
        (r"\nabla\cdot\langle x,y,z\rangle", "", "3"),
        (r"\nabla\times\langle -y,x,0\rangle", "", "⟨0, 0, 2⟩"),
        ("∇·F⃗", "F=⟨x^2,y^2,z^2⟩;x=1;y=2;z=3", "12"),
        ("⟨1,2,3⟩·⟨4,5,6⟩", "", "32"),
        ("a·b", "a=⟨1,2,3⟩;b=⟨4,5,6⟩", "32"),
        ("a*b", "a=⟨1,2,3⟩;b=⟨4,5,6⟩", "32"),
        ("a×b", "a=⟨1,2,3⟩;b=⟨4,5,6⟩", "⟨-3, 6, -3⟩"),
        ("x×y", "x=3;y=5", "15"),
        ("∂/∂x{x×y}", "", "y"),
        ("⟨1,2⟩⊥⟨2,-1⟩", "", "true"),
        ("⟨1,0,2⟩∥⟨-2,0,-4⟩", "", "true"),
        ("⟨1,2⟩∥⟨2,3⟩", "", "false"),
        ("⟨1,2,3⟩*⟨4,5,6⟩", "", "32"),
        ("⟨1,2,3⟩×⟨4,5,6⟩", "", "⟨-3, 6, -3⟩"),
        (r"\vec{a}\cdot\vec{b}", "a=⟨1;2⟩;b=⟨5;6⟩", "17"),
        (
            r"\begin{bmatrix}1&2\\3&4\end{bmatrix}^2",
            "",
            "[[7, 10], [15, 22]]",
        ),
        (r"\begin{vmatrix}1&2\\3&4\end{vmatrix}", "", "-2"),
        ("det([[1,2],[3,4]])", "", "-2"),
        ("[[1,2],[3,4]]^{-1}", "", "[[-2, 1], [3/2, -1/2]]"),
        ("[[1,2],[3,4]]^T", "", "[[1, 3], [2, 4]]"),
        ("[[1,2],[3,4]]_{2,1}", "", "3"),
        (r"\begin{cases}x+y=3\\x-y=1\end{cases}", "", "x=2, y=1"),
        (
            r"\left\{\begin{aligned}2x+y&=5\\ x-y&=1\end{aligned}\right.",
            "",
            "x=2, y=1",
        ),
        (r"\begin{cases}x/2+y=2\\x-y=1\end{cases}", "", "x=2, y=1"),
        (r"\begin{cases}-x&x<0\\x&x\ge 0\end{cases}", "x=-3", "3"),
    ]);
}

#[test]
fn sets_and_propositions() {
    verify(&[
        ("1∈{1}", "", "true"),
        (r"\{1,2\}\cup\{2,3\}", "", "{1, 2, 3}"),
        (r"\{1,2\}\cap\{2,3\}", "", "{2}"),
        (r"\{1,2\}\setminus\{2,3\}", "", "{1}"),
        ("2∈{1,2,3}", "", "true"),
        (r"2\notin\emptyset", "", "true"),
        (r"\forall x\in\mathbb{R}:x^2\ge 0", "", "true"),
        (r"\exists x\in\{1,2,3\}:x=2", "", "true"),
        ("∀x∈ℝ:x²+1>0", "", "true"),
        ("∀x∈{1,2,3}:x>0", "", "true"),
        ("∃x∈ℝ:x²+1=0", "", "false"),
        ("∃x∈ℤ:x²=2", "", "false"),
        ("∃x∈ℕ:x²=4", "", "true"),
        ("∃!x∈ℤ:x²=4", "", "false"),
        ("∃!x∈ℕ:x²=4", "", "true"),
        ("∃!x∈ℕ:x²<4", "", "true"),
        ("∀x∈ℕ:x²>0", "", "true"),
        ("∀x∈ℤ:x²≥x", "", "true"),
        ("∀x∈ℚ:x²≠2", "", "true"),
        ("∀x∈ℝ:x∈ℂ", "", "true"),
        ("∃x∈ℝ:x∉ℤ", "", "true"),
        ("∀x∈ℕ:x≥1", "", "true"),
        ("∃!x∈ℕ:x≤1", "", "true"),
        ("2∈(1,3)", "", "true"),
        ("1∈(1,3)", "", "false"),
        ("(1,2)∈{1,2}×{1,2}", "", "true"),
        ("{0,1,2}∩ℕ", "", "{1, 2}"),
        ("ℤ∩{1,2,1/3}", "", "{1, 2}"),
        ("{0,1,2}∖ℕ", "", "{0}"),
        ("[1,2]∩[2,3]", "", "{2}"),
        ("[1,4]∩[2,5]", "", "[2, 4]"),
        ("[1,2]∪[2,3]", "", "[1, 3]"),
        ("[1,2]∩[3,4]", "", "{}"),
        (r"\mathbb{N}\subseteq\mathbb{R}", "", "true"),
        (r"\exists! x\in\{1,2\}:x>1", "", "true"),
        ("1<2∧2<3", "", "true"),
        ("0≤x<3", "x=2", "true"),
        ("7<8<9", "", "true"),
        ("1<2=3", "", "false"),
    ]);
}

#[test]
fn undefined_and_unbounded_requests_do_not_guess() {
    for (s, b, code) in [
        ("(-2)!", "", ErrorCode::Undefined),
        ("0/0", "", ErrorCode::Undefined),
        ("∞-∞", "", ErrorCode::Undefined),
        (r"\tan(\pi/2)", "", ErrorCode::Undefined),
        ("f′(2)", "", ErrorCode::Unsupported),
        ("f′", "", ErrorCode::Unsupported),
        ("d/dx ln(x)", "x=-1", ErrorCode::Undefined),
        ("d/dx (0*(1/x))", "x=0", ErrorCode::Undefined),
        ("∫₀¹ 0*(1/x) dx", "", ErrorCode::Undefined),
        ("∫₀² 3x²/(x³-1) dx", "", ErrorCode::Undefined),
        ("∫₀^{π} sin(x)/cos(x) dx", "", ErrorCode::Undefined),
        ("∫₀^{π} tan(x) dx", "", ErrorCode::Undefined),
        ("x", "x=y;y=x", ErrorCode::InvalidContext),
        (r"\int_{-1}^1\frac{1}{x}\,dx", "", ErrorCode::Undefined),
        (r"\lim_{x\to 0}1/x", "", ErrorCode::Unsupported),
        (r"\sum_{n=1}^{1000000}n", "", ErrorCode::LimitExceeded),
        (r"\sum_{i=1}^{\infty}i", "", ErrorCode::Unsupported),
        ("[[1,2],[2,4]]^{-1}", "", ErrorCode::Undefined),
        (
            r"\begin{cases}x+y=2\\x+y=3\end{cases}",
            "",
            ErrorCode::Undefined,
        ),
        (
            r"\begin{cases}x+y=2\\2*x+2*y=4\end{cases}",
            "",
            ErrorCode::Undefined,
        ),
        ("9999!", "", ErrorCode::LimitExceeded),
        ("x₁", "x₁=1;x_1=2", ErrorCode::InvalidContext),
        ("A×A", "A=B×B;B={1,2,3,4}", ErrorCode::LimitExceeded),
    ] {
        let error = convert(&query(s, b)).unwrap_err();
        assert_eq!(error.code, code, "{s} {error}");
    }
}
