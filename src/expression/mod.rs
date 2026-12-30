use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Expr {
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
}
use crate::{
    engine::{Answer, Fault, Job, Res},
    number::Number,
    numeric::decimal,
    words::{self, Gram},
    *,
};

mod eval;
mod lex;
mod mathml;
pub(crate) mod notation;
mod parser;
mod speech;
pub(crate) mod typed;

impl Syntax {
    /// Determine the input grammar when no explicit syntax was requested.
    pub fn detect(kind: Kind, input: &str) -> Self {
        let input = input.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if !kind.supports_notation() {
            Self::Text
        } else if input.starts_with('<') {
            Self::Mathml
        } else if kind == Kind::Expression || input.contains(['\\', '$', '{', '}']) {
            Self::Latex
        } else {
            Self::Text
        }
    }
}

fn canonical(expr: &Expr) -> String {
    match expr {
        Expr::Number { literal } => literal.replace(',', "."),
        Expr::Identifier { name } => name.clone(),
        Expr::Group { arg } => format!("({})", canonical(arg)),
        Expr::Unary { op, arg } => format!("{op}{}", canonical(arg)),
        Expr::Binary { op, left, right } => {
            let a = canonical(left);
            let b = canonical(right);
            if op == "^" && matches!(**right, Expr::Binary { .. }) {
                format!("{a}^({b})")
            } else {
                format!("{a}{op}{b}")
            }
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => format!("(({})/({}))", canonical(numerator), canonical(denominator)),
        Expr::Root { degree, radicand } => {
            if let Some(d) = degree {
                format!("root({},{})", canonical(d), canonical(radicand))
            } else {
                format!("sqrt({})", canonical(radicand))
            }
        }
        Expr::Call { name, arg } => format!("{name}({})", canonical(arg)),
    }
}

pub(crate) fn convert(job: &mut Job, s: &str) -> Res<Answer> {
    let ast = if job.reverse {
        speech::read(job, s)?
    } else {
        parser::parse(job, s)?
    };
    let mut a = if job.form == Form::Evaluate {
        Answer::value(eval::evaluate(job, &ast)?)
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
    a.rule(if job.form == Form::Evaluate {
        "math.rational"
    } else if job.reverse {
        "math.spoken"
    } else {
        match job.syntax {
            Syntax::Latex => "math.latex",
            Syntax::Mathml => "math.mathml",
            Syntax::Text => "math.text",
        }
    });
    a.ast = Some(ast);
    Ok(a)
}
