//! Validate the interval before applying the fundamental theorem. Evaluating
//! an antiderivative at two finite endpoints alone can hide a pole between them.
use super::*;

pub(super) fn sinc_argument(e: &Expr) -> Option<&Expr> {
    let (a, b) = limits::fraction(e)?;
    match strip(a) {
        Expr::Call { name, arg } if name == "sin" && strip(arg) == strip(b) => Some(b),
        _ => None,
    }
}

impl Engine<'_> {
    pub(super) fn check_poles(&mut self, e: &Expr, x: &str, a: &Value, b: &Value) -> Res<()> {
        self.step()?;
        match strip(e) {
            Expr::Binary { op, left, right } => {
                match op.as_str() {
                    "/" if depends(right, x) => self.check_divisor(right, x, a, b)?,
                    "^" if integer(right).is_some_and(|n| n < 0) && depends(left, x) => {
                        self.check_divisor(left, x, a, b)?
                    }
                    _ => {}
                }
                self.check_poles(left, x, a, b)?;
                self.check_poles(right, x, a, b)
            }
            Expr::Call { name, arg }
                if matches!(name.as_str(), "tan" | "sec" | "cot" | "csc") && depends(arg, x) =>
            {
                self.check_trig_poles(arg, x, a, b, matches!(name.as_str(), "tan" | "sec"))
            }
            Expr::Call { arg, .. } | Expr::Unary { arg, .. } | Expr::Root { radicand: arg, .. } => {
                self.check_poles(arg, x, a, b)
            }
            _ => Ok(()),
        }
    }

    fn check_divisor(&mut self, q: &Expr, x: &str, a: &Value, b: &Value) -> Res<()> {
        match strip(q) {
            Expr::Call { name, arg } if matches!(name.as_str(), "sin" | "cos") => {
                return self.check_trig_poles(arg, x, a, b, name == "cos");
            }
            Expr::Call { name, .. } if matches!(name.as_str(), "exp" | "cosh") => return Ok(()),
            Expr::Call { name, arg } if name == "abs" => return self.check_divisor(arg, x, a, b),
            Expr::Binary { op, left, right }
                if op == "^" && integer(right).is_some_and(|k| k > 0) =>
            {
                return self.check_divisor(left, x, a, b);
            }
            Expr::Binary { op, left, right } if op == "*" => {
                self.check_divisor(left, x, a, b)?;
                return self.check_divisor(right, x, a, b);
            }
            Expr::Root {
                degree: None,
                radicand,
            } => {
                // Inverse square roots of a linear factor or a concave
                // quadratic can have integrable singularities at the ends.
                let coeff = self.polynomial(radicand, x)?;
                if coeff.len() == 2 || coeff.len() == 3 && coeff[2].float()? < 0. {
                    for p in [a, b] {
                        if self.at(radicand, x, p.clone())?.float()? < 0. {
                            return Err(domain());
                        }
                    }
                    return Ok(());
                }
                return self.check_divisor(radicand, x, a, b);
            }
            _ => {}
        }
        let p = self.polynomial(q, x)?;
        let (lo, hi) = (a.float()?.min(b.float()?), a.float()?.max(b.float()?));
        let inside = |v: f64| v >= lo && v <= hi;
        match &p[..] {
            [v] => {
                if v.zero() {
                    return Err(domain());
                }
            }
            [c, k] => {
                if inside(-c.float()? / k.float()?) {
                    return Err(domain());
                }
            }
            [c, k, m] => {
                let (m, k, c) = (m.float()?, k.float()?, c.float()?);
                let d = k * k - 4. * m * c;
                if !d.is_finite() {
                    return Err(unsupported());
                }
                if d >= 0. {
                    // Avoid cancellation when the roots differ greatly in size.
                    let q = -0.5 * (k + d.sqrt().copysign(k));
                    if inside(q / m) || q != 0. && inside(c / q) {
                        return Err(domain());
                    }
                }
            }
            _ => self.check_polynomial(&p, lo, hi)?,
        }
        Ok(())
    }

    fn check_polynomial(&mut self, coefficients: &[Value], lo: f64, hi: f64) -> Res<()> {
        let c = coefficients
            .iter()
            .map(Value::float)
            .collect::<Res<Vec<_>>>()?;
        let leading = *c.last().ok_or_else(unsupported)?;
        // Cauchy's bound encloses all real roots, including for unbounded input.
        let bound = 1. + c.iter().map(|a| (a / leading).abs()).fold(0., f64::max);
        if !bound.is_finite() {
            return Err(unsupported());
        }
        let (lo, hi) = (lo.max(-bound), hi.min(bound));
        if lo > hi {
            return Ok(());
        }
        let value = |x: f64| c.iter().rev().fold(0_f64, |v, &a| v.mul_add(x, a));
        let mut pending = vec![(lo, hi, 0)];
        let mut count = 0;
        while let Some((l, r, depth)) = pending.pop() {
            self.step()?;
            let (vl, vr) = (value(l), value(r));
            if vl == 0. || vr == 0. || vl.is_sign_positive() != vr.is_sign_positive() {
                return Err(domain());
            }
            // Interval Horner bounds can also exclude zeros of even multiplicity.
            let (mut low, mut high) = (leading, leading);
            for &a in c[..c.len() - 1].iter().rev() {
                let ends = [low * l, high * l, low * r, high * r];
                low = (ends.into_iter().fold(f64::INFINITY, f64::min).next_down() + a).next_down();
                high = (ends.into_iter().fold(f64::NEG_INFINITY, f64::max).next_up() + a).next_up();
            }
            if low > 0. || high < 0. {
                continue;
            }
            count += 1;
            if depth >= 24 || count > 256 {
                return Err(unsupported());
            }
            let mid = l.midpoint(r);
            pending.extend([(l, mid, depth + 1), (mid, r, depth + 1)]);
        }
        Ok(())
    }
    fn check_trig_poles(
        &mut self,
        arg: &Expr,
        x: &str,
        a: &Value,
        b: &Value,
        cosine: bool,
    ) -> Res<()> {
        // A primitive such as -ln|cos x| is valid on each connected
        // component only. Check the full phase interval before subtracting.
        use std::f64::consts::PI;
        if self.polynomial(arg, x)?.len() > 2 {
            return Err(unsupported());
        }
        let lo = self.at(arg, x, a.clone())?.float()? / PI;
        let hi = self.at(arg, x, b.clone())?.float()? / PI;
        let offset = if cosine { 0.5 } else { 0. };
        if (lo.min(hi) - offset).ceil() <= (lo.max(hi) - offset).floor() {
            return Err(domain());
        }
        Ok(())
    }
}
