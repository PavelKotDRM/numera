//! Render computed values using the same typed layout and speech visitors as
//! the source. Never feed an answer's human-readable string back to the lexer.
use super::*;

fn number(value: impl ToString) -> Expr {
    Expr::Number {
        literal: value.to_string(),
    }
}

fn symbol(s: &str) -> Expr {
    Expr::Symbol { symbol: s.into() }
}

fn binary(a: Expr, op: &str, b: Expr) -> Expr {
    Expr::Binary {
        op: op.into(),
        left: Box::new(a),
        right: Box::new(b),
    }
}

fn fraction(a: Expr, b: Expr) -> Expr {
    Expr::Fraction {
        numerator: Box::new(a),
        denominator: Box::new(b),
    }
}

fn signed(e: Expr, negative: bool) -> Expr {
    if negative { symbolic::neg(e) } else { e }
}

fn decimal(n: f64) -> Expr {
    let literal = scalar::decimal(n.abs());
    if let Some((mantissa, exponent)) = literal.split_once('e')
        && let Ok(p) = exponent.parse::<i64>()
    {
        return binary(
            signed(number(mantissa), n < 0.),
            "*",
            binary(number(10), "^", symbolic::num(p)),
        );
    }
    signed(number(literal), n < 0.)
}

// Intermediate calculus trees have implicit grouping. Add visible delimiters
// wherever flattening an operand could change the order of operations.
fn formatted(e: &Expr, precedence: u8) -> Expr {
    use Expr::*;
    let p = symbolic::priority(e);
    let node = match e {
        Binary { op, left, right } if op == "/" => {
            return fraction(formatted(left, 0), formatted(right, 0));
        }
        Binary { op, left, right } if matches!(op.as_str(), "+" | "*") => {
            // Associate scalar sums and products to the left so that a
            // coefficient does not force parentheses around every factor.
            let mut lhs = formatted(left, p);
            let mut tail = right.as_ref();
            while let Binary {
                op: next,
                left,
                right,
            } = tail
                && next == op
            {
                lhs = binary(lhs, op, formatted(left, p + 1));
                tail = right;
            }
            binary(lhs, op, formatted(tail, p + 1))
        }
        Binary { op, left, right } => {
            let lhs = formatted(left, p + u8::from(op == "^"));
            let rhs = formatted(right, if op == "^" { 0 } else { p + 1 });
            binary(lhs, op, rhs)
        }
        Unary { op, arg } => Unary {
            op: op.clone(),
            arg: Box::new(formatted(arg, 3)),
        },
        Call { name, arg } => symbolic::call(name, formatted(arg, 0)),
        Root { degree, radicand } => Root {
            degree: degree.as_deref().map(|d| Box::new(formatted(d, 0))),
            radicand: Box::new(formatted(radicand, 0)),
        },
        Postfix { op, arg } => Postfix {
            op: op.clone(),
            arg: Box::new(formatted(arg, 5)),
        },
        Group { arg } => return formatted(arg, precedence),
        _ => e.clone(),
    };
    if p < precedence {
        Group {
            arg: Box::new(node),
        }
    } else {
        node
    }
}

impl Value {
    pub(super) fn tree(&self) -> Expr {
        use Value::*;
        match self {
            Exact(r) => {
                let n = number(r.n.magnitude());
                let term = if r.d.is_one() {
                    n
                } else {
                    fraction(n, number(&r.d))
                };
                signed(term, r.n.is_negative())
            }
            Real(v) => decimal(*v),
            Truth(v) => symbol(if *v { "⊤" } else { "⊥" }),
            Infinity(s) => signed(symbol("∞"), *s < 0),
            Domain(name) => symbol(name),
            Literal(text) => Expr::Text { text: text.clone() },
            Open(a, b, l, r) => Expr::Apply {
                function: Box::new(symbolic::id(if *l {
                    "closedOpen"
                } else if *r {
                    "openClosed"
                } else {
                    "openInterval"
                })),
                args: vec![a.tree(), b.tree()],
            },
            List(items) if items.is_empty() => symbolic::id("emptyList"),
            List(items) => Expr::Apply {
                function: Box::new(symbolic::id("list")),
                args: items.iter().map(Self::tree).collect(),
            },
            Formula { expr, .. } => formatted(expr, 0),
            Complex(x, y) => {
                if *y == 0. {
                    return decimal(*x);
                }
                let imaginary = binary(decimal(y.abs()), "*", symbol("ⅈ"));
                if *x == 0. {
                    return binary(decimal(*y), "*", symbol("ⅈ"));
                }
                binary(decimal(*x), if *y < 0. { "-" } else { "+" }, imaginary)
            }
            Interval(a, b) => Expr::Collection {
                kind: CollectionKind::Interval,
                items: vec![a.tree(), b.tree()],
            },
            Vector(v) | Set(v) => Expr::Collection {
                kind: if matches!(self, Set(_)) {
                    CollectionKind::Set
                } else {
                    CollectionKind::Vector
                },
                items: v.iter().map(Self::tree).collect(),
            },
            Matrix(rows) => Expr::Matrix {
                style: MatrixStyle::Square,
                rows: rows
                    .iter()
                    .map(|row| row.iter().map(Self::tree).collect())
                    .collect(),
            },
            Solution(vars) => Expr::Matrix {
                style: MatrixStyle::System,
                rows: vars
                    .iter()
                    .map(|(x, v)| vec![binary(symbolic::id(x), "=", v.tree())])
                    .collect(),
            },
        }
    }

    pub(super) fn presentation(&self, job: &Job) -> Option<Evaluation> {
        let ast = self.tree();
        let (nodes, depth) = symbolic::size(&ast);
        if nodes > limits::NODES || depth > limits::DEPTH {
            return None;
        }
        let notation = notation::for_tree(&ast, job.opt("content_profile") == Some("strict"));
        if notation.mathml.len() > limits::INPUT_BYTES
            || notation.content_mathml.len() > limits::INPUT_BYTES
            || notation.latex.len() > limits::FORMULA_BYTES
            || notation.unicode.len() > limits::FORMULA_BYTES
        {
            return None;
        }
        // Large integers can still have exact notation when the selected
        // language runs out of scale names.
        let short = match self {
            Self::Exact(r) if !r.d.is_one() => crate::numeric::fraction::short_reading(
                job.lang,
                &r.n.magnitude().to_string(),
                &r.d.to_string(),
                r.n.is_negative(),
            ),
            _ => None,
        };
        let words = short
            .map(|s| speech::short_answer(job, &s))
            .or_else(|| speech::say(job, &ast).ok())
            .filter(|s| s.len() <= limits::INPUT_BYTES);
        Some(Evaluation {
            approximate: self.approximate(),
            ast,
            notation,
            words,
        })
    }
}
