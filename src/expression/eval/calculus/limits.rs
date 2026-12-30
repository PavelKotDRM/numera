use super::*;

pub(super) fn fraction(e: &Expr) -> Option<(&Expr, &Expr)> {
    match strip(e) {
        Expr::Binary { op, left, right } if op == "/" => Some((left, right)),
        Expr::Fraction {
            numerator,
            denominator,
        } => Some((numerator, denominator)),
        _ => None,
    }
}

impl Engine<'_> {
    pub(in crate::expression::eval) fn limit(&mut self, lower: &Expr, body: &Expr) -> Res<Value> {
        let Expr::Binary { op, left, right } = strip(lower) else {
            return Err(bounds());
        };
        let Expr::Identifier { name } = left.as_ref() else {
            return Err(bounds());
        };
        if op != "→" {
            return Err(bounds());
        }
        let (target, side) = match right.as_ref() {
            Expr::Postfix { op, arg } if matches!(op.as_str(), "⁺" | "⁻") => {
                (arg.as_ref(), if op == "⁺" { 1 } else { -1 })
            }
            arg => (arg, 0),
        };
        let point = self.eval(target)?;
        let expr = self.expand(body, std::slice::from_ref(name))?;
        self.limit_at(&expr, name, &point, side, 0)
    }

    pub(super) fn limit_at(
        &mut self,
        e: &Expr,
        x: &str,
        p: &Value,
        side: i8,
        round: usize,
    ) -> Res<Value> {
        self.step()?;
        if round > budget::DEPTH {
            return Err(convergence());
        }
        let e = strip(e);
        if !depends(e, x) {
            return self.eval(e);
        }
        if let Infinity(sign) = p {
            if let Some((a, b)) = fraction(e) {
                let u = self.polynomial(a, x);
                let v = self.polynomial(b, x);
                if let (Ok(u), Ok(v)) = (u, v) {
                    let coeff = u
                        .last()
                        .unwrap()
                        .clone()
                        .binary("/", v.last().unwrap().clone())?;
                    if coeff.zero() || u.len() < v.len() {
                        return Ok(Value::int(0));
                    }
                    if u.len() == v.len() {
                        return Ok(coeff);
                    }
                    let s = if (u.len() - v.len()) % 2 == 1 {
                        *sign
                    } else {
                        1
                    };
                    return Ok(Infinity(s * coeff.float()?.signum() as i8));
                }
                if matches!(strip(a),Expr::Call{name,..} if matches!(name.as_str(),"sin"|"cos"))
                    && let Ok(v) = self.polynomial(b, x)
                    && v.len() > 1
                {
                    return Ok(Value::int(0));
                }
            } else if let Ok(poly) = self.polynomial(e, x) {
                if poly.len() == 1 {
                    return Ok(poly[0].clone());
                }
                let s = if poly.len() % 2 == 0 { *sign } else { 1 };
                return Ok(Infinity(s * poly.last().unwrap().float()?.signum() as i8));
            }
        }
        if let Some((a, b)) = fraction(e) {
            let va = self.limit_at(a, x, p, side, round + 1)?;
            let vb = self.limit_at(b, x, p, side, round + 1)?;
            if va.zero() && vb.zero() || matches!((&va, &vb), (Infinity(_), Infinity(_))) {
                let da = self.derive(a, x)?;
                let db = self.derive(b, x)?;
                if integer(&db) == Some(0) {
                    return Err(convergence());
                }
                let numerator = if matches!(strip(a),Expr::Call{name,..} if name=="abs") {
                    if side == 0 {
                        return Err(convergence());
                    }
                    let Expr::Call { arg, .. } = strip(a) else {
                        unreachable!()
                    };
                    let derivative = self.derive(arg, x)?;
                    let slope = self.at(&derivative, x, p.clone())?;
                    if slope.zero() {
                        return Err(convergence());
                    }
                    binary(num(i64::from(side)), "*", symbolic::call("abs", derivative))?
                } else {
                    da
                };
                let q = binary(numerator, "/", db)?;
                return self.limit_at(&q, x, p, side, round + 1);
            }
            if vb.zero() {
                let mut d = b.clone();
                for k in 1..=budget::EXPONENT {
                    d = self.derive(&d, x)?;
                    if integer(&d) == Some(0) {
                        return Err(domain());
                    }
                    let v = self.at(&d, x, p.clone())?;
                    if !v.zero() {
                        let direction = if k % 2 == 0 {
                            1
                        } else if side != 0 {
                            side
                        } else {
                            return Err(convergence());
                        };
                        return Ok(Infinity(
                            direction * (v.float()? * va.float()?).signum() as i8,
                        ));
                    }
                }
                return Err(convergence());
            }
            return va.binary("/", vb);
        }
        match e {
            Expr::Binary { op, left, right } if op == "^" => {
                let base = self.limit_at(left, x, p, side, round + 1)?;
                let power = self.limit_at(right, x, p, side, round + 1)?;
                if base == Value::int(1) && matches!(power, Infinity(_)) {
                    let v = binary((**left).clone(), "-", num(1))?;
                    let product = if let Some((a, b)) = fraction(strip(left)) {
                        binary(
                            binary(binary(a.clone(), "-", b.clone())?, "*", (**right).clone())?,
                            "/",
                            b.clone(),
                        )?
                    } else if let Expr::Binary {
                        op,
                        left: a,
                        right: b,
                    } = strip(left)
                        && matches!(op.as_str(), "+" | "-")
                        && integer(a) == Some(1)
                        && let Some((n, d)) = fraction(b)
                    {
                        let n = if op == "-" {
                            symbolic::neg(n.clone())
                        } else {
                            n.clone()
                        };
                        binary(binary(n, "*", (**right).clone())?, "/", d.clone())?
                    } else {
                        binary(v, "*", (**right).clone())?
                    };
                    let t = self.limit_at(&product, x, p, side, round + 1)?;
                    return Value::real(t.float()?.exp());
                }
                if base.zero()
                    && power.float()? < 0.
                    && let Ok(n) = power.integer()
                {
                    let positive = binary(
                        (**left).clone(),
                        "^",
                        num(n.checked_neg().ok_or_else(domain)?),
                    )?;
                    return self.limit_at(&binary(num(1), "/", positive)?, x, p, side, round + 1);
                }
                base.binary("^", power)
            }
            Expr::Binary { op, left, right } => {
                if op == "*" {
                    // A vanishing factor bounds the product even when a
                    // sine or cosine of a rational function oscillates.
                    for (factor, wave) in [(left, right), (right, left)] {
                        if let Expr::Call { name, arg } = strip(wave)
                            && matches!(name.as_str(), "sin" | "cos")
                            && let Some((u, v)) = fraction(arg)
                            && self.polynomial(u, x).is_ok()
                            && self
                                .polynomial(v, x)
                                .is_ok_and(|p| p.iter().any(|v| !v.zero()))
                            && self.limit_at(factor, x, p, side, round + 1)?.zero()
                        {
                            return Ok(Value::int(0));
                        }
                    }
                }
                let a = self.limit_at(left, x, p, side, round + 1)?;
                let b = self.limit_at(right, x, p, side, round + 1)?;
                a.binary(op, b)
            }
            Expr::Call { name, arg }
                if matches!(name.as_str(), "ln" | "log")
                    && side != 0
                    && self.at(arg, x, p.clone())?.zero() =>
            {
                let d = self.derive(arg, x)?;
                if self.at(&d, x, p.clone())?.float()? * side as f64 > 0. {
                    Ok(Infinity(-1))
                } else {
                    Err(domain())
                }
            }
            _ => self.at(e, x, p.clone()),
        }
    }
}
