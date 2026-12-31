use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MatrixStyle {
    Plain,
    Round,
    Square,
    Curly,
    Determinant,
    Norm,
    System,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CollectionKind {
    Set,
    Vector,
    Tuple,
    Interval,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Expr {
    /// Literal string data. Never interpreted as executable markup.
    Text {
        text: String,
    },
    Number {
        literal: String,
    },
    Identifier {
        name: String,
    },
    Unary {
        op: String,
        arg: Box<Expr>,
    },
    Binary {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Group {
        arg: Box<Expr>,
    },
    Fraction {
        numerator: Box<Expr>,
        denominator: Box<Expr>,
    },
    Root {
        degree: Option<Box<Expr>>,
        radicand: Box<Expr>,
    },
    Call {
        name: String,
        arg: Box<Expr>,
    },
    Symbol {
        symbol: String,
    },
    Subscript {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Postfix {
        op: String,
        arg: Box<Expr>,
    },
    Apply {
        function: Box<Expr>,
        args: Vec<Expr>,
    },
    Binomial {
        n: Box<Expr>,
        k: Box<Expr>,
    },
    /// Variables in differentiation order. Repetitions denote higher orders.
    Derivative {
        partial: bool,
        variables: Vec<String>,
        arg: Option<Box<Expr>>,
    },
    Large {
        op: String,
        lower: Option<Box<Expr>>,
        upper: Option<Box<Expr>>,
        body: Option<Box<Expr>>,
        differentials: Vec<String>,
    },
    Quantifier {
        op: String,
        binding: Box<Expr>,
        body: Option<Box<Expr>>,
    },
    Collection {
        kind: CollectionKind,
        items: Vec<Expr>,
    },
    Matrix {
        style: MatrixStyle,
        rows: Vec<Vec<Expr>>,
    },
}
use crate::{
    engine::{Answer, Fault, Job, Res},
    number::Number,
    numeric::decimal,
    words::{self, Gram},
    *,
};

mod differential;
mod eval;
mod lex;
mod literal;
mod macros;
mod mathml;
pub(crate) mod notation;
mod parser;
mod speech;
mod symbols;
#[cfg(feature = "gui")]
pub(crate) use symbols::integral as integral_sign;
pub(crate) mod typed;
mod unicode;
pub(crate) use literal::normalize_math;
pub(crate) use macros::has_declarations;
pub(crate) use mathml::named_references;
pub(crate) use unicode::{math_letter, vulgar_fraction};

impl Expr {
    /// Visit immediate operands in mathematical order.
    fn children(&self, mut visit: impl FnMut(&Self)) {
        use Expr::*;
        match self {
            Identifier { .. } | Number { .. } | Symbol { .. } | Text { .. } => {}
            Group { arg } | Unary { arg, .. } | Postfix { arg, .. } | Call { arg, .. } => {
                visit(arg)
            }
            Binary {
                left: a, right: b, ..
            }
            | Subscript { base: a, index: b }
            | Fraction {
                numerator: a,
                denominator: b,
            }
            | Binomial { n: a, k: b } => {
                visit(a);
                visit(b);
            }
            Root { degree, radicand } => {
                if let Some(d) = degree {
                    visit(d);
                }
                visit(radicand);
            }
            Apply { function, args } => {
                visit(function);
                args.iter().for_each(visit);
            }
            Collection { items, .. } => items.iter().for_each(visit),
            Matrix { rows, .. } => rows.iter().flatten().for_each(visit),
            Large {
                lower, upper, body, ..
            } => {
                for v in [lower, upper, body].into_iter().flatten() {
                    visit(v)
                }
            }
            Quantifier { binding, body, .. } => {
                visit(binding);
                if let Some(b) = body {
                    visit(b);
                }
            }
            Derivative { arg, .. } => {
                if let Some(a) = arg {
                    visit(a);
                }
            }
        }
    }
}

impl Syntax {
    /// Determine the input grammar when no explicit syntax was requested.
    pub fn detect(kind: Kind, input: &str) -> Self {
        let input = input.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if !kind.supports_notation() {
            Self::Text
        } else if input.starts_with('<') && !matches!(input.trim_end(), "<" | "<=") {
            if mathml::content::detect(input) {
                Self::ContentMathml
            } else {
                Self::Mathml
            }
        } else if kind == Kind::Expression
            && (!input.is_ascii() || input.contains('`'))
            && !input.contains(['\\', '$'])
        {
            Self::Unicode
        } else if kind == Kind::Expression || input.contains(['\\', '$', '{', '}']) {
            Self::Latex
        } else {
            Self::Text
        }
    }
}

pub(crate) fn product_sign<'a>(op: &'a str, left: &Expr, right: &Expr) -> &'a str {
    // Both names can have vector bindings. Keep the product distinct from
    // an explicit scalar product (·) or vector product (×) on re-import.
    if op == "*"
        && (parser::named_product(left, right) || parser::vector(left) || parser::vector(right))
    {
        "∗"
    } else {
        op
    }
}

/// Without the space, the lexer reads the last factorial and the equals
/// sign as a single inequality (e.g. "3! =6" versus "3!=6").
fn infix_text(lhs: &str, op: &str, rhs: &str) -> String {
    let gap = if op == "=" && lhs.ends_with('!') {
        " "
    } else {
        ""
    };
    format!("{lhs}{gap}{op}{rhs}")
}

fn canonical(expr: &Expr) -> String {
    match expr {
        Expr::Number { literal } => literal.clone(),
        Expr::Identifier { .. } => unicode::render(expr),
        Expr::Group { arg } => format!("({})", canonical(arg)),
        Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-") => {
            format!("{op}{}", canonical(arg))
        }
        Expr::Binary { op, left, right } => {
            let a = canonical(left);
            let b = canonical(right);
            if op == "^"
                && matches!(
                    **right,
                    Expr::Binary { .. }
                        | Expr::Subscript { .. }
                        | Expr::Postfix { .. }
                        | Expr::Apply { .. }
                )
            {
                // Braces scope the exponent without inventing spoken parentheses.
                format!("{a}^{{{b}}}")
            } else {
                infix_text(&a, op, &b)
            }
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => {
            // A stacked fraction and a parenthesized division have distinct
            // readings. Keep them distinct on re-import, including 1,20.
            format!("frac({};{})", canonical(numerator), canonical(denominator))
        }
        Expr::Root { degree, radicand } => {
            if let Some(d) = degree {
                let degree = canonical(d);
                let sep = if degree.contains(',') { ';' } else { ',' };
                format!("root({degree}{sep}{})", canonical(radicand))
            } else {
                format!("sqrt({})", canonical(radicand))
            }
        }
        Expr::Call { name, arg } => format!("{name}({})", canonical(arg)),
        Expr::Subscript { base, index }
            if !matches!(**base, Expr::Subscript { .. })
                && matches!(**index, Expr::Number { .. } | Expr::Identifier { .. }) =>
        {
            let a = canonical(base);
            let i = canonical(index);
            // Text output is also displayed on reverse conversion. Use
            // lower glyphs when the entire index is representable.
            if let Some(lower) = unicode::subscript(&i) {
                format!("{a}{lower}")
            } else if i.contains(',') {
                // A comma inside braces would otherwise start a second index.
                unicode::render(expr)
            } else if matches!(&**base, Expr::Identifier { name } if name.is_ascii() && name.len() > 1)
            {
                format!("{a}_{{{i}}}")
            } else {
                format!("{a}_{i}")
            }
        }
        _ => unicode::render(expr),
    }
}

pub(crate) fn subscript_char(c: char) -> bool {
    symbols::SUBSCRIPTS.contains(c)
}

#[cfg(feature = "gui")]
pub(crate) fn index_spelling(input: &str) -> bool {
    let s = input.trim();
    let Some((head, index)) = s.split_once('_') else {
        return false;
    };
    !head.is_empty()
        && !head.ends_with('\\')
        && !index.is_empty()
        && (lex::script_start(s).is_some()
            || head.trim_end().chars().count() == 1
            || index.trim_start().starts_with('{'))
}

pub(crate) fn inline_reading(job: &Job, s: &str) -> Res<String> {
    let mut math = job.inline_math();
    let ast = parser::parse(&mut math, &normalize_math(s))?;
    speech::fragment(&math, &ast)
}

pub(crate) fn convert(job: &mut Job, s: &str) -> Res<Answer> {
    let mut content = None;
    let ast = if job.reverse {
        speech::read(job, s)?
    } else if job.syntax.xml()
        && let Some((tree, xml)) = mathml::decode(job, s)?
    {
        content = Some(xml);
        tree
    } else {
        parser::parse(job, s)?
    };
    let mut a = if job.form == Form::Evaluate {
        eval::evaluate(job, &ast)?
    } else if job.reverse {
        let value = canonical(&ast);
        if value.len() > limits::FORMULA_BYTES {
            return Err(Fault::limit("formula_bytes"));
        }
        Answer::value(value)
    } else if job.form.notation().is_some() {
        Answer::value(canonical(&ast))
    } else {
        Answer::new(canonical(&ast), speech::say(job, &ast)?)
    };
    if content.is_some() {
        a.rule("math.content_mathml");
    } else if job.reverse {
        a.rule("math.spoken");
    }
    if job.form == Form::Evaluate {
        a.rule("math.evaluate");
    } else if !job.reverse && content.is_none() {
        a.rule(match job.syntax {
            Syntax::Latex => "math.latex",
            Syntax::Mathml | Syntax::ContentMathml => "math.mathml",
            Syntax::Unicode => "math.unicode",
            Syntax::Text => "math.text",
        });
    }
    if job.syntax == Syntax::Latex
        && !job.reverse
        && (job.opt("macros").is_some() || has_declarations(s))
    {
        a.rule("math.latex_macros");
    }
    if job.mode == Mode::Source {
        a.content_mathml = content;
    }
    a.ast = Some(ast);
    Ok(a)
}
