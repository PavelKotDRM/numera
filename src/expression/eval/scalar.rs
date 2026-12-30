use super::*;
use Value::*;

impl Rational {
    pub(super) fn integer(n: impl Into<BigInt>) -> Self {
        Self {
            n: n.into(),
            d: BigInt::one(),
        }
    }
    pub(super) fn root(&self, d: u32) -> Res<Option<Self>> {
        if self.n.is_negative() && d.is_multiple_of(2) {
            return Err(domain());
        }
        let a = self.n.abs().nth_root(d);
        let b = self.d.nth_root(d);
        if a.pow(d) == self.n.abs() && b.pow(d) == self.d {
            Ok(Some(Self {
                n: if self.n.is_negative() { -a } else { a },
                d: b,
            }))
        } else {
            Ok(None)
        }
    }
    pub(super) fn text(&self) -> String {
        if self.d.is_one() {
            self.n.to_string()
        } else {
            format!("{}/{}", self.n, self.d)
        }
    }
    pub(super) fn float(&self) -> Res<f64> {
        if self.n.is_zero() {
            return Ok(0.);
        }
        // Retain a full mantissa for each operand separately. A common shift
        // would round a tiny negative numerator to -1 and a positive one to 0.
        let n = self.n.bits().saturating_sub(62) as i32;
        let d = self.d.bits().saturating_sub(62) as i32;
        let a = (self.n.magnitude() >> n as usize)
            .to_f64()
            .ok_or_else(domain)?;
        let b = (self.d.magnitude() >> d as usize)
            .to_f64()
            .ok_or_else(domain)?;
        let first = (n - d).clamp(-1000, 1000);
        let v = a / b * 2f64.powi(first) * 2f64.powi(n - d - first);
        if !v.is_finite() || v == 0. {
            return Err(domain());
        }
        Ok(if self.n.is_negative() { -v } else { v })
    }
}

pub(super) fn decimal(n: f64) -> String {
    if n == 0. {
        return "0".into();
    }
    if n.abs() >= 1e14 || n.abs() < 1e-8 {
        return format!("{n:.12e}");
    }
    format!("{n:.12}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

impl Value {
    pub(super) fn int(n: impl Into<BigInt>) -> Self {
        Exact(Rational::integer(n))
    }

    // Include nested containers and symbolic entries. A limit on the outer
    // length alone would permit exponential growth through Cartesian products.
    pub(super) fn cells(&self) -> usize {
        1 + match self {
            Vector(v) | Set(v) | List(v) => v.iter().map(Self::cells).sum::<usize>(),
            Matrix(rows) => rows.iter().flatten().map(Self::cells).sum(),
            Solution(v) => v.iter().map(|(_, v)| v.cells()).sum(),
            Interval(a, b) | Open(a, b, ..) => a.cells() + b.cells(),
            Literal(s) => s.len() / 32,
            Formula { expr, .. } => return symbolic::size(expr).0,
            _ => 0,
        }
    }
    pub(super) fn real(n: f64) -> Res<Self> {
        if n.is_finite() {
            Ok(Real(n))
        } else {
            Err(domain())
        }
    }
    pub(super) fn float(&self) -> Res<f64> {
        match self {
            Exact(r) => r.float(),
            Real(x) => Ok(*x),
            Infinity(s) => Ok(*s as f64 * f64::INFINITY),
            _ => Err(unsupported()),
        }
    }
    pub(super) fn integer(&self) -> Res<i64> {
        if let Exact(v) = self
            && v.d.is_one()
        {
            return v.n.to_i64().ok_or_else(|| Fault::limit("integer_range"));
        }
        Err(domain())
    }
    pub(super) fn index(&self) -> Res<usize> {
        usize::try_from(self.integer()?).map_err(|_| domain())
    }
    pub(super) fn scalar(&self) -> bool {
        matches!(
            self,
            Exact(_) | Real(_) | Infinity(_) | Formula { .. } | Complex(..)
        )
    }
    pub(super) fn zero(&self) -> bool {
        match self {
            Exact(r) => r.n.is_zero(),
            Real(x) => *x == 0.,
            Complex(x, y) => *x == 0. && *y == 0.,
            _ => false,
        }
    }

    pub(super) fn show(&self) -> String {
        let join = |v: &[Value]| v.iter().map(Value::show).collect::<Vec<_>>().join(", ");
        match self {
            Exact(r) => r.text(),
            Real(n) => decimal(*n),
            Infinity(s) => if *s < 0 { "-∞" } else { "∞" }.into(),
            Truth(b) => b.to_string(),
            Vector(v) => format!("⟨{}⟩", join(v)),
            Set(v) => format!("{{{}}}", join(v)),
            List(v) => format!("({})", join(v)),
            Literal(s) => literal::quote(s),
            Open(a, b, l, r) => format!(
                "{}{}, {}{}",
                if *l { "[" } else { "(" },
                a.show(),
                b.show(),
                if *r { "]" } else { ")" }
            ),
            Interval(a, b) => format!("[{}, {}]", a.show(), b.show()),
            Matrix(rows) => format!(
                "[{}]",
                rows.iter()
                    .map(|r| format!("[{}]", join(r)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Domain(s) => s.clone(),
            Formula { expr, .. } => symbolic::display(expr),
            Solution(vars) => vars
                .iter()
                .map(|(k, v)| format!("{k}={}", v.show()))
                .collect::<Vec<_>>()
                .join(", "),
            Complex(x, y) => {
                if *y == 0. {
                    decimal(*x)
                } else if *x == 0. {
                    format!("{}i", decimal(*y))
                } else {
                    format!(
                        "{}{}{}i",
                        decimal(*x),
                        if *y < 0. { "" } else { "+" },
                        decimal(*y)
                    )
                }
            }
        }
    }

    fn any(&self, check: fn(&Self) -> bool) -> bool {
        match self {
            Vector(v) | Set(v) | List(v) => v.iter().any(check),
            Interval(a, b) | Open(a, b, ..) => check(a) || check(b),
            Matrix(rows) => rows.iter().flatten().any(check),
            Solution(v) => v.iter().any(|(_, v)| check(v)),
            _ => false,
        }
    }
    pub(super) fn approximate(&self) -> bool {
        matches!(
            self,
            Real(_)
                | Complex(..)
                | Formula {
                    approximate: true,
                    ..
                }
        ) || self.any(Self::approximate)
    }
    pub(super) fn has_formula(&self) -> bool {
        matches!(self, Formula { .. }) || self.any(Self::has_formula)
    }

    pub(super) fn compare(&self, b: &Self) -> Res<Ordering> {
        if let (Exact(x), Exact(y)) = (self, b) {
            return Ok((&x.n * &y.d).cmp(&(&y.n * &x.d)));
        }
        self.float()?.partial_cmp(&b.float()?).ok_or_else(domain)
    }

    pub(super) fn neg(self) -> Res<Self> {
        match self {
            Exact(mut r) => {
                r.n = -r.n;
                Ok(Exact(r))
            }
            Real(n) => Ok(Real(-n)),
            Infinity(s) => Ok(Infinity(-s)),
            Complex(x, y) => Ok(Complex(-x, -y)),
            _ => Self::int(-1).binary("*", self),
        }
    }

    pub(super) fn binary(self, op: &str, b: Self) -> Res<Self> {
        if matches!(op, "*" | "×") && matches!((&self, &b), (Set(_), Set(_))) {
            return self.logic(op, b);
        }
        if matches!(
            op,
            "=" | "!="
                | "≡"
                | "≈"
                | "<"
                | ">"
                | "<="
                | ">="
                | "∈"
                | "∉"
                | "∋"
                | "∌"
                | "⊂"
                | "⊆"
                | "⊊"
                | "⊈"
                | "⊃"
                | "⊇"
                | "⊋"
                | "⊉"
                | "∪"
                | "∩"
                | "∖"
                | "△"
                | "⇒"
                | "⇔"
                | "∧"
                | "∨"
        ) {
            return self.logic(op, b);
        }
        if matches!(self, Matrix(_) | Vector(_)) || matches!(b, Matrix(_) | Vector(_)) {
            return self.linear(op, b);
        }
        if !self.scalar() || !b.scalar() {
            return Err(unsupported());
        }
        let op = if matches!(op, "×" | "·") { "*" } else { op };
        if op == "/" && b.zero() {
            return Err(Fault::undefined(crate::tr().division_zero()));
        }
        if op == "^" && b.zero() && self.zero() {
            return Err(Fault::undefined(crate::tr().undefined_power()));
        }
        if matches!(self, Formula { .. }) || matches!(b, Formula { .. }) {
            return symbolic::combine(self, op, b);
        }
        if matches!(self, Complex(..)) || matches!(b, Complex(..)) {
            return self.complex_op(op, b);
        }
        if matches!(self, Infinity(_)) || matches!(b, Infinity(_)) {
            return self.extended(op, b);
        }
        if let (Exact(x), Exact(y)) = (&self, &b) {
            if op != "^" || y.d.is_one() {
                return Ok(Exact(x.clone().apply(op, y.clone())?));
            }
            let d =
                y.d.to_usize()
                    .filter(|d| *d <= limits::EXPONENT as usize)
                    .ok_or_else(|| Fault::limit("evaluation_exponent"))?;
            return self.root(d)?.binary("^", Self::int(y.n.clone()));
        }
        let (x, y) = (self.float()?, b.float()?);
        Self::real(match op {
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" => x / y,
            "^" => x.powf(y),
            _ => return Err(unsupported()),
        })
    }

    fn extended(self, op: &str, b: Self) -> Res<Self> {
        let (x, y) = (self.float()?, b.float()?);
        match op {
            "/" if x.is_finite() => Ok(Self::int(0)),
            "+" | "-" | "*" | "/" => {
                let z = match op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    _ => x / y,
                };
                if z.is_nan() {
                    Err(domain())
                } else {
                    Ok(Infinity(z.signum() as i8))
                }
            }
            "^" if y.is_finite() && y < 0. => Ok(Self::int(0)),
            "^" if y > 0. && y.is_finite() && (x > 0. || y.fract() == 0.) => {
                Ok(Infinity(if x < 0. && y % 2. == 1. { -1 } else { 1 }))
            }
            "^" if x.is_finite() && x >= 0. && x != 1. => Ok(if (x < 1.) == (y > 0.) {
                Self::int(0)
            } else {
                Infinity(1)
            }),
            _ => Err(domain()),
        }
    }
    pub(super) fn root(self, d: usize) -> Res<Self> {
        if d == 0 {
            return Err(domain());
        }
        if d > limits::EXPONENT as usize {
            return Err(Fault::limit("evaluation_exponent"));
        }
        if matches!(self, Formula { .. }) {
            return symbolic::root(self, d);
        }
        if let Exact(v) = &self
            && let Some(r) = v.root(d as u32)?
        {
            return Ok(Exact(r));
        }
        let x = self.float()?;
        if x < 0. && d.is_multiple_of(2) {
            return Err(domain());
        }
        if x.is_infinite() {
            return Ok(self);
        }
        Self::real(x.signum() * x.abs().powf(1. / d as f64))
    }

    pub(super) fn factorial(self, step: usize) -> Res<Self> {
        let n = self.index()?;
        if n > limits::ITERATIONS {
            return Err(Fault::limit("iterations"));
        }
        let mut product = BigInt::one();
        for i in (2..=n).rev().step_by(step) {
            product *= i;
            if product.bits() > limits::COMPONENT_BITS {
                return Err(Fault::limit("component_bits"));
            }
        }
        Ok(Self::int(product))
    }

    pub(super) fn choose(self, rhs: Self) -> Res<Self> {
        let (n, k) = (self.index()?, rhs.index()?);
        if k > n {
            return Ok(Self::int(0));
        }
        let k = k.min(n - k);
        if k > limits::ITERATIONS {
            return Err(Fault::limit("iterations"));
        }
        let mut product = BigInt::one();
        for i in 1..=k {
            product = product * (n - k + i) / i;
            if product.bits() > limits::COMPONENT_BITS {
                return Err(Fault::limit("component_bits"));
            }
        }
        Ok(Self::int(product))
    }

    pub(super) fn complex(&self) -> Res<(f64, f64)> {
        if let Complex(x, y) = self {
            Ok((*x, *y))
        } else {
            Ok((self.float()?, 0.))
        }
    }

    pub(super) fn from_complex(a: f64, b: f64) -> Res<Self> {
        if !a.is_finite() || !b.is_finite() {
            return Err(domain());
        }
        Ok(Complex(a, b))
    }
    fn complex_op(self, op: &str, r: Self) -> Res<Self> {
        let (a, b) = self.complex()?;
        let (c, d) = r.complex()?;
        match op {
            "+" => Self::from_complex(a + c, b + d),
            "-" => Self::from_complex(a - c, b - d),
            "*" => Self::from_complex(a * c - b * d, b * c + a * d),
            "/" => Self::from_complex(
                (a * c + b * d) / (c * c + d * d),
                (b * c - a * d) / (c * c + d * d),
            ),
            "^" if d == 0. && c.fract() == 0. && c.abs() <= limits::EXPONENT as f64 => {
                let mut v = Self::int(1);
                for _ in 0..c.abs() as usize {
                    v = v.complex_op("*", self.clone())?;
                }
                if c < 0. {
                    Self::int(1).complex_op("/", v)
                } else {
                    Ok(v)
                }
            }
            _ => Err(unsupported()),
        }
    }
}
