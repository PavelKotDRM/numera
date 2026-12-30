//! Emit the two formats from the same semantic parts. Only grammar-checked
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

    fn finish(self) -> Notation {
        let mathml = format!(
            r#"<math xmlns="{}">{}</math>"#,
            mathml::NAMESPACE,
            self.child()
        );
        Notation {
            latex: self.tex,
            mathml,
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
        let symbol = if sign == "-" { "−" } else { "+" };
        Self::row(
            format!("{sign}{}", self.tex),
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
        let (tex, xml) = match op {
            "*" => (r"\times ", "×"),
            "-" => ("-", "−"),
            "<" => ("<", "&lt;"),
            ">" => (">", "&gt;"),
            "<=" => (r"\leq ", "≤"),
            ">=" => (r"\geq ", "≥"),
            "!=" => (r"\neq ", "≠"),
            "≈" => (r"\approx ", "≈"),
            _ => (op, op),
        };
        Self::row(
            format!("{}{tex}{}", self.tex, rhs.tex),
            format!("{}<mo>{xml}</mo>{}", self.xml, rhs.xml),
        )
    }
}

fn expression(expr: &Expr) -> Part {
    use Expr::*;
    match expr {
        Number { literal } => Part::number(literal),
        Identifier { name } => Part::id(name),
        Group { arg } => {
            let a = expression(arg);
            Part::row(
                format!("({})", a.tex),
                format!("<mo>(</mo>{}<mo>)</mo>", a.xml),
            )
        }
        Unary { op, arg } => expression(arg).signed(op),
        Binary { op, left, right } => expression(left).binary(op, expression(right)),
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
            let a = expression(arg);
            let cmd = if name == "abs" {
                r"\operatorname{abs}".into()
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
    }
}

pub(crate) fn for_answer(kind: Kind, a: &Answer) -> Res<Option<Notation>> {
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
    Ok(Some(part.finish()))
}
