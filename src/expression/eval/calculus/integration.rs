use super::*;
use symbolic::{call, neg};

/// Detect a constant rational multiple of du, preserving the difference
/// between an exact change of variable and a numeric approximation.
fn substitution(factor: &Expr, du: &Expr, primitive: Expr) -> Res<Option<Expr>> {
    let (Some((a, u)), Some((b, v))) = (
        symbolic::coefficient(strip(factor)),
        symbolic::coefficient(strip(du)),
    ) else {
        return Ok(None);
    };
    if b == 0 || u != v {
        return Ok(None);
    }
    if a == b {
        return Ok(Some(primitive));
    }
    Ok(Some(binary(binary(num(a), "*", primitive)?, "/", num(b))?))
}

fn unit_square<'a>(e: &'a Expr, sign: &str) -> Option<&'a Expr> {
    let Expr::Binary { op, left, right } = strip(e) else {
        return None;
    };
    if op != sign {
        return None;
    }
    let square = if integer(left) == Some(1) {
        right
    } else if sign == "+" && integer(right) == Some(1) {
        left
    } else {
        return None;
    };
    if let Expr::Binary { op, left, right } = strip(square)
        && op == "^"
        && integer(right) == Some(2)
    {
        Some(left)
    } else {
        None
    }
}

fn box_limits(e: &Expr, out: &mut Vec<(Expr, Expr)>) -> Res<()> {
    match strip(e) {
        Expr::Collection {
            kind: CollectionKind::Interval,
            items,
        } if items.len() == 2 => out.push((items[0].clone(), items[1].clone())),
        Expr::Binary { op, left, right } if matches!(op.as_str(), "*" | "×") => {
            box_limits(left, out)?;
            box_limits(right, out)?;
        }
        Expr::Binary { op, left, right } if op == "^" && matches!(integer(right), Some(2 | 3)) => {
            if !matches!(
                strip(left),
                Expr::Collection {
                    kind: CollectionKind::Interval,
                    ..
                }
            ) {
                return Err(bounds());
            }
            for _ in 0..integer(right).unwrap() {
                box_limits(left, out)?;
            }
        }
        _ => return Err(bounds()),
    }
    Ok(())
}

fn span(lower: Option<&Expr>, upper: Option<&Expr>, n: usize) -> Res<Vec<(Expr, Expr)>> {
    match (lower, upper) {
        (None, None) => Ok(vec![]),
        (Some(a), Some(b)) => {
            if let (Expr::Collection { items: lo, .. }, Expr::Collection { items: hi, .. }) = (a, b)
            {
                if lo.len() != n || hi.len() != n {
                    return Err(dimensions());
                }
                return Ok(lo.iter().cloned().zip(hi.iter().cloned()).collect());
            }
            Ok(vec![(a.clone(), b.clone()); n])
        }
        (Some(region), None) => {
            let mut out = vec![];
            box_limits(region, &mut out)?;
            if out.len() != n {
                return Err(dimensions());
            }
            Ok(out)
        }
        _ => Err(bounds()),
    }
}

fn variable_names(op: &str, ds: &[String]) -> Res<()> {
    if ds.len() != symbols::multiplicity(op)
        || ds.iter().enumerate().any(|(i, x)| ds[..i].contains(x))
    {
        return Err(bounds());
    }
    Ok(())
}

impl Engine<'_> {
    pub(in crate::expression::eval) fn integrate(
        &mut self,
        op: &str,
        lower: Option<&Expr>,
        upper: Option<&Expr>,
        body: &Expr,
        ds: &[String],
    ) -> Res<Value> {
        if op == "∮" {
            return self.contour(lower, upper, body, ds);
        }
        if matches!(op, "∯" | "∰") {
            return Err(unsupported());
        }
        let implicit_axes;
        let ds = if matches!((op,ds),("∬",[d]) if d=="A") || matches!((op,ds),("∭",[d]) if d=="V")
        {
            implicit_axes = if self.coordinates.is_empty() {
                ["x", "y", "z"]
                    .into_iter()
                    .take(symbols::multiplicity(op))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            } else {
                self.coordinates.clone()
            };
            implicit_axes.as_slice()
        } else {
            ds
        };
        variable_names(op, ds)?;
        let region = if let (Some(Expr::Identifier { name }), None) = (lower, upper) {
            self.defs
                .get(name)
                .filter(|def| def.parameters.is_empty())
                .map(|def| def.expr.clone())
        } else {
            None
        };
        let lower = region.as_ref().or(lower);
        let ranges = span(lower, upper, ds.len())?;
        let mut f = self.expand(body, ds)?;
        // Eliminate nested definite integrals before substituting the outer variable.
        if let Expr::Large {
            op,
            lower: Some(a),
            upper: Some(b),
            body: Some(inner),
            differentials: d,
        } = strip(&f)
            && op == "∫"
            && d.len() == 1
            && !ds.contains(&d[0])
        {
            let mut keep = ds.to_vec();
            keep.extend_from_slice(d);
            let inner = self.expand(inner, &keep)?;
            if let Ok(primitive) = self.primitive(&inner, &d[0])
                && !has_pole(&inner, &d[0])
            {
                let hi = self.substitute(&primitive, &d[0], b, &keep)?;
                let lo = self.substitute(&primitive, &d[0], a, &keep)?;
                f = binary(hi, "-", lo)?;
            }
        }
        if ranges.is_empty() {
            for x in ds {
                f = self.primitive(&f, x)?;
            }
            let value = self.symbolic(&f)?;
            return value.binary("+", symbolic::formula(id("C"))?);
        }
        let analytic = self.iterated(f.clone(), ds, &ranges);
        if ds.len() > 1
            && matches!(&analytic, Err(Fault::Error(e)) if
            matches!(e.code,ErrorCode::Unsupported|ErrorCode::Undefined))
            && ds.iter().all(|x| !has_pole(&f, x))
            && ranges
                .iter()
                .all(|(a, b)| ds.iter().all(|x| !depends(a, x) && !depends(b, x)))
        {
            return self.quadrature_box(&f, ds, &ranges);
        }
        analytic
    }

    fn iterated(&mut self, mut f: Expr, ds: &[String], ranges: &[(Expr, Expr)]) -> Res<Value> {
        for (i, (x, (a, b))) in ds.iter().zip(ranges).enumerate() {
            if ds[..=i].iter().any(|v| depends(a, v) || depends(b, v)) {
                return Err(bounds());
            }
            if i + 1 == ds.len() {
                return self.definite(&f, x, a, b);
            }
            if has_pole(&f, x) {
                return Err(unsupported());
            }
            let primitive = self.primitive(&f, x)?;
            let hi = self.substitute(&primitive, x, b, ds)?;
            let lo = self.substitute(&primitive, x, a, ds)?;
            f = binary(hi, "-", lo)?;
        }
        Err(bounds())
    }

    fn definite(&mut self, e: &Expr, x: &str, a: &Expr, b: &Expr) -> Res<Value> {
        let lo = self.symbolic(a)?;
        let hi = self.symbolic(b)?;
        let infinite = matches!(lo, Infinity(_)) || matches!(hi, Infinity(_));
        let symbolic = lo.has_formula() || hi.has_formula();
        if !infinite
            && !symbolic
            && let Ok(p) = self.polynomial(e, x)
        {
            let eval = |point: &Value| -> Res<Value> {
                let mut value = Value::int(0);
                for (i, c) in p.iter().enumerate().rev() {
                    let coeff = c.clone().binary("/", Value::int(i + 1))?;
                    value = value.binary("*", point.clone())?.binary("+", coeff)?;
                }
                value.binary("*", point.clone())
            };
            return eval(&hi)?.binary("-", eval(&lo)?);
        }
        let pole = has_pole(e, x);
        if pole {
            if symbolic {
                return Err(unsupported());
            }
            if let Some(argument) = poles::sinc_argument(e)
                && self.polynomial(argument, x)?.len() <= 2
            {
                return self.quadrature(e, x, lo.float()?, hi.float()?);
            }
            self.check_poles(e, x, &lo, &hi)?;
        }
        if let Ok(primitive) = self.primitive(e, x) {
            let mut at = |p: &Value, raw: &Expr, side: i8| {
                if matches!(p, Infinity(_)) {
                    self.limit_at(&primitive, x, p, side, 0)
                } else {
                    // Retain exact multiples of π for trigonometric endpoints.
                    let endpoint = self.substitute(&primitive, x, raw, &[])?;
                    if let Expr::Call { name, arg } = strip(e)
                        && matches!(name.as_str(), "ln" | "log")
                        && self.at(arg, x, p.clone())?.zero()
                    {
                        // lim u ln(u) = 0 as u decreases to zero. The
                        // opposite endpoint still checks the logarithm's domain.
                        return Ok(Value::int(0));
                    }
                    self.symbolic(&endpoint)
                }
            };
            if let (Ok(b), Ok(a)) = (at(&hi, b, -1), at(&lo, a, 1)) {
                if matches!(a, Infinity(_)) || matches!(b, Infinity(_)) {
                    return Err(convergence());
                }
                return b.binary("-", a);
            }
        }
        if symbolic {
            return Err(unsupported());
        }
        let (a, b) = (lo.float()?, hi.float()?);
        self.quadrature(e, x, a, b)
    }

    pub(super) fn primitive(&mut self, e: &Expr, x: &str) -> Res<Expr> {
        self.step()?;
        let e = strip(e);
        if !depends(e, x) {
            return binary(e.clone(), "*", id(x));
        }
        match e {
            Expr::Identifier { .. } => binary(binary(id(x), "^", num(2))?, "/", num(2)),
            Expr::Unary { op, arg } if op == "-" => symbolic::checked(neg(self.primitive(arg, x)?)),
            Expr::Unary { op, arg } if op == "+" => self.primitive(arg, x),
            Expr::Binary { op, left, right } => match op.as_str() {
                "+" | "-" => binary(self.primitive(left, x)?, op, self.primitive(right, x)?),
                "*" if !depends(left, x) => {
                    binary((**left).clone(), "*", self.primitive(right, x)?)
                }
                "*" | "/" if !depends(right, x) => {
                    binary(self.primitive(left, x)?, op, (**right).clone())
                }
                "/" if !depends(left, x)
                    && let Some(u) = unit_square(right, "+") =>
                {
                    let slope = self.slope(u, x)?;
                    binary(
                        binary((**left).clone(), "*", call("arctan", u.clone()))?,
                        "/",
                        slope,
                    )
                }
                "/" if matches!(strip(right), Expr::Root { degree: None, .. })
                    && !depends(left, x) =>
                {
                    let Expr::Root { radicand, .. } = strip(right) else {
                        unreachable!()
                    };
                    if let Some(u) = unit_square(radicand, "-") {
                        let slope = self.slope(u, x)?;
                        return binary(
                            binary((**left).clone(), "*", call("arcsin", u.clone()))?,
                            "/",
                            slope,
                        );
                    }
                    let slope = self.slope(radicand, x)?;
                    binary(
                        binary(
                            binary(num(2), "*", (**left).clone())?,
                            "*",
                            (**right).clone(),
                        )?,
                        "/",
                        slope,
                    )
                }
                "/" if !depends(left, x) => {
                    let reciprocal = if let Expr::Binary { op, left, right } = strip(right)
                        && op == "^"
                    {
                        binary((**left).clone(), "^", neg((**right).clone()))?
                    } else {
                        binary((**right).clone(), "^", num(-1))?
                    };
                    binary((**left).clone(), "*", self.primitive(&reciprocal, x)?)
                }
                "^" if integer(right) == Some(2)
                    && let Expr::Call { name, arg } = strip(left)
                    && matches!(name.as_str(), "sin" | "cos" | "sec" | "csc") =>
                {
                    let slope = self.slope(arg, x)?;
                    let u = (**arg).clone();
                    let p = match name.as_str() {
                        "sec" => call("tan", u),
                        "csc" => neg(call("cot", u)),
                        _ => {
                            let half = binary(u.clone(), "/", num(2))?;
                            let wave = binary(call("sin", binary(num(2), "*", u)?), "/", num(4))?;
                            binary(half, if name == "sin" { "-" } else { "+" }, wave)?
                        }
                    };
                    binary(p, "/", slope)
                }
                "^" if !depends(right, x) => {
                    let slope = self.slope(left, x)?;
                    let k = binary((**right).clone(), "+", num(1))?;
                    let p = if integer(&k) == Some(0) {
                        call("ln", call("abs", (**left).clone()))
                    } else {
                        binary(binary((**left).clone(), "^", k.clone())?, "/", k)?
                    };
                    binary(p, "/", slope)
                }
                "^" if !depends(left, x) => {
                    let slope = self.slope(right, x)?;
                    let log = if matches!(&**left,Expr::Identifier{name} if name=="e") {
                        num(1)
                    } else {
                        call("ln", (**left).clone())
                    };
                    binary(e.clone(), "/", binary(slope, "*", log)?)
                }
                "*" => {
                    if let Some(p) = self.chain_primitive(left, right, x)? {
                        return Ok(p);
                    }
                    if let Some(p) = self.chain_primitive(right, left, x)? {
                        return Ok(p);
                    }
                    if let Some(p) = self.by_parts(left, right, x)? {
                        return Ok(p);
                    }
                    if let Some(p) = self.by_parts(right, left, x)? {
                        return Ok(p);
                    }
                    self.polynomial_primitive(e, x)
                }
                "/" => {
                    let du = self.derive(right, x)?;
                    let p = call("ln", call("abs", (**right).clone()));
                    substitution(left, &du, p)?.ok_or_else(unsupported)
                }
                _ => Err(unsupported()),
            },
            Expr::Call { name, arg } => {
                let slope = self.slope(arg, x)?;
                let a = (**arg).clone();
                let p = match name.as_str() {
                    "sin" => neg(call("cos", a)),
                    "cos" => call("sin", a),
                    "tan" => neg(call("ln", call("abs", call("cos", a)))),
                    "cot" => call("ln", call("abs", call("sin", a))),
                    "tanh" => call("ln", call("cosh", a)),
                    "sinh" => call("cosh", a),
                    "cosh" => call("sinh", a),
                    "exp" => e.clone(),
                    "ln" => binary(binary(a.clone(), "*", e.clone())?, "-", a)?,
                    "log" => binary(
                        binary(a.clone(), "*", e.clone())?,
                        "-",
                        binary(a, "/", call("ln", num(10)))?,
                    )?,
                    "abs" => binary(binary(a, "*", e.clone())?, "/", num(2))?,
                    _ => return Err(unsupported()),
                };
                binary(p, "/", slope)
            }
            Expr::Root { degree, radicand } => {
                let slope = self.slope(radicand, x)?;
                let n = degree
                    .as_deref()
                    .map(integer)
                    .unwrap_or(Some(2))
                    .filter(|n| *n > 0 && *n <= 32)
                    .ok_or_else(unsupported)?;
                let p = binary(binary(num(n), "*", (**radicand).clone())?, "*", e.clone())?;
                binary(p, "/", binary(num(n + 1), "*", slope)?)
            }
            _ => Err(unsupported()),
        }
    }

    fn chain_primitive(&mut self, factor: &Expr, outer: &Expr, x: &str) -> Res<Option<Expr>> {
        let Expr::Call { name, arg } = strip(outer) else {
            return Ok(None);
        };
        let du = self.derive(arg, x)?;
        let u = (**arg).clone();
        let p = match name.as_str() {
            "sin" => neg(call("cos", u)),
            "cos" => call("sin", u),
            "sinh" => call("cosh", u),
            "cosh" => call("sinh", u),
            "exp" => outer.clone(),
            _ => return Ok(None),
        };
        substitution(factor, &du, symbolic::checked(p)?)
    }

    // Repeated integration by parts terminates once every derivative of
    // the polynomial factor vanishes. The slope stays constant in x.
    fn by_parts(&mut self, p: &Expr, f: &Expr, x: &str) -> Res<Option<Expr>> {
        let (mut name, arg) = match strip(f) {
            Expr::Call { name, arg } if matches!(name.as_str(), "exp" | "cos" | "sin") => {
                (name.as_str(), &**arg)
            }
            Expr::Binary { op, left, right }
                if op == "^" && matches!(strip(left),Expr::Identifier{name} if name=="e") =>
            {
                ("e", &**right)
            }
            _ => return Ok(None),
        };
        let Ok(coeff) = self.polynomial(p, x) else {
            return Ok(None);
        };
        let slope = self.slope(arg, x)?;
        let mut poly = p.clone();
        let mut denom = num(1);
        let mut sum = num(0);
        let mut negative = false;
        for _ in 0..coeff.len() {
            if name == "sin" {
                negative = !negative;
            }
            name = match name {
                "sin" => "cos",
                "cos" => "sin",
                _ => name,
            };
            let g = if name == "e" {
                f.clone()
            } else {
                call(name, arg.clone())
            };
            denom = binary(denom, "*", slope.clone())?;
            let term = binary(binary(poly.clone(), "*", g)?, "/", denom.clone())?;
            sum = binary(sum, if negative { "-" } else { "+" }, term)?;
            negative = !negative;
            poly = self.derive(&poly, x)?;
        }
        Ok(Some(sum))
    }

    fn polynomial_primitive(&mut self, e: &Expr, x: &str) -> Res<Expr> {
        let mut p = num(0);
        for (i, c) in self.polynomial(e, x)?.into_iter().enumerate().rev() {
            if c.zero() {
                continue;
            }
            let degree = num(i as i64 + 1);
            let power = binary(id(x), "^", degree.clone())?;
            let monomial = binary(binary(symbolic::as_expr(c)?, "*", power)?, "/", degree)?;
            p = binary(p, "+", monomial)?;
        }
        Ok(p)
    }

    fn slope(&mut self, e: &Expr, x: &str) -> Res<Expr> {
        let a = self.derive(e, x)?;
        if depends(&a, x) || integer(&a) == Some(0) {
            return Err(unsupported());
        }
        Ok(a)
    }
}

fn has_pole(e: &Expr, x: &str) -> bool {
    match strip(e) {
        Expr::Binary { op, left, right } => {
            (op == "/" && depends(right, x))
                || (op == "^" && depends(left, x) && integer(right).is_some_and(|n| n < 0))
                || has_pole(left, x)
                || has_pole(right, x)
        }
        Expr::Call { name, arg } => {
            matches!(name.as_str(), "tan" | "sec" | "cot" | "csc") && depends(arg, x)
                || has_pole(arg, x)
        }
        Expr::Unary { arg, .. } | Expr::Root { radicand: arg, .. } => has_pole(arg, x),
        _ => false,
    }
}
