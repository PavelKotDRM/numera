//! Emit the four formats from the same semantic tree. Only grammar-checked
//! names, digit strings and catalog operators reach these private constructors.
use super::*;

struct Part {
    tex: String,
    xml: String,
    row: bool,
}

impl Part {
    fn atom(tex: impl Into<String>, xml: String) -> Self {
        Self {
            tex: tex.into(),
            xml,
            row: false,
        }
    }

    fn row(tex: String, xml: String) -> Self {
        Self {
            tex,
            xml,
            row: true,
        }
    }

    /// Structured MathML slots (e.g. the denominator) accept one child.
    /// Flatten ordinary infix sequences so precedence is not changed by export.
    fn child(&self) -> String {
        if self.row {
            format!("<mrow>{}</mrow>", self.xml)
        } else {
            self.xml.clone()
        }
    }

    fn finish(self, unicode: String, content_mathml: String) -> Notation {
        let mathml = format!(
            r#"<math xmlns="{}">{}</math>"#,
            mathml::NAMESPACE,
            self.child()
        );
        Notation {
            latex: self.tex,
            mathml,
            content_mathml,
            unicode,
        }
    }

    fn number(literal: &str) -> Self {
        let (sign, digits) = number::split_sign(literal);
        Self::atom(digits, format!("<mn>{digits}</mn>")).signed(sign)
    }

    fn signed(self, sign: &str) -> Self {
        if sign.is_empty() {
            return self;
        }
        let symbol = unicode::op(sign);
        Self::row(
            format!(
                "{}{}",
                if sign.len() > 1 {
                    format!("{} ", symbols::tex(sign))
                } else {
                    sign.into()
                },
                self.tex
            ),
            format!("<mo>{symbol}</mo>{}", self.xml),
        )
    }

    fn id(name: &str) -> Self {
        let tex = if let Some(command) = name.chars().next().and_then(identifier::greek_command) {
            format!("\\{command}")
        } else if name.len() == 1 {
            name.into()
        } else {
            format!(r"\mathrm{{{}}}", name.replace('_', r"\_"))
        };
        Self::atom(tex, format!("<mi>{name}</mi>"))
    }

    fn fraction(a: Self, b: Self) -> Self {
        Self::atom(
            format!(r"\frac{{{}}}{{{}}}", a.tex, b.tex),
            format!("<mfrac>{}{}</mfrac>", a.child(), b.child()),
        )
    }

    fn binary(self, op: &str, rhs: Self) -> Self {
        if op == "^" {
            return Self::atom(
                format!("{}^{{{}}}", self.tex, rhs.tex),
                format!("<msup>{}{}</msup>", self.child(), rhs.child()),
            );
        }
        let command;
        let (tex, xml) = match op {
            "*" => (r"\times ", "×"),
            "-" => ("-", "−"),
            "<" => ("<", "&lt;"),
            ">" => (">", "&gt;"),
            "<=" => (r"\leq ", "≤"),
            ">=" => (r"\geq ", "≥"),
            "!=" => (r"\neq ", "≠"),
            "≈" => (r"\approx ", "≈"),
            _ if op.len() > 1 => {
                command = format!("{} ", symbols::tex(op));
                (command.as_str(), op)
            }
            _ => (op, op),
        };
        Self::row(
            infix_text(&self.tex, tex, &rhs.tex),
            format!("{}<mo>{xml}</mo>{}", self.xml, rhs.xml),
        )
    }
}

fn expression(expr: &Expr) -> Part {
    expression_in(expr, false)
}

fn expression_in(expr: &Expr, list: bool) -> Part {
    use Expr::*;
    match expr {
        Text { text } => Part::atom(
            literal::tex(text),
            format!("<mtext>{}</mtext>", literal::xml(text)),
        ),
        Number { literal } => {
            let mut part = Part::number(literal);
            if list && literal.contains(',') {
                part.tex = part.tex.replace(',', "{,}");
            }
            part
        }
        Identifier { name } => Part::id(name),
        Group { arg } => {
            let a = expression(arg);
            Part::row(
                format!("({})", a.tex),
                format!("<mo>(</mo>{}<mo>)</mo>", a.xml),
            )
        }
        Unary { op, arg } if matches!(op.as_str(), "+" | "-" | "±" | "∓") => {
            expression_in(arg, list).signed(op)
        }
        Binary { op, left, right } => {
            let a = if op == "^" {
                script_base(left, list, "^")
            } else {
                expression_in(left, list)
            };
            a.binary(product_sign(op, left, right), expression_in(right, list))
        }
        Fraction {
            numerator,
            denominator,
        } => Part::fraction(expression(numerator), expression(denominator)),
        Root { degree, radicand } => {
            let a = expression(radicand);
            if let Some(d) = degree {
                let d = expression(d);
                Part::atom(
                    format!(r"\sqrt[{}]{{{}}}", d.tex, a.tex),
                    format!("<mroot>{}{}</mroot>", a.child(), d.child()),
                )
            } else {
                Part::atom(
                    format!(r"\sqrt{{{}}}", a.tex),
                    format!("<msqrt>{}</msqrt>", a.xml),
                )
            }
        }
        Call { name, arg } => {
            let a = expression_in(arg, list && matches!(name.as_str(), "abs" | "norm"));
            if matches!(name.as_str(), "abs" | "norm")
                && matches!(&**arg, Identifier { .. } | Number { .. })
            {
                let (mark, cmd) = if name == "abs" {
                    ("|", "vert")
                } else {
                    ("‖", "Vert")
                };
                return Part::atom(
                    format!(r"\left\l{cmd} {}\right\r{cmd}", a.tex),
                    format!("<mrow><mo>{mark}</mo>{}<mo>{mark}</mo></mrow>", a.xml),
                );
            }
            let cmd = if matches!(name.as_str(), "abs" | "norm" | "tr") {
                format!(r"\operatorname{{{name}}}")
            } else {
                format!("\\{name}")
            };
            Part::row(
                format!("{cmd}({})", a.tex),
                format!(
                    "<mi>{name}</mi><mo>&#x2061;</mo><mo>(</mo>{}<mo>)</mo>",
                    a.xml
                ),
            )
        }
        Symbol { symbol } if symbol == "∇²" => {
            Part::atom(r"\nabla^{2}", "<msup><mo>∇</mo><mn>2</mn></msup>".into())
        }
        Symbol { symbol } if matches!(symbol.as_str(), "∇·" | "∇×" | "∃!") => {
            let (tex, xml) = match symbol.as_str() {
                "∃!" => (r"\exists!", "<mo>∃</mo><mo>!</mo>"),
                "∇·" => (r"\nabla\cdot", "<mo>∇</mo><mo>·</mo>"),
                _ => (r"\nabla\times", "<mo>∇</mo><mo>×</mo>"),
            };
            Part::row(tex.into(), xml.into())
        }
        Symbol { symbol } => {
            let xml = match symbol.as_str() {
                "*" => "∗",
                "/" => "÷",
                _ => unicode::op(symbol),
            };
            let tex = match symbol.as_str() {
                "-" => "-".into(),
                s if super::lex::function(s) => {
                    if matches!(s, "tr" | "norm" | "abs") {
                        format!(r"\operatorname{{{s}}}")
                    } else {
                        format!(r"\{s}")
                    }
                }
                "ⅆ" => "ⅆ".into(),
                "∛" => r"\sqrt[3]{}".into(),
                "∜" => r"\sqrt[4]{}".into(),
                "ⅈ" => r"\mathrm{i}".into(),
                "!" | "!!" => symbol.clone(),
                "″" => r"\prime\prime".into(),
                "‴" => r"\prime\prime\prime".into(),
                "⁗" => r"\prime\prime\prime\prime".into(),
                _ => symbols::tex(xml),
            };
            let tag =
                if symbols::blackboard_letter(symbol).is_some() || super::lex::function(symbol) {
                    "mi"
                } else {
                    "mo"
                };
            let xml = match xml {
                "<" => "&lt;",
                ">" => "&gt;",
                _ => xml,
            };
            Part::atom(tex, format!("<{tag}>{xml}</{tag}>"))
        }
        Unary { op, arg } => {
            let a = expression(arg);
            if op == "vec" {
                Part::atom(
                    format!(r"\vec{{{}}}", a.tex),
                    format!(r#"<mover accent="true">{}<mo>→</mo></mover>"#, a.child()),
                )
            } else if op == "∇²" {
                Part::atom(
                    format!(r"\nabla^{{2}}{{{}}}", a.tex),
                    format!(
                        "<mrow><msup><mo>∇</mo><mn>2</mn></msup><mrow>{}</mrow></mrow>",
                        a.xml
                    ),
                )
            } else {
                let ops = op.chars().map(|c| c.to_string()).collect::<Vec<_>>();
                let tex = ops.iter().map(|v| symbols::tex(v)).collect::<String>();
                let xml = ops
                    .iter()
                    .map(|v| format!("<mo>{v}</mo>"))
                    .collect::<String>();
                Part::atom(
                    format!("{tex}{{{}}}", a.tex),
                    format!("<mrow>{xml}<mrow>{}</mrow></mrow>", a.xml),
                )
            }
        }
        Subscript { base, index } => {
            let a = if matches!(&**base,Identifier{name} if name=="log") {
                Part::atom(r"\log", "<mi>log</mi>".into())
            } else {
                script_base(base, list, "_")
            };
            let b = expression_in(index, true);
            Part::atom(
                format!("{}_{{{}}}", a.tex, b.tex),
                format!("<msub>{}{}</msub>", a.child(), b.child()),
            )
        }
        Postfix { op, arg } => {
            let a = script_base(arg, list, op);
            if op == "°" {
                Part::atom(
                    format!(r"{}^{{\circ}}", a.tex),
                    format!("<mrow>{}<mo>°</mo></mrow>", a.child()),
                )
            } else if matches!(op.as_str(), "!" | "!!") {
                let mark = if op == "!!" && matches!(&**arg, Postfix { op, .. } if op == "!") {
                    r"\mathord{!!}"
                } else {
                    op
                };
                Part::atom(
                    format!("{}{mark}", a.tex),
                    format!("<mrow>{}<mo>{op}</mo></mrow>", a.child()),
                )
            } else {
                let p = match op.as_str() {
                    "′" => "'",
                    "″" => "''",
                    "‴" => "'''",
                    "⁗" => "''''",
                    "⁺" => "^{+}",
                    "⁻" => "^{-}",
                    _ => op,
                };
                let mark = match op.as_str() {
                    "⁺" => "+",
                    "⁻" => "−",
                    _ => op,
                };
                let tex = if p.starts_with('\'')
                    && matches!(&**arg, Postfix { op, .. } if matches!(op.as_str(), "′" | "″" | "‴" | "⁗"))
                {
                    format!("{}^{{{}}}", a.tex, r"\prime".repeat(p.len()))
                } else {
                    format!("{}{p}", a.tex)
                };
                Part::atom(tex, format!("<msup>{}<mo>{mark}</mo></msup>", a.child()))
            }
        }
        Apply { function, args } => {
            if matches!(function.as_ref(),Identifier { name } if name=="boxed")
                && let [arg] = args.as_slice()
            {
                let part = expression(arg);
                return Part::atom(
                    format!(r"\boxed{{{}}}", part.tex),
                    format!(r#"<menclose notation="box">{}</menclose>"#, part.child()),
                );
            }
            if let Identifier { name } = function.as_ref()
                && let [arg] = args.as_slice()
                && matches!(name.as_str(), "floor" | "ceiling")
            {
                let part = expression(arg);
                let (size, l, r) = if name == "floor" {
                    ("floor", "⌊", "⌋")
                } else {
                    ("ceil", "⌈", "⌉")
                };
                return Part::atom(
                    format!(r"\left\l{size} {}\right\r{size}", part.tex),
                    format!("<mrow><mo>{l}</mo>{}<mo>{r}</mo></mrow>", part.xml),
                );
            }
            let f = expression(function);
            let (tex, xml) = sequence(args);
            Part::row(
                format!("{}({tex})", f.tex),
                format!("{}<mo>&#x2061;</mo><mo>(</mo>{xml}<mo>)</mo>", f.child()),
            )
        }
        Binomial { n, k } => {
            let a = expression(n);
            let b = expression(k);
            Part::atom(
                format!(r"\binom{{{}}}{{{}}}", a.tex, b.tex),
                format!(
                    r#"<mrow><mo>(</mo><mfrac linethickness="0">{}{}</mfrac><mo>)</mo></mrow>"#,
                    a.child(),
                    b.child()
                ),
            )
        }
        Collection { kind, items } => {
            let (tex, xml) = sequence(items);
            let (lt, rt, l, r) = match kind {
                CollectionKind::Set => (r"\{", r"\}", "{", "}"),
                CollectionKind::Vector => (r"\langle ", r"\rangle", "⟨", "⟩"),
                CollectionKind::Tuple => ("(", ")", "(", ")"),
                CollectionKind::Interval => ("[", "]", "[", "]"),
            };
            Part::atom(
                format!("{lt}{tex}{rt}"),
                format!("<mrow><mo>{l}</mo>{xml}<mo>{r}</mo></mrow>"),
            )
        }
        Matrix { style, rows } => matrix(*style, rows),
        Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => large(
            op,
            lower.as_deref(),
            upper.as_deref(),
            body.as_deref(),
            differentials,
        ),
        Derivative {
            partial,
            variables,
            arg,
        } => derivative(*partial, variables, arg.as_deref()),
        Quantifier { op, binding, body } => {
            let binder = expression(binding);
            let (symbol, bang) = if op == "∃!" {
                ("∃", "!")
            } else {
                (op.as_str(), "")
            };
            let mut tex = format!("{}{bang}{{{}}}", symbols::tex(symbol), binder.tex);
            let mut xml = format!(
                "<mo>{symbol}</mo>{}<mrow>{}</mrow>",
                if bang.is_empty() { "" } else { "<mo>!</mo>" },
                binder.xml
            );
            if let Some(b) = body {
                let b = expression(b);
                tex.push_str(&format!(":{{{}}}", b.tex));
                xml.push_str(&format!("<mo>:</mo><mrow>{}</mrow>", b.xml));
            }
            Part::atom(tex, format!("<mrow>{xml}</mrow>"))
        }
    }
}

fn sequence(items: &[Expr]) -> (String, String) {
    let parts = items
        .iter()
        .map(|e| expression_in(e, true))
        .collect::<Vec<_>>();
    (
        parts
            .iter()
            .map(|p| p.tex.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        parts
            .iter()
            .map(|p| p.xml.as_str())
            .collect::<Vec<_>>()
            .join("<mo>,</mo>"),
    )
}

fn matrix(style: MatrixStyle, rows: &[Vec<Expr>]) -> Part {
    let name = style.name();
    let (l, r) = style.fences();
    let fence = |s: &str| {
        if s.is_empty() {
            String::new()
        } else {
            format!(r#"<mo fence="true" stretchy="true">{s}</mo>"#)
        }
    };
    let mut tex = vec![];
    let attr = if style == MatrixStyle::Aligned {
        r#" columnalign="right""#
    } else {
        ""
    };
    let mut xml = format!("{}<mtable{attr}>", fence(l));
    for row in rows {
        let parts = row
            .iter()
            .map(|e| expression_in(e, true))
            .collect::<Vec<_>>();
        tex.push(
            parts
                .iter()
                .map(|p| p.tex.as_str())
                .collect::<Vec<_>>()
                .join("&"),
        );
        xml.push_str("<mtr>");
        for p in parts {
            xml.push_str(&format!("<mtd>{}</mtd>", p.xml));
        }
        xml.push_str("</mtr>");
    }
    xml.push_str(&format!("</mtable>{}", fence(r)));
    Part::atom(
        format!(r"\begin{{{name}}}{}\end{{{name}}}", tex.join(r"\\")),
        if l.is_empty() {
            xml
        } else {
            format!("<mrow>{xml}</mrow>")
        },
    )
}

// Keep a second script separate in TeX. MathML already has an explicit
// base slot. A limit's trailing braces would otherwise absorb the script.
fn script_base(base: &Expr, list: bool, mark: &str) -> Part {
    let mut part = expression_in(base, list);
    let upper = !matches!(mark, "_" | "!" | "!!");
    let wrap = match base {
        Expr::Large { .. } => true,
        Expr::Postfix { op, .. } => {
            upper && matches!(op.as_str(), "′" | "″" | "‴" | "⁗" | "°" | "⁺" | "⁻")
        }
        Expr::Binary { op, .. } => upper && op == "^",
        Expr::Subscript { .. } => mark == "_",
        _ => false,
    };
    if wrap {
        part.tex = format!(r"\mathord{{{}}}", part.tex);
    }
    part
}

fn large(
    op: &str,
    lower: Option<&Expr>,
    upper: Option<&Expr>,
    body: Option<&Expr>,
    diffs: &[String],
) -> Part {
    let mut tex = symbols::tex(op);
    let start = if op == "lim" {
        "<mi>lim</mi>".into()
    } else {
        format!("<mo>{op}</mo>")
    };
    let mut tag = String::new();
    let mut args = String::new();
    for (script, mark, sub, under) in [(lower, "_", "sub", "under"), (upper, "^", "sup", "over")] {
        if let Some(value) = script {
            let p = expression(value);
            tag.push_str(if symbols::integral(op) { sub } else { under });
            tex.push_str(&format!("{mark}{{{}}}", p.tex));
            args.push_str(&p.child());
        }
    }
    let mut xml = if tag.is_empty() {
        start
    } else {
        format!("<m{tag}>{start}{args}</m{tag}>")
    };
    if let Some(body) = body {
        let p = expression(body);
        tex.push_str(&format!("{{{}}}", p.tex));
        xml.push_str(&format!("<mrow>{}</mrow>", p.xml));
    }
    for d in diffs {
        let p = Part::id(d);
        tex.push_str(&format!(r"\,\mathrm{{d}}{}", p.tex));
        xml.push_str(&format!("<mo>ⅆ</mo>{}", p.xml));
    }
    Part::atom(tex, format!("<mrow>{xml}</mrow>"))
}

fn derivative(partial: bool, variables: &[String], arg: Option<&Expr>) -> Part {
    let d = if partial {
        Part::atom(r"\partial", "<mo>∂</mo>".into())
    } else {
        Part::atom(r"\mathrm{d}", "<mi mathvariant=\"normal\">d</mi>".into())
    };
    let mut top = if variables.len() == 1 {
        Part::atom(d.tex.clone(), d.xml.clone())
    } else {
        let n = variables.len();
        Part::atom(
            format!("{}^{{{n}}}", d.tex),
            format!("<msup>{}<mn>{n}</mn></msup>", d.xml),
        )
    };
    let composite = matches!(arg, Some(Expr::Binary { op, .. }) if op != "^");
    if let Some(arg) = arg
        && !composite
    {
        let p = expression(arg);
        top = Part::row(
            format!("{} {}", top.tex, p.tex),
            format!("{}{}", top.xml, p.xml),
        );
    }
    let mut tex = vec![];
    let mut xml = String::new();
    for run in variables.chunk_by(|a, b| a == b) {
        let mut v = Part::id(&run[0]);
        if run.len() > 1 {
            v = v.binary("^", Part::number(&run.len().to_string()));
        }
        tex.push(format!("{} {}", d.tex, v.tex));
        xml.push_str(&format!("{}{}", d.xml, v.xml));
    }
    let op = Part::fraction(top, Part::row(tex.join(r"\,"), xml));
    if let Some(arg) = arg
        && composite
    {
        let body = expression(arg);
        Part::row(
            format!(r"{}\left({}\right)", op.tex, body.tex),
            format!("{}<mo>(</mo>{}<mo>)</mo>", op.xml, body.xml),
        )
    } else {
        op
    }
}

pub(super) fn presentation_child(e: &Expr) -> String {
    expression(e).child()
}

pub(super) fn for_tree(e: &Expr, strict: bool) -> Notation {
    expression(e).finish(unicode::render(e), mathml::content::export(e, strict))
}

pub(crate) fn for_answer(kind: Kind, a: &Answer, strict: bool) -> Res<Option<Notation>> {
    use Kind::*;
    let bad = || Fault::format(crate::tr().notation_error());
    let value = a.value.as_str();
    let part = match kind {
        Expression => expression(a.ast.as_ref().ok_or_else(bad)?),
        Integer | Decimal => Part::number(value),
        Identifier => Part::id(value),
        Fraction | MixedFraction => {
            let (sign, body) = number::split_sign(value);
            let (whole, f) = body
                .split_once(' ')
                .map_or((None, body), |(w, f)| (Some(w), f));
            let (a, b) = f.split_once('/').ok_or_else(bad)?;
            let f = Part::fraction(Part::number(a), Part::number(b));
            if let Some(w) = whole {
                Part::row(format!(r"{w}\,{}", f.tex), format!("<mn>{w}</mn>{}", f.xml))
            } else {
                f
            }
            .signed(sign)
        }
        Percent => {
            let a = Part::number(value.strip_suffix('%').ok_or_else(bad)?);
            Part::row(format!(r"{}\%", a.tex), format!("{}<mo>%</mo>", a.xml))
        }
        Ratio => {
            let (a, b) = value.split_once(':').ok_or_else(bad)?;
            Part::number(a).binary(":", Part::number(b))
        }
        Power | Scientific => {
            let (base, e) = value.split_once(['^', 'e']).ok_or_else(bad)?;
            let power = Part::number("10").binary("^", Part::number(e));
            if kind == Power {
                power
            } else {
                Part::number(base).binary("*", power)
            }
        }
        _ => return Ok(None),
    };
    let unicode = match kind {
        Expression => unicode::render(a.ast.as_ref().ok_or_else(bad)?),
        Power | Scientific => {
            let (base, e) = value.split_once(['^', 'e']).ok_or_else(bad)?;
            let exp = unicode::superscript(e).ok_or_else(bad)?;
            if kind == Power {
                format!("10{exp}")
            } else {
                format!("{}×10{exp}", base.replace('-', "−"))
            }
        }
        _ => value.replace('-', "−").replace('/', "⁄").replace(':', "∶"),
    };
    let content = if !strict && let Some(source) = &a.content_mathml {
        source.clone()
    } else if let Some(tree) = &a.ast {
        mathml::content::export(tree, strict)
    } else {
        mathml::content::typed(kind, value, strict)?
    };
    if strict && content.len() > limits::INPUT_BYTES {
        return Err(Fault::limit("input_bytes"));
    }
    Ok(Some(part.finish(unicode, content)))
}
