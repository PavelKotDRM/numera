use super::*;

fn operator(l: Locale, op: &str) -> Res<&'static str> {
    let m = &l.pack().math;
    Ok(match op {
        "+" => m.plus,
        "-" => m.minus,
        "*" => m.multiply,
        "/" => m.divide,
        "^" => m.power,
        "=" => m.equals,
        "!=" => m.unequal,
        "≈" => m.approx,
        "<" => m.lt,
        ">" => m.gt,
        "<=" => m.le,
        ">=" => m.ge,
        _ => return Err(Fault::unsupported(crate::tr().unknown_op())),
    })
}

fn function(l: Locale, name: &str) -> Res<&'static str> {
    let m = &l.pack().math;
    Ok(match name {
        "sin" => m.sin,
        "cos" => m.cos,
        "tan" => m.tan,
        "ln" => m.ln,
        "log" => m.log,
        "abs" => m.abs,
        _ => return Err(Fault::unsupported(crate::tr().unknown_fn())),
    })
}

fn group(l: Locale, body: &str) -> String {
    let m = &l.pack().math;
    l.join(&[m.open, body, m.close])
}

// Prefix, infix and suffix are controlled by the active language, as is
// the order of the two operands. No locale test belongs in the AST visitor.
fn phrase(l: Locale, words: [&str; 3], a: &str, b: &str, reverse: bool) -> String {
    let (a, b) = if reverse { (b, a) } else { (a, b) };
    l.join(&[words[0], a, words[1], b, words[2]])
}

fn argument(job: &Job, expr: &Expr) -> Res<String> {
    let s = say(job, expr)?;
    Ok(
        if matches!(expr, Expr::Binary { .. } | Expr::Unary { .. }) {
            group(job.lang, &s)
        } else {
            s
        },
    )
}

pub(super) fn say(job: &Job, expr: &Expr) -> Res<String> {
    job.budget.check()?;
    let l = job.lang;
    let m = &l.pack().math;
    Ok(match expr {
        Expr::Number { literal } => decimal::speak(
            l,
            &Number::parse(literal, l, job.mode, false)?,
            false,
            Gram::default(),
        )?,
        Expr::Identifier { name } => {
            identifier::say(l, name, job.opt("pronunciation") == Some("literal"))?
        }
        Expr::Group { arg } => group(l, &say(job, arg)?),
        Expr::Unary { op, arg } => l.join(&[words::sign(l, op), &say(job, arg)?]),
        Expr::Binary { op, left, right } => {
            let a = say(job, left)?;
            let b = if op == "^" {
                argument(job, right)?
            } else {
                say(job, right)?
            };
            l.join(&[
                a.as_str(),
                operator(l, op)?,
                &b,
                if op == "^" { m.power_end } else { "" },
            ])
        }
        Expr::Call { name, arg } => l.join(&[function(l, name)?, &argument(job, arg)?]),
        Expr::Root { degree, radicand } => {
            let x = argument(job, radicand)?;
            if let Some(degree) = degree {
                phrase(l, m.root, &argument(job, degree)?, &x, m.radicand_first)
            } else {
                l.join(&[m.sqrt, &x])
            }
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => phrase(
            l,
            m.fraction,
            &say(job, numerator)?,
            &say(job, denominator)?,
            m.denominator_first,
        ),
    })
}

fn atoms(job: &Job, s: &str) -> Vec<Expr> {
    let l = job.lang;
    let mut results = Vec::new();
    if let Ok(literal) = words::parse_card(l, &words::normalize(l, s), Some(Gram::default())) {
        let literal = if job.mode == Mode::Value {
            crate::number::unpad(&literal).to_owned()
        } else {
            literal
        };
        results.push(Expr::Number { literal });
    }
    if let Ok(name) = identifier::read(l, s, job.opt("pronunciation") == Some("literal"))
        && !lex::reserved(&name)
    {
        results.push(Expr::Identifier { name });
    }
    results
}

fn unique(mut items: Vec<Expr>) -> Res<Expr> {
    if items.len() > 1 {
        let candidates = items
            .iter()
            .map(|x| Candidate {
                value: canonical(x),
                context: Context::new(),
                reason: match x {
                    Expr::Number { .. } => crate::tr().number_candidate().into(),
                    Expr::Identifier { .. } => crate::tr().name_candidate().into(),
                    Expr::Binary { left, right, .. } => {
                        crate::tr().pair_candidate(kind_name(left), kind_name(right))
                    }
                    _ => crate::tr().expr_candidate().into(),
                },
            })
            .collect();
        return Err(Fault::ambiguous(
            crate::tr().operand_ambiguity(),
            candidates,
        ));
    }
    items
        .pop()
        .ok_or_else(|| Fault::unsupported(crate::tr().spoken_subset()))
}

fn kind_name(n: &Expr) -> &'static str {
    if matches!(n, Expr::Number { .. }) {
        crate::tr().number_operand()
    } else {
        crate::tr().name_operand()
    }
}

pub(super) fn read(job: &Job, s: &str) -> Res<Expr> {
    let l = job.lang;
    let mut text = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if job.opt("pronunciation") != Some("literal") {
        text = text.to_lowercase();
    }
    let mut items = atoms(job, &text);
    for op in ["+", "-", "*", "/", "=", "<", ">"] {
        let name = operator(l, op)?;
        let space = l.pack().numbers.space;
        let term = format!("{space}{name}{space}");
        let Some((a, b)) = text.split_once(&term) else {
            continue;
        };
        let right = atoms(job, b.trim());
        for left in atoms(job, a.trim()) {
            for r in &right {
                items.push(Expr::Binary {
                    op: op.into(),
                    left: Box::new(left.clone()),
                    right: Box::new(r.clone()),
                });
            }
        }
    }
    unique(items)
}
