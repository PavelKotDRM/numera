use super::*;
mod forward;
mod repetitions;
mod reverse;
mod russian;
mod vocabulary;
use crate::measure::angle;
pub(super) use forward::{fragment, say, short_answer};

fn degree_literal(job: &Job, expr: &Expr) -> Res<Option<Number>> {
    let (sign, expr) = match expr {
        Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-") => (op.as_str(), arg.as_ref()),
        _ => ("", expr),
    };
    if let Expr::Postfix { arg, op } = expr
        && op == "°"
        && let Expr::Number { literal } = arg.as_ref()
    {
        let mut n = Number::parse(literal, job.lang, job.mode, false)?;
        n.sign = match sign {
            "-" => "-",
            "+" => "+",
            _ => "",
        };
        return Ok(Some(n));
    }
    Ok(None)
}

fn term(l: Locale, key: &str) -> Res<&'static str> {
    l.pack()
        .math
        .terms
        .iter()
        .find(|(k, _)| *k == key)
        .map(|p| p.1)
        .ok_or_else(|| Fault::unsupported(crate::tr().unknown_op()))
}

// A digit followed by a count of primes needs an audible boundary,
// otherwise 2″ starts with «два два» and 3‴ with «三三».
fn numeric_prime(l: Locale, key: &str) -> Option<&'static str> {
    Some(match (l, key) {
        (Locale::Ru, "′") => "со штрихом",
        (Locale::Ru, "″") => "с двумя штрихами",
        (Locale::Ru, "‴") => "с тремя штрихами",
        (Locale::Ru, "⁗") => "с четырьмя штрихами",
        (Locale::Zh, "′") => "带一撇",
        (Locale::Zh, "″") => "带两撇",
        (Locale::Zh, "‴") => "带三撇",
        (Locale::Zh, "⁗") => "带四撇",
        _ => return None,
    })
}

fn named_term(l: Locale, name: &str) -> Option<&'static str> {
    l.pack()
        .math
        .terms
        .iter()
        .find_map(|(k, phrase)| (k.strip_prefix("fn/") == Some(name)).then_some(*phrase))
}

// An operator as an object is distinct from an application. Reuse its
// localized name when speaking it in isolation or as a function argument.
fn operator_name(key: &'static str) -> Option<&'static str> {
    Some(match key {
        "derivative" => "diff",
        "partial" => "partialdiff",
        "det" => "determinant",
        _ => key.strip_prefix("fn/")?,
    })
}

fn named_constant(name: &str) -> bool {
    matches!(
        name,
        "NaN"
            | "eulergamma"
            | "emptyList"
            | "emptyRow"
            | "emptyMultiset"
            | "emptyMatrix"
            | "emptyVector"
            | "emptyPiecewise"
            | "universalSet"
    )
}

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
        _ => return term(l, op),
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
        _ => return term(l, name),
    })
}

fn atoms(job: &Job, s: &str) -> Vec<Expr> {
    let l = job.lang;
    let mut results = Vec::new();
    // Signs are separate syntax nodes, even if a numeric value reader
    // would normalize the signed literal to zero or discard a leading plus.
    let signed = ["+", "-"].iter().any(|op| {
        s.strip_prefix(words::sign(l, op))
            .is_some_and(|tail| tail.starts_with(l.pack().numbers.space))
    });
    if !signed
        && let Ok(n) = decimal::read(l, &words::normalize(l, s), job.mode, false)
        && n.sign.is_empty()
    {
        results.push(Expr::Number {
            literal: n.canonical(),
        });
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

// Commas mark pauses, not operands. Consume them only outside literal data.
// Retain the original case for both literal names and quoted strings.
fn unpunctuate(l: Locale, s: &str) -> Res<String> {
    let mut rest = s
        .trim_start()
        .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '.' | '。' | ',' | '，'));
    let mut text = String::with_capacity(rest.len());
    let mut gap = false;
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() || c == ',' || c == '，' {
            gap |= c.is_whitespace() || l != Locale::Zh;
            rest = &rest[c.len_utf8()..];
            continue;
        }
        if gap && !text.is_empty() {
            text.push(' ');
        }
        gap = false;
        if c == '"' {
            let (_, tail) = literal::quoted(rest)?;
            text.push_str(&rest[..rest.len() - tail.len()]);
            rest = tail;
        } else {
            text.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    Ok(text)
}

pub(super) fn read(job: &mut Job, s: &str) -> Res<Expr> {
    let l = job.lang;
    let mut text = unpunctuate(l, s)?;
    if text.contains('"') {
        return reverse::parse(job, &text);
    }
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
    if !items.is_empty() {
        return unique(items);
    }
    if let Some((sign, n, d)) = crate::numeric::fraction::read_simple(l, &text) {
        let fraction = Expr::Fraction {
            numerator: Box::new(Expr::Number { literal: n }),
            denominator: Box::new(Expr::Number {
                literal: d.to_string(),
            }),
        };
        return Ok(if sign.is_empty() {
            fraction
        } else {
            Expr::Unary {
                op: sign.into(),
                arg: Box::new(fraction),
            }
        });
    }
    reverse::parse(job, &text)
}
