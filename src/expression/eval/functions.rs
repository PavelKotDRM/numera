use super::*;
use Value::*;

pub(super) fn prime_order(op: &str) -> Res<usize> {
    Ok(match op {
        "′" => 1,
        "″" => 2,
        "‴" => 3,
        "⁗" => 4,
        _ => return Err(unsupported()),
    })
}

impl Engine<'_> {
    pub(super) fn application(&mut self, func: &Expr, args: &[Expr]) -> Res<Value> {
        if let Expr::Identifier { name } = func
            && !self.defs.contains_key(name)
            && let Some(result) = self.content_operation(name, args)?
        {
            return Ok(result);
        }
        if let Expr::Subscript { base, index } = func
            && matches!(&**base,Expr::Identifier{name} if name=="log")
        {
            let [arg] = args else { return Err(domain()) };
            let b = self.eval(index)?;
            let n = self.eval(arg)?;
            return logarithm(n, b);
        }
        let values = args
            .iter()
            .map(|e| {
                if matches!(func, Expr::Postfix { .. }) {
                    self.symbolic(e)
                } else {
                    self.eval(e)
                }
            })
            .collect::<Res<Vec<_>>>()?;
        match func {
            Expr::Identifier { name } => self.apply(name, values),
            Expr::Postfix { op, arg } => self.prime(arg, prime_order(op)?, Some(values)),
            _ => Err(unsupported()),
        }
    }

    pub(super) fn function(&mut self, name: &str, arg: &Expr) -> Res<Value> {
        let v = self.eval(arg)?;
        self.function_value(name, v, arg)
    }

    pub(super) fn function_value(&mut self, name: &str, v: Value, arg: &Expr) -> Res<Value> {
        if let Formula { expr, approximate } = v {
            return symbolic::expression(
                Expr::Call {
                    name: name.into(),
                    arg: expr,
                },
                approximate,
            );
        }
        if name == "det" {
            return v.det();
        }
        if name == "tr" {
            return v.trace();
        }
        if name == "norm" || (name == "abs" && matches!(v, Matrix(_) | Vector(_))) {
            return v.norm();
        }
        if name == "abs" {
            return match v {
                Exact(r) => Ok(Exact(Rational {
                    n: r.n.abs(),
                    d: r.d,
                })),
                Real(x) => Ok(Real(x.abs())),
                Infinity(_) => Ok(Infinity(1)),
                Complex(a, b) => Value::real(a.hypot(b)),
                _ => Err(domain()),
            };
        }
        if name == "log" {
            return logarithm(v, Value::int(10));
        }
        if let Complex(x, y) = v {
            return match name {
                "exp" => Value::from_complex(x.exp() * y.cos(), x.exp() * y.sin()),
                "sin" => Value::from_complex(x.sin() * y.cosh(), x.cos() * y.sinh()),
                "cos" => Value::from_complex(x.cos() * y.cosh(), -x.sin() * y.sinh()),
                _ => Err(unsupported()),
            };
        }
        let x = v.float()?;
        if x.is_infinite() {
            return match (name, x.is_sign_positive()) {
                ("ln" | "exp" | "cosh", true) | ("cosh", false) => Ok(Infinity(1)),
                ("exp", false) => Ok(Value::int(0)),
                ("arctan", _) => Value::real(x.atan()),
                ("tanh", _) => Ok(Value::int(if x > 0. { 1 } else { -1 })),
                ("sinh", _) => Ok(v),
                _ => Err(domain()),
            };
        }
        if matches!(v, Exact(_)) {
            if v.zero() {
                match name {
                    "sin" | "tan" | "arcsin" | "arctan" | "sinh" | "tanh" => {
                        return Ok(Value::int(0));
                    }
                    "cos" | "sec" | "exp" | "cosh" => return Ok(Value::int(1)),
                    _ => {}
                }
            }
            if name == "ln" && v == Value::int(1) {
                return Ok(Value::int(0));
            }
        }
        // Only recognize quadrants from an actual rational multiple of π.
        if matches!(name, "sin" | "cos" | "tan" | "sec" | "csc" | "cot")
            && !self.defs.contains_key("π")
            && !self.defs.contains_key("pi")
            && let Some((coef, 1)) = pi_units(self.job, arg)
            && (&coef.n * 2u32).is_multiple_of(&coef.d)
        {
            let k = ((&coef.n * 2u32) / &coef.d)
                .mod_floor(&BigInt::from(4))
                .to_usize()
                .unwrap();
            let (s, c) = ([0, 1, 0, -1][k], [1, 0, -1, 0][k]);
            return match name {
                "sin" => Ok(Value::int(s)),
                "cos" => Ok(Value::int(c)),
                "tan" if c != 0 => Ok(Value::int(0)),
                "cot" if s != 0 => Ok(Value::int(0)),
                "sec" if c != 0 => Ok(Value::int(c)),
                "csc" if s != 0 => Ok(Value::int(s)),
                _ => Err(domain()),
            };
        }
        let value = Value::real(match name {
            "sin" => x.sin(),
            "cos" => x.cos(),
            "tan" => x.tan(),
            "exp" => x.exp(),
            "ln" => x.ln(),
            "sinh" => x.sinh(),
            "cosh" => x.cosh(),
            "tanh" => x.tanh(),
            "arcsin" => x.asin(),
            "arccos" => x.acos(),
            "arctan" => x.atan(),
            "cot" => 1. / x.tan(),
            "sec" => 1. / x.cos(),
            "csc" => 1. / x.sin(),
            _ => return Err(unsupported()),
        })?;
        if self.symbolic > 0 && matches!(v, Exact(_)) {
            return symbolic::formula(symbolic::call(name, symbolic::as_expr(v)?));
        }
        Ok(value)
    }
}

fn logarithm(n: Value, base: Value) -> Res<Value> {
    let (a, b) = (n.float()?, base.float()?);
    if b <= 0. || b == 1. || a <= 0. || !b.is_finite() {
        return Err(domain());
    }
    if a == f64::INFINITY {
        return Ok(Infinity(if b > 1. { 1 } else { -1 }));
    }
    let y = a.log(b);
    if let (Exact(x), Exact(b)) = (&n, &base)
        && y.round().abs() <= limits::EXPONENT as f64
    {
        let p = y.round() as i32;
        if b.clone().apply("^", Rational::integer(p))? == *x {
            return Ok(Value::int(p));
        }
    }
    Value::real(y)
}

fn pi_units(job: &Job, e: &Expr) -> Option<(Rational, i32)> {
    match e {
        Expr::Number { literal } => Some((Rational::literal(job, literal).ok()?, 0)),
        Expr::Identifier { name } if name == "π" || name == "pi" => {
            Some((Rational::integer(1), 1))
        }
        Expr::Group { arg } => pi_units(job, arg),
        Expr::Unary { op, arg } if op == "-" || op == "+" => {
            let (mut n, k) = pi_units(job, arg)?;
            if op == "-" {
                n.n = -n.n;
            }
            Some((n, k))
        }
        Expr::Binary { op, left, right } if matches!(op.as_str(), "*" | "/") => {
            let (a, x) = pi_units(job, left)?;
            let (b, y) = pi_units(job, right)?;
            Some((a.apply(op, b).ok()?, if op == "*" { x + y } else { x - y }))
        }
        Expr::Fraction {
            numerator,
            denominator,
        } => {
            let (a, x) = pi_units(job, numerator)?;
            let (b, y) = pi_units(job, denominator)?;
            Some((a.apply("/", b).ok()?, x - y))
        }
        _ => None,
    }
}
