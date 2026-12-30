//! A deliberately small exact evaluator. No expression is delegated to a shell or runtime.
use super::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

struct Rational {
    n: BigInt,
    d: BigInt,
}

impl Rational {
    fn new(mut n: BigInt, mut d: BigInt) -> Res<Self> {
        if d.is_zero() {
            return Err(Fault::undefined(crate::tr().division_zero()));
        }
        if d.is_negative() {
            n = -n;
            d = -d;
        }
        let g = n.gcd(&d);
        n /= &g;
        d /= &g;
        if n.bits().max(d.bits()) > limits::COMPONENT_BITS {
            return Err(Fault::limit("component_bits"));
        }
        Ok(Self { n, d })
    }
    fn literal(job: &Job, s: &str) -> Res<Self> {
        let v = Number::parse(s, job.lang, job.mode, false)?;
        let d = BigInt::from(10).pow(v.fraction.len() as u32);
        let n = format!("{}{}", v.whole, v.fraction)
            .parse::<BigInt>()
            .map_err(|_| Fault::format(crate::tr().invalid_literal()))?;
        Self::new(n, d)
    }

    fn apply(self, op: &str, r: Self) -> Res<Self> {
        match op {
            "+" => Self::new(self.n * &r.d + r.n * &self.d, self.d * r.d),
            "-" => Self::new(self.n * &r.d - r.n * &self.d, self.d * r.d),
            "*" => Self::new(self.n * r.n, self.d * r.d),
            "/" => Self::new(self.n * r.d, self.d * r.n),
            "^" => {
                if !r.d.is_one() || r.n.is_negative() {
                    return Err(Fault::unsupported(crate::tr().positive_exponent()));
                }
                let p =
                    r.n.to_u32()
                        .filter(|p| *p <= limits::EXPONENT)
                        .ok_or_else(|| Fault::limit("evaluation_exponent"))?;
                if p == 0 && self.n.is_zero() {
                    return Err(Fault::undefined(crate::tr().undefined_power()));
                }
                // Components are already relatively prime. Reject excessive powers before allocating.
                let bits = self.n.bits().max(self.d.bits());
                if bits.saturating_sub(1) * u64::from(p) >= limits::COMPONENT_BITS {
                    return Err(Fault::limit("component_bits"));
                }
                Self::new(self.n.pow(p), self.d.pow(p))
            }
            _ => Err(Fault::unsupported(crate::tr().no_comparisons())),
        }
    }

    fn evaluate(job: &Job, node: &Expr) -> Res<Self> {
        job.budget.check()?;
        match node {
            Expr::Number { literal } => Self::literal(job, literal),
            Expr::Unary { op, arg } => {
                let mut val = Self::evaluate(job, arg)?;
                if op == "-" {
                    val.n = -val.n;
                }
                Ok(val)
            }
            Expr::Group { arg } => Self::evaluate(job, arg),
            Expr::Binary { left, op, right } => {
                Self::evaluate(job, left)?.apply(op, Self::evaluate(job, right)?)
            }
            Expr::Fraction {
                numerator,
                denominator,
            } => Self::evaluate(job, numerator)?.apply("/", Self::evaluate(job, denominator)?),
            _ => Err(Fault::unsupported(crate::tr().rational_only())),
        }
    }
}

pub(super) fn evaluate(job: &Job, node: &Expr) -> Res<String> {
    let r = Rational::evaluate(job, node)?;
    if r.d.is_one() {
        Ok(r.n.to_string())
    } else {
        Ok(format!("{}/{}", r.n, r.d))
    }
}
