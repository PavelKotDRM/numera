use super::*;
mod reverse;
use crate::measure::angle;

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

fn named_term(l: Locale, name: &str) -> Option<&'static str> {
    l.pack()
        .math
        .terms
        .iter()
        .find_map(|(k, phrase)| (k.strip_prefix("fn/") == Some(name)).then_some(*phrase))
}

// An operator as an object is distinct from an application. Reuse its
// localized name when speaking it in isolation or as a function argument.
fn operator_terms(l: Locale) -> impl Iterator<Item = (&'static str, &'static str)> {
    l.pack().math.terms.iter().filter_map(|&(key, phrase)| {
        let name = match key {
            "derivative" => "diff",
            "partial" => "partialdiff",
            "det" => "determinant",
            _ => key.strip_prefix("fn/")?,
        };
        Some((name, phrase))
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
        if matches!(
            expr,
            Expr::Binary { .. }
                | Expr::Unary { .. }
                | Expr::Apply { .. }
                | Expr::Postfix { .. }
                | Expr::Subscript { .. }
                | Expr::Group { .. }
        ) || job.lang.pack().math.radicand_first
            && matches!(
                expr,
                Expr::Root {
                    degree: Some(_),
                    ..
                }
            )
        {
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
    let word = |key: &str| term(l, key);
    let name = |s: &str| identifier::say(l, s, job.opt("pronunciation") == Some("literal"));
    let sequence = |args: &[Expr]| -> Res<String> {
        let sep = l.join(&["", word("sep")?]);
        let space = l.pack().numbers.space;
        Ok(args
            .iter()
            .map(|a| say(job, a))
            .collect::<Res<Vec<_>>>()?
            .join(&format!("{space}{sep}{space}")))
    };
    Ok(match expr {
        Expr::Text { text } => literal::quote(text),
        Expr::Number { literal } => decimal::speak(
            l,
            &Number::parse(literal, l, job.mode, false)?,
            false,
            Gram::default(),
        )?,
        Expr::Identifier { name }
            if named_constant(name)
                && let Some(s) = named_term(l, name) =>
        {
            s.to_owned()
        }
        Expr::Identifier { name } => {
            identifier::say(l, name, job.opt("pronunciation") == Some("literal"))?
        }
        Expr::Group { arg } => group(l, &say(job, arg)?),
        Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-") => {
            l.join(&[words::sign(l, op), &say(job, arg)?])
        }
        Expr::Unary { op, arg } => l.join(&[
            word(if op == "∇" { "grad" } else { op })?,
            &argument(job, arg)?,
        ]),
        Expr::Binary { op, left, right } => {
            let a = say(job, left)?;
            if l == Locale::Ru
                && matches!(op.as_str(), "=" | "!=" | "≈")
                && let Some(n) = degree_literal(job, right)?
            {
                let c = match left.as_ref() {
                    Expr::Identifier { name } if name.chars().count() == 1 => {
                        name.chars().next().unwrap()
                    }
                    _ => ' ',
                };
                return Ok(l.join(&[
                    &a,
                    &angle::relation(l, op, c, false),
                    &angle::degrees(l, &n, true)?,
                ]));
            }
            let b = if op == "^" {
                argument(job, right)?
            } else {
                say(job, right)?
            };
            l.join(&[
                a.as_str(),
                if op == "⊥" {
                    word("perp")?
                } else if op == "×" && parser::named_product(left, right) {
                    word("cross_mark")?
                } else {
                    operator(l, op)?
                },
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
        Expr::Symbol { symbol } if lex::function(symbol) => function(l, symbol)?.into(),
        Expr::Symbol { symbol } => operator(l, symbol)?.into(),
        Expr::Subscript { base, index } => {
            let label = if matches!(&**base,Expr::Identifier{name} if name=="log") {
                m.log.to_owned()
            } else {
                say(job, base)?
            };
            l.join(&[&label, word("sub")?, &say(job, index)?, word("end_sub")?])
        }
        Expr::Postfix { op, .. }
            if op == "°"
                && let Some(n) = degree_literal(job, expr)? =>
        {
            angle::degrees(l, &n, false)?
        }
        Expr::Postfix { arg, op } => l.join(&[&say(job, arg)?, word(op)?]),
        Expr::Apply { function, args } => {
            if matches!(function.as_ref(),Expr::Identifier{name} if name=="operator")
                && let [Expr::Text { text }] = args.as_slice()
                && let Some((_, label)) = operator_terms(l).find(|&(key, _)| key == text)
            {
                return Ok(l.join(&[word("fn/operator")?, label]));
            }
            let label = match function.as_ref() {
                Expr::Identifier { name } if let Some(phrase) = named_term(l, name) => {
                    phrase.to_owned()
                }
                _ => say(job, function)?,
            };
            l.join(&[&label, m.open, &sequence(args)?, m.close])
        }
        Expr::Binomial { n, k } => l.join(&[
            word("binom")?,
            &say(job, n)?,
            word("choose")?,
            &say(job, k)?,
            word("end_binom")?,
        ]),
        Expr::Derivative {
            partial,
            variables,
            arg,
        } => {
            let mut s = vec![word(if *partial { "partial" } else { "derivative" })?.to_owned()];
            if variables.len() > 1 {
                s.push(word("order")?.into());
                s.push(words::small(l, variables.len() as u32));
            }
            if let Some(b) = arg {
                s.push(word("of")?.into());
                s.push(say(job, b)?);
            }
            for v in variables {
                s.push(word("wrt")?.into());
                s.push(name(v)?);
            }
            s.push(word("end_diff")?.into());
            l.join(&s)
        }
        Expr::Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => {
            let mut s = vec![word(op)?.to_owned()];
            if let Some(lo) = lower {
                s.push(word(if op == "lim" { "at" } else { "lower" })?.into());
                s.push(say(job, lo)?);
            }
            if let Some(hi) = upper {
                s.push(word("upper")?.into());
                s.push(say(job, hi)?);
            }
            if let Some(b) = body {
                s.push(
                    word(if symbols::integral(op) {
                        "integrand"
                    } else {
                        "body"
                    })?
                    .into(),
                );
                s.push(say(job, b)?);
            }
            for v in differentials {
                s.push(word("wrt")?.into());
                s.push(name(v)?);
            }
            if s.len() > 1 {
                s.push(
                    word(match op.as_str() {
                        "∑" => "end_sum",
                        "∏" => "end_prod",
                        "lim" => "end_lim",
                        "⋃" | "⋂" => "end_family",
                        _ => "end_int",
                    })?
                    .into(),
                );
            }
            l.join(&s)
        }
        Expr::Quantifier { op, binding, body } => {
            let mut s = vec![word(op)?.to_owned(), say(job, binding)?];
            if let Some(b) = body {
                s.push(word("such")?.into());
                s.push(say(job, b)?);
            }
            s.push(word("end_q")?.into());
            l.join(&s)
        }
        Expr::Collection { kind, items } => {
            let (start, end) = match kind {
                CollectionKind::Set => ("set", "end_set"),
                CollectionKind::Vector => ("vector", "end_vector"),
                CollectionKind::Tuple => ("tuple", "end_tuple"),
                CollectionKind::Interval => ("interval", "end_interval"),
            };
            l.join(&[word(start)?, &sequence(items)?, word(end)?])
        }
        Expr::Matrix { style, rows } => {
            let system = matches!(style, MatrixStyle::System | MatrixStyle::Aligned);
            let mut s = vec![word(style.name())?.to_owned()];
            for row in rows {
                s.push(word(if system { "equation" } else { "row" })?.into());
                s.push(sequence(row)?);
            }
            s.push(word(if system { "end_cases" } else { "end_table" })?.into());
            l.join(&s)
        }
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

pub(super) fn read(job: &mut Job, s: &str) -> Res<Expr> {
    if s.contains('"') {
        return reverse::parse(job, s.trim());
    }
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
