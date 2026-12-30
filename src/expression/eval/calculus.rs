use super::*;
use Value::*;
use symbolic::{binary, depends, id, integer, num, strip};
mod integration;
mod limits;
mod poles;
mod quadrature;
use crate::limits as budget;

impl Engine<'_> {
    fn at(&mut self, expr: &Expr, x: &str, v: Value) -> Res<Value> {
        self.scoped([(x.to_owned(), v)], |this| this.eval(expr))
    }

    pub(super) fn series(
        &mut self,
        op: &str,
        lower: &Expr,
        upper: Option<&Expr>,
        body: &Expr,
    ) -> Res<Value> {
        let Expr::Binary {
            op: relation,
            left,
            right,
        } = strip(lower)
        else {
            return Err(bounds());
        };
        let Expr::Identifier { name } = left.as_ref() else {
            return Err(bounds());
        };
        let first = self.eval(right)?;
        let mut acc = match op {
            "∑" => Some(Value::int(0)),
            "∏" => Some(Value::int(1)),
            "⋃" => Some(Set(vec![])),
            _ => None,
        };
        let combine = match op {
            "∑" => "+",
            "∏" => "*",
            "⋃" => "∪",
            "⋂" => "∩",
            _ => return Err(unsupported()),
        };
        let mut add = |engine: &mut Self, v: Value| -> Res<()> {
            let part = engine.at(body, name, v)?;
            acc = Some(if let Some(prev) = acc.take() {
                prev.binary(combine, part)?
            } else {
                part
            });
            Ok(())
        };
        if relation == "∈" && upper.is_none() {
            let Set(values) = first else {
                return Err(bounds());
            };
            for v in values {
                add(self, v)?;
            }
        } else if relation == "=" {
            let start = first.integer()?;
            let hi = upper.ok_or_else(bounds)?;
            if matches!(strip(hi),Expr::Symbol{symbol} if symbol=="∞") {
                return self.infinite_series(op, name, start, strip(body));
            }
            if let Expr::Identifier { name: end } = strip(hi)
                && matches!(start, 0 | 1)
                && name != end
                && !self.defs.contains_key(end)
                && !self.vars.iter().any(|(s, _)| s == end)
                && !matches!(end.as_str(), "π" | "pi" | "e")
            {
                let n = id(end);
                if matches!(strip(body),Expr::Identifier{name:x} if x==name) && op == "∏" {
                    if start == 0 {
                        return Ok(Value::int(0));
                    }
                    return symbolic::formula(Expr::Postfix {
                        op: "!".into(),
                        arg: Box::new(n),
                    });
                }
                if !depends(body, name) && matches!(op, "∑" | "∏") {
                    let count = binary(n, "+", num(1 - start))?;
                    return self.symbolic(&binary(
                        body.clone(),
                        if op == "∑" { "*" } else { "^" },
                        count,
                    )?);
                }
                if op == "∑" {
                    return self.sum_polynomial(body, name, start, n);
                }
            }
            let end = self.eval(hi)?.integer()?;
            if end >= start && end.abs_diff(start) >= budget::ITERATIONS as u64 {
                return Err(Fault::limit("iterations"));
            }
            for i in start..=end {
                add(self, Value::int(i))?;
            }
        } else {
            return Err(bounds());
        }
        acc.ok_or_else(domain)
    }

    fn sum_polynomial(&mut self, body: &Expr, x: &str, start: i64, n: Expr) -> Res<Value> {
        let coeff = self.polynomial(body, x)?;
        let pair = binary(n.clone(), "*", binary(n.clone(), "+", num(1))?)?;
        let mut sum = num(0);
        for (i, c) in coeff.into_iter().enumerate().rev() {
            if c.zero() {
                continue;
            }
            let term = match i {
                0 => binary(n.clone(), "+", num(1 - start))?,
                1 => binary(pair.clone(), "/", num(2))?,
                2 => binary(
                    binary(
                        pair.clone(),
                        "*",
                        binary(binary(num(2), "*", n.clone())?, "+", num(1))?,
                    )?,
                    "/",
                    num(6),
                )?,
                3 => binary(binary(pair.clone(), "/", num(2))?, "^", num(2))?,
                _ => return Err(unsupported()),
            };
            sum = binary(sum, "+", binary(symbolic::as_expr(c)?, "*", term)?)?;
        }
        self.symbolic(&sum)
    }

    fn infinite_series(&mut self, op: &str, x: &str, start: i64, body: &Expr) -> Res<Value> {
        let index = |e: &Expr| matches!(strip(e), Expr::Identifier { name } if name == x);
        // The partial product from m to n is (m-1)(n+1)/(mn).
        if op == "∏"
            && start >= 2
            && let Expr::Binary { op, left, right } = strip(body)
            && op == "-"
            && integer(left) == Some(1)
            && let Some((a, b)) = limits::fraction(right)
            && integer(a) == Some(1)
            && let Expr::Binary {
                op: exp,
                left,
                right,
            } = strip(b)
            && exp == "^"
            && index(left)
            && integer(right) == Some(2)
        {
            return Value::int(start - 1).binary("/", Value::int(start));
        }
        if op != "∑" {
            return Err(convergence());
        }
        if matches!(start, 0 | 1)
            && let Some((a, b)) = limits::fraction(body)
            && let Expr::Postfix { op, arg } = strip(b)
            && op == "!"
            && index(arg)
        {
            // Exponential power series and its tail after the constant term.
            if let Expr::Binary { op, left, right } = strip(a)
                && op == "^"
                && index(right)
                && !depends(left, x)
            {
                let base = self.eval(left)?.float()?;
                if !base.is_finite() || base == 0. && start == 0 {
                    return Err(domain());
                }
                return Value::real(if start == 0 {
                    base.exp()
                } else {
                    base.exp_m1()
                });
            }
            if !depends(a, x) {
                return self
                    .eval(a)?
                    .binary("*", Real(std::f64::consts::E - start as f64));
            }
        }
        if start > 0
            && let Some((a, b)) = limits::fraction(body)
            && !depends(a, x)
            && let Expr::Binary { op, left, right } = strip(b)
            && op == "*"
            && index(left)
            && let Expr::Binary { op, left, right } = strip(right)
            && op == "+"
            && index(left)
            && integer(right) == Some(1)
        {
            // 1/(n(n+1)) = 1/n - 1/(n+1).
            return self.eval(a)?.binary("/", Value::int(start));
        }
        // The inverse even powers below have closed forms in powers of π.
        if start == 1
            && let Some((a, b)) = limits::fraction(body)
            && !depends(a, x)
            && let Expr::Binary { op, left, right } = strip(b)
            && op == "^"
            && matches!(strip(left),Expr::Identifier{name} if name==x)
            && let Some(degree) = integer(right)
        {
            let divisor = match degree {
                2 => 6.,
                4 => 90.,
                6 => 945.,
                8 => 9450.,
                10 => 93555.,
                _ => return Err(convergence()),
            };
            return Value::real(
                self.eval(a)?.float()? * std::f64::consts::PI.powi(degree as i32) / divisor,
            );
        }
        // Prove geometric dependence on the index before summing the tail.
        let q = self.ratio(body, x)?;
        if q.float()?.abs() >= 1. {
            return Err(convergence());
        }
        let initial = self.at(body, x, Value::int(start))?;
        initial.binary("/", Value::int(1).binary("-", q)?)
    }

    fn ratio(&mut self, e: &Expr, x: &str) -> Res<Value> {
        if !depends(e, x) {
            return Ok(Value::int(1));
        }
        match strip(e) {
            Expr::Binary { op, left, right } if op == "^" && !depends(left, x) => {
                let p = self.polynomial(right, x)?;
                if p.len() != 2 {
                    return Err(convergence());
                }
                self.eval(left)?.binary("^", p[1].clone())
            }
            Expr::Binary { op, left, right } if op == "*" || op == "/" => {
                self.ratio(left, x)?.binary(op, self.ratio(right, x)?)
            }
            Expr::Fraction {
                numerator,
                denominator,
            } => self
                .ratio(numerator, x)?
                .binary("/", self.ratio(denominator, x)?),
            _ => Err(convergence()),
        }
    }

    /// Coefficients in ascending powers. No finite differences or curve fitting.
    pub(super) fn polynomial(&mut self, e: &Expr, x: &str) -> Res<Vec<Value>> {
        self.step()?;
        if !depends(e, x) {
            return Ok(vec![self.eval(e)?]);
        }
        match strip(e) {
            Expr::Identifier { .. } => Ok(vec![Value::int(0), Value::int(1)]),
            Expr::Unary { op, arg } if op == "-" => self
                .polynomial(arg, x)?
                .into_iter()
                .map(Value::neg)
                .collect(),
            Expr::Unary { op, arg } if op == "+" => self.polynomial(arg, x),
            Expr::Binary { op, left, right } => {
                let a = self.polynomial(left, x)?;
                let b = self.polynomial(right, x)?;
                self.poly_op(a, op, b)
            }
            Expr::Fraction {
                numerator,
                denominator,
            } => {
                let a = self.polynomial(numerator, x)?;
                let b = self.polynomial(denominator, x)?;
                self.poly_op(a, "/", b)
            }
            _ => Err(unsupported()),
        }
    }

    pub(super) fn poly_op(
        &mut self,
        mut a: Vec<Value>,
        op: &str,
        b: Vec<Value>,
    ) -> Res<Vec<Value>> {
        match op {
            "+" | "-" => {
                a.resize(a.len().max(b.len()), Value::int(0));
                for (p, q) in a.iter_mut().zip(b) {
                    *p = p.clone().binary(op, q)?;
                }
            }
            "*" | "×" | "·" => {
                if a.len() + b.len() > budget::EXPONENT as usize + 2 {
                    return Err(Fault::limit("evaluation_exponent"));
                }
                let mut out = vec![Value::int(0); a.len() + b.len() - 1];
                for (i, p) in a.iter().enumerate() {
                    if p.zero() {
                        continue;
                    }
                    for (j, q) in b.iter().enumerate() {
                        self.step()?;
                        out[i + j] = out[i + j]
                            .clone()
                            .binary("+", p.clone().binary("*", q.clone())?)?;
                    }
                }
                a = out;
            }
            "/" if b.len() == 1 => {
                for x in &mut a {
                    *x = x.clone().binary("/", b[0].clone())?;
                }
            }
            "^" if b.len() == 1 => {
                let n = b[0].integer()?;
                if n < 0 {
                    return Err(unsupported());
                }
                if n > i64::from(budget::EXPONENT) {
                    return Err(Fault::limit("evaluation_exponent"));
                }
                let mut out = vec![Value::int(1)];
                for _ in 0..n {
                    out = self.poly_op(out, "*", a.clone())?;
                }
                a = out;
            }
            _ => return Err(unsupported()),
        }
        while a.len() > 1 && a.last().is_some_and(Value::zero) {
            a.pop();
        }
        Ok(a)
    }
}
