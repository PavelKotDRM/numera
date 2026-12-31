//! Content numerals have XML lexical rules, independent of the UI locale.
use super::*;
use num_bigint::BigUint;

fn signed(sign: &str, value: Expr) -> Expr {
    if sign.is_empty() {
        value
    } else {
        unary(sign, value)
    }
}

pub(super) fn radix(job: &Job, text: &str, base: u32, integer: bool) -> Res<Expr> {
    if !(2..=36).contains(&base) {
        return Err(invalid());
    }
    let (sign, body) = number::split_sign(text);
    let (int, tail) = body.split_once('.').unwrap_or((body, ""));
    let len = int.len() + tail.len();
    if len == 0
        || integer && body.contains('.')
        || !int.chars().chain(tail.chars()).all(|c| c.is_digit(base))
    {
        return Err(invalid());
    }
    if len > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    if base == 10 {
        let mut value = if int.is_empty() {
            "0".into()
        } else {
            int.to_string()
        };
        if !tail.is_empty() {
            value.push('.');
            value.push_str(tail)
        }
        let Token::Number(v) = lex::literal(job, &value)? else {
            return Err(invalid());
        };
        return Ok(signed(sign, num(v)));
    }
    let digits = BigUint::parse_bytes(format!("{int}{tail}").as_bytes(), base)
        .ok_or_else(invalid)?
        .to_string();
    number::unsigned(&digits)?;
    let value = if tail.is_empty() {
        num(digits)
    } else {
        let denom = BigUint::from(base).pow(tail.len() as u32).to_string();
        number::unsigned(&denom)?;
        Expr::Fraction {
            numerator: Box::new(num(digits)),
            denominator: Box::new(num(denom)),
        }
    };
    Ok(signed(sign, value))
}

impl<'a, 'b> Decoder<'_, 'a, 'b> {
    pub(super) fn number(&mut self, n: Xml<'a, 'b>) -> Res<Expr> {
        let kind = n.attribute("type").unwrap_or("real");
        let base = n
            .attribute("base")
            .unwrap_or("10")
            .parse::<u32>()
            .map_err(|_| invalid())?;
        if !(2..=36).contains(&base) {
            return Err(invalid());
        }
        let mut parts = vec![];
        let mut part = String::new();
        let mut formatted = vec![];
        for child in n.children() {
            if let Some(t) = token_text(child) {
                part.push_str(t);
            } else if child.is_element() && matches!(tag(child), "mn" | "mo") {
                part.push_str(&leaf(child));
            } else if child.is_element() {
                if tag(child) == "sep" {
                    parts.push(engine::normalize_formula(&part));
                    part.clear();
                } else {
                    formatted.push(child);
                }
            }
        }
        parts.push(engine::normalize_formula(&part));
        if !formatted.is_empty() {
            if parts.len() == 1 && parts[0].is_empty() {
                return self.presentation(&formatted);
            }
            return Err(invalid());
        }
        let [first, rest @ ..] = parts.as_slice() else {
            unreachable!()
        };
        if first.is_empty() {
            return Err(invalid());
        }
        match (kind, rest) {
            ("integer" | "real", []) => {
                let mut value = radix(self.job, first, base, kind == "integer")?;
                // Only restore the spelling of an already validated decimal.
                // In particular a class must never change a value or its base.
                if kind == "real"
                    && base == 10
                    && self.job.mode == Mode::Source
                    && self.job.lang.pack().numbers.comma.is_some()
                    && n.attribute("class")
                        .is_some_and(|s| s.split_ascii_whitespace().any(|v| v == DECIMAL_COMMA))
                {
                    let atom = match &mut value {
                        Expr::Unary { arg, .. } => arg.as_mut(),
                        e => e,
                    };
                    if let Expr::Number { literal } = atom
                        && let Some(i) = literal.find('.')
                    {
                        literal.replace_range(i..i + 1, ",");
                    }
                }
                Ok(value)
            }
            ("double" | "hexdouble", []) if base == 10 => {
                let x = if kind == "hexdouble" {
                    if first.len() != 16 || !first.bytes().all(|c| c.is_ascii_hexdigit()) {
                        return Err(invalid());
                    }
                    f64::from_bits(u64::from_str_radix(first, 16).map_err(|_| invalid())?)
                } else {
                    match first.as_str() {
                        "NaN" => f64::NAN,
                        "INF" => f64::INFINITY,
                        "-INF" => f64::NEG_INFINITY,
                        _ if first.bytes().all(|c| {
                            c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'e' | b'E' | b'.')
                        }) =>
                        {
                            first.parse().map_err(|_| invalid())?
                        }
                        _ => return Err(invalid()),
                    }
                };
                if x.is_nan() {
                    return Ok(id("NaN"));
                }
                if x.is_infinite() {
                    return Ok(signed(
                        if x.is_sign_negative() { "-" } else { "" },
                        symbol("∞"),
                    ));
                }
                let value = radix(self.job, &x.to_string(), 10, false)?;
                Ok(call("float64", vec![value]))
            }
            ("rational", [b]) => {
                let a = radix(self.job, first, base, true)?;
                let b = radix(self.job, b, base, true)?;
                Ok(Expr::Fraction {
                    numerator: Box::new(a),
                    denominator: Box::new(b),
                })
            }
            ("e-notation", [exp]) => {
                let a = radix(self.job, first, base, false)?;
                let b = radix(self.job, exp, 10, true)?;
                Ok(binary("*", a, binary("^", num(base), b)))
            }
            ("complex-cartesian" | "complex-polar", [b]) => {
                let re = radix(self.job, first, base, false)?;
                let im = radix(self.job, b, base, false)?;
                Ok(call(
                    if kind == "complex-polar" {
                        "polar"
                    } else {
                        "complex"
                    },
                    vec![re, im],
                ))
            }
            ("constant", []) => match first.as_str() {
                "true" | "⊤" => Ok(symbol("⊤")),
                "false" | "⊥" => Ok(symbol("⊥")),
                "π" | "pi" => Ok(id("π")),
                "∞" | "infinity" => Ok(symbol("∞")),
                "i" | "ⅈ" | "imaginaryi" => Ok(symbol("ⅈ")),
                "e" | "ⅇ" | "exponentiale" => Ok(id("e")),
                "γ" | "eulergamma" => Ok(id("eulergamma")),
                "NaN" | "notanumber" => Ok(id("NaN")),
                _ => Ok(call("constant", vec![string(first)])),
            },
            (
                "integer" | "real" | "rational" | "complex-cartesian" | "complex-polar"
                | "e-notation" | "double" | "hexdouble" | "constant",
                _,
            ) => Err(invalid()),
            _ => {
                let mut args = vec![string(kind), num(base)];
                args.extend(parts.into_iter().map(string));
                Ok(call("typedNumber", args))
            }
        }
    }
}
