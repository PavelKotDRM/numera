//! Numerical fallback with an explicit error test. The subdivision stack is
//! iterative, so nested integrals do not multiply native recursion depth.
use super::*;
use std::f64::consts::TAU;

#[derive(Clone, Copy)]
struct Sample {
    x: f64,
    y: f64,
}
struct Panel {
    a: Sample,
    m: Sample,
    b: Sample,
    tolerance: f64,
    level: u8,
}
fn simpson(a: Sample, m: Sample, b: Sample) -> f64 {
    (b.x - a.x) * (a.y + 4. * m.y + b.y) / 6.
}
fn adaptive(a: f64, b: f64, mut f: impl FnMut(f64) -> Res<f64>) -> Res<f64> {
    if a == b {
        return Ok(0.);
    }
    let mut sample = |x: f64| -> Res<Sample> {
        let y = f(x)?;
        if !y.is_finite() {
            return Err(convergence());
        }
        Ok(Sample { x, y })
    };
    let mut sum = 0.;
    let mut panels = vec![];
    let mut left = sample(a)?;
    for i in 1..=8 {
        let right = sample(if i == 8 {
            b
        } else {
            a + (b - a) * i as f64 / 8.
        })?;
        let mid = sample((left.x + right.x) / 2.)?;
        let tol = 1e-10 * (1. + simpson(left, mid, right).abs()) / 8.;
        panels.push(Panel {
            a: left,
            m: mid,
            b: right,
            tolerance: tol,
            level: 0,
        });
        left = right;
    }
    while let Some(Panel {
        a,
        m,
        b,
        tolerance,
        level,
    }) = panels.pop()
    {
        let l = sample((a.x + m.x) / 2.)?;
        let r = sample((m.x + b.x) / 2.)?;
        let fine = simpson(a, l, m) + simpson(m, r, b);
        let delta = fine - simpson(a, m, b);
        if delta.abs() <= 15. * tolerance {
            sum += fine + delta / 15.;
        } else if level >= 22 {
            return Err(convergence());
        } else {
            panels.push(Panel {
                a,
                m: l,
                b: m,
                tolerance: tolerance / 2.,
                level: level + 1,
            });
            panels.push(Panel {
                a: m,
                m: r,
                b,
                tolerance: tolerance / 2.,
                level: level + 1,
            });
        }
    }
    if !sum.is_finite() {
        return Err(convergence());
    }
    Ok(sum)
}

// Gauss–Legendre nodes on [-1,1]. Newton iterations start at the cosine
// estimates. Only even orders and the first half of the roots are needed.
fn gauss(n: usize) -> Res<Vec<(f64, f64)>> {
    let mut samples = Vec::with_capacity(n);
    for i in 1..=n / 2 {
        let mut t = (std::f64::consts::PI * (i as f64 - 0.25) / (n as f64 + 0.5)).cos();
        for _ in 0..16 {
            let (mut last, mut p) = (1., t);
            for k in 2..=n {
                let degree = k as f64;
                (last, p) = (
                    p,
                    ((2. * degree - 1.) * t * p - (degree - 1.) * last) / degree,
                );
            }
            let slope = n as f64 * (last - t * p) / (1. - t * t);
            let delta = p / slope;
            if delta.abs() < 2e-15 {
                let weight = 2. / ((1. - t * t) * slope * slope);
                samples.extend([(-t, weight), (t, weight)]);
                break;
            }
            t -= delta;
        }
    }
    if samples.len() != n {
        return Err(convergence());
    }
    Ok(samples)
}

impl Engine<'_> {
    pub(super) fn quadrature_box(
        &mut self,
        expr: &Expr,
        axes: &[String],
        ranges: &[(Expr, Expr)],
    ) -> Res<Value> {
        let mut bounds = vec![];
        for (a, b) in ranges {
            let (a, b) = (self.eval(a)?.float()?, self.eval(b)?.float()?);
            if !a.is_finite() || !b.is_finite() {
                return Err(unsupported());
            }
            bounds.push(((a + b) * 0.5, (b - a) * 0.5));
        }
        let mut last = None::<f64>;
        for n in [4, 8, 12, 16] {
            let integral = self.tensor_rule(expr, axes, &bounds, &gauss(n)?)?;
            if last.is_some_and(|v| (integral - v).abs() <= 1e-10 * (1. + integral.abs())) {
                return Value::real(integral);
            }
            last = Some(integral);
        }
        Err(convergence())
    }

    fn tensor_rule(
        &mut self,
        expr: &Expr,
        axes: &[String],
        bounds: &[(f64, f64)],
        samples: &[(f64, f64)],
    ) -> Res<f64> {
        let Some((x, rest)) = axes.split_first() else {
            return self.eval(expr)?.float();
        };
        let (mid, scale) = bounds[0];
        let mut total = 0.;
        for &(t, w) in samples {
            let value = self.scoped([(x.clone(), Real(mid + scale * t))], |this| {
                this.tensor_rule(expr, rest, &bounds[1..], samples)
            })?;
            total += w * value;
        }
        Ok(scale * total)
    }

    pub(super) fn quadrature(&mut self, expr: &Expr, x: &str, a: f64, b: f64) -> Res<Value> {
        if a == b && !a.is_finite() {
            return Err(domain());
        }
        if a > b {
            return self.quadrature(expr, x, b, a)?.neg();
        }
        let sinc = poles::sinc_argument(expr);
        let mut f = |v: f64| {
            if let Some(arg) = sinc {
                let z = self.at(arg, x, Real(v))?.float()?;
                return Ok(if z == 0. { 1. } else { z.sin() / z });
            }
            self.at(expr, x, Real(v))?.float()
        };
        let value = if a.is_finite() && b.is_finite() {
            adaptive(a, b, &mut f)?
        } else {
            let mut half = |base: f64, d: f64| {
                adaptive(0., 1., |t| {
                    if t == 1. {
                        return Ok(0.);
                    }
                    let u = 1. / (1. - t);
                    f(base + d * t * u).map(|y| y * u * u)
                })
            };
            if a.is_finite() {
                half(a, 1.)?
            } else if b.is_finite() {
                half(b, -1.)?
            } else {
                half(0., -1.)? + half(0., 1.)?
            }
        };
        Value::real(value)
    }

    pub(super) fn contour(
        &mut self,
        lower: Option<&Expr>,
        upper: Option<&Expr>,
        body: &Expr,
        ds: &[String],
    ) -> Res<Value> {
        let err = || Fault::unsupported(crate::tr().math_contour());
        let [v] = ds else { return Err(bounds()) };
        if upper.is_some() {
            return Err(bounds());
        }
        let mut path = None;
        let mut radius = None;
        match lower.map(strip) {
            Some(Expr::Binary { op, left, right })
                if op == "="
                    && matches!(&**left,Expr::Call{name,arg} if name=="abs" && matches!(&**arg,Expr::Identifier{name} if name==v)) =>
            {
                let r = self.eval(right)?.float()?;
                if !r.is_finite() || r <= 0. {
                    return Err(domain());
                }
                radius = Some(r)
            }
            Some(Expr::Identifier { name }) => path = self.defs.get(name).cloned(),
            None => path = self.defs.get("C").cloned(),
            _ => return Err(err()),
        }
        if radius.is_none() && path.is_none() {
            if self.polynomial(body, v).is_ok() {
                return Ok(Value::int(0));
            }
            return Err(err());
        }
        let mut param = String::new();
        let mut curve = vec![];
        let mut velocity = vec![];
        if let Some(def) = path {
            let [t]: [String; 1] = def.parameters.try_into().map_err(|_| err())?;
            param = t;
            let Expr::Collection { items, .. } = def.expr else {
                return Err(err());
            };
            if !matches!(items.len(), 2 | 3) {
                return Err(dimensions());
            }
            for e in &items {
                let a = self.at(e, &param, Real(0.))?.float()?;
                let b = self.at(e, &param, Real(TAU))?.float()?;
                if !a.is_finite() || !b.is_finite() || (a - b).abs() > 1e-10 * (1. + a.abs()) {
                    return Err(err());
                }
                velocity.push(self.derive(e, &param)?);
            }
            curve = items;
        }
        let coords = if self.coordinates.is_empty() {
            vec!["x".into(), "y".into(), "z".into()]
        } else {
            self.coordinates.clone()
        };
        let mut sample = |t: f64| -> Res<(f64, f64)> {
            let (point, speed) = if let Some(r) = radius {
                let (s, c) = t.sin_cos();
                (
                    vec![Real(r * c), Real(r * s)],
                    vec![Real(-r * s), Real(r * c)],
                )
            } else {
                let mut values = |items: &[Expr]| {
                    items
                        .iter()
                        .map(|e| self.at(e, &param, Real(t)))
                        .collect::<Res<Vec<_>>>()
                };
                (values(&curve)?, values(&velocity)?)
            };
            let mut bound = coords
                .iter()
                .cloned()
                .zip(point.clone())
                .collect::<Vec<_>>();
            let complex = v == "z" && point.len() == 2;
            if complex {
                bound.push((v.clone(), Complex(point[0].float()?, point[1].float()?)));
            }
            let y = self.scoped(bound, |this| this.eval(body))?;
            if matches!(y, Vector(_)) {
                return y.binary("·", Vector(speed))?.complex();
            }
            if complex {
                let dz = Complex(speed[0].float()?, speed[1].float()?);
                return y.binary("*", dz)?.complex();
            }
            if v == "s" {
                return y.binary("*", Vector(speed).norm()?)?.complex();
            }
            let i = coords.iter().position(|k| k == v).ok_or_else(err)?;
            y.binary("*", speed.get(i).ok_or_else(err)?.clone())?
                .complex()
        };
        let re = adaptive(0., TAU, |t| sample(t).map(|z| z.0))?;
        let im = if v == "z" {
            adaptive(0., TAU, |t| sample(t).map(|z| z.1))?
        } else {
            0.
        };
        let clean = |x: f64| if x.abs() < 1e-12 { 0. } else { x };
        Value::from_complex(clean(re), clean(im))
    }
}
