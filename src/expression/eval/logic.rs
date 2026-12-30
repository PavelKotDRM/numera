use super::*;
use Value::*;

impl Value {
    pub(super) fn constant(s: &str) -> Res<Self> {
        match s {
            "∞" => Ok(Infinity(1)),
            "ⅈ" => Ok(Complex(0., 1.)),
            "⊤" => Ok(Truth(true)),
            "⊥" => Ok(Truth(false)),
            "∅" => Ok(Set(vec![])),
            "ℝ" | "ℚ" | "ℂ" | "ℕ" | "ℤ" | "ℙ" | "ℍ" => Ok(Domain(s.into())),
            _ => Err(unsupported()),
        }
    }

    pub(super) fn truth(&self) -> Res<bool> {
        if let Truth(t) = self {
            Ok(*t)
        } else {
            Err(unsupported())
        }
    }

    pub(super) fn equals(&self, other: &Self) -> Res<bool> {
        Ok(match (self, other) {
            (Set(a), Set(b)) => a.len() == b.len() && other.contains_all(a)?,
            (Real(_), Exact(_)) | (Exact(_), Real(_)) => self.compare(other)? == Ordering::Equal,
            (Complex(..), v) | (v, Complex(..)) if v.scalar() => {
                self.complex()? == other.complex()?
            }
            _ => self == other,
        })
    }

    pub(super) fn set(items: Vec<Self>) -> Res<Self> {
        let mut set = Vec::<Self>::new();
        'outer: for item in items {
            if set.len() >= limits::NODES {
                return Err(Fault::limit("nodes"));
            }
            for prev in &set {
                if prev.equals(&item)? {
                    continue 'outer;
                }
            }
            set.push(item);
        }
        Ok(Set(set))
    }

    fn contains(&self, x: &Self) -> Res<bool> {
        match self {
            Set(items) | List(items) => {
                for item in items {
                    if item.equals(x)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            Interval(a, b) => Ok(a.compare(x)?.is_le() && b.compare(x)?.is_ge()),
            Open(a, b, l, r) => Ok((if *l {
                a.compare(x)?.is_le()
            } else {
                a.compare(x)?.is_lt()
            }) && (if *r {
                b.compare(x)?.is_ge()
            } else {
                b.compare(x)?.is_gt()
            })),
            Domain(name) => match name.as_str() {
                "ℝ" => Ok(matches!(x, Exact(_) | Real(_))),
                "ℂ" | "ℍ" => Ok(matches!(x, Exact(_) | Real(_) | Complex(..))),
                "ℚ" => {
                    if matches!(x, Real(_)) {
                        Err(unsupported())
                    } else {
                        Ok(matches!(x, Exact(_)))
                    }
                }
                "ℕ" | "ℤ" => {
                    Ok(matches!(x,Exact(n) if n.d.is_one() && (name=="ℤ" || n.n.is_positive())))
                }
                "ℙ" => {
                    let Ok(n) = x.index() else { return Ok(false) };
                    if n > limits::ITERATIONS.pow(2) {
                        return Err(Fault::limit("iterations"));
                    }
                    Ok(n >= 2 && !(2..=n.isqrt()).any(|i| n % i == 0))
                }
                _ => Err(unsupported()),
            },
            _ => Err(unsupported()),
        }
    }

    fn contains_all(&self, items: &[Self]) -> Res<bool> {
        for item in items {
            if !self.contains(item)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn endpoints(&self) -> Option<(&Value, &Value, bool, bool)> {
        match self {
            Interval(a, b) => Some((a, b, true, true)),
            Open(a, b, l, r) => Some((a, b, *l, *r)),
            _ => None,
        }
    }
    pub(super) fn interval(a: Value, b: Value, left: bool, right: bool) -> Res<Self> {
        match a.compare(&b)? {
            Ordering::Greater => Ok(Set(vec![])),
            Ordering::Equal if !left || !right => Ok(Set(vec![])),
            _ if left && right => Ok(Interval(Box::new(a), Box::new(b))),
            _ => Ok(Open(Box::new(a), Box::new(b), left, right)),
        }
    }
    fn subset(&self, other: &Self) -> Res<bool> {
        if let Set(a) = self {
            return other.contains_all(a);
        }
        if let (Domain(a), Domain(b)) = (self, other) {
            let rank = |s: &str| {
                ["ℙ", "ℕ", "ℤ", "ℚ", "ℝ", "ℂ", "ℍ"]
                    .iter()
                    .position(|&n| n == s)
            };
            return Ok(rank(a) <= rank(b));
        }
        if let (Some((a, b, l, r)), Some((c, d, p, q))) = (self.endpoints(), other.endpoints()) {
            let (lo, hi) = (a.compare(c)?, b.compare(d)?);
            return Ok(a.compare(b)?.is_gt()
                || (lo.is_gt() || lo.is_eq() && (!l || p))
                    && (hi.is_lt() || hi.is_eq() && (!r || q)));
        }
        if let (Some((a, b, _, _)), Domain(name)) = (self.endpoints(), other) {
            return Ok(match a.compare(b)? {
                Ordering::Greater => true,
                Ordering::Equal => other.contains(a)?,
                Ordering::Less => matches!(name.as_str(), "ℝ" | "ℂ" | "ℍ"),
            });
        }
        if let (Domain(_), Interval(..) | Open(..) | Set(_)) = (self, other) {
            return Ok(false);
        }
        Err(unsupported())
    }

    fn set_operation(&self, op: &str, rhs: &Self) -> Res<Self> {
        let union = op == "∪";
        if let Set(items) = self {
            if union {
                if rhs.contains_all(items)? {
                    return Ok(rhs.clone());
                }
                return Err(unsupported());
            }
            let mut selected = vec![];
            for v in items {
                if rhs.contains(v)? == (op == "∩") {
                    selected.push(v.clone());
                }
            }
            return Ok(Set(selected));
        }
        if op == "∖" {
            return if self.subset(rhs)? {
                Ok(Set(vec![]))
            } else {
                Err(unsupported())
            };
        }
        if matches!(rhs, Set(_)) {
            return rhs.set_operation(op, self);
        }
        if self.subset(rhs)? {
            return Ok(if union { rhs } else { self }.clone());
        }
        if rhs.subset(self)? {
            return Ok(if union { self } else { rhs }.clone());
        }
        if let (Some((a, b, l, r)), Some((c, d, p, q))) = (self.endpoints(), rhs.endpoints()) {
            if a.compare(c)?.is_gt() {
                return rhs.set_operation(op, self);
            }
            let touch = b.compare(c)?;
            if touch.is_lt() || touch.is_eq() && !(r || p) {
                return if union {
                    Err(unsupported())
                } else {
                    Ok(Set(vec![]))
                };
            }
            if union {
                let lc = l || (a.compare(c)?.is_eq() && p);
                let rc = q || (b.compare(d)?.is_eq() && r);
                return Self::interval(a.clone(), d.clone(), lc, rc);
            }
            if touch.is_eq() {
                return Ok(Set(if p && r { vec![b.clone()] } else { vec![] }));
            }
            let lc = p && (a.compare(c)?.is_ne() || l);
            let rc = r && (b.compare(d)?.is_ne() || q);
            return Self::interval(c.clone(), b.clone(), lc, rc);
        }
        Err(unsupported())
    }

    pub(super) fn logic(self, op: &str, b: Self) -> Res<Self> {
        Ok(Truth(match op {
            "=" | "≡" => self.equals(&b)?,
            "!=" => !self.equals(&b)?,
            "≈" => {
                let (x, y) = (self.float()?, b.float()?);
                x == y
                    || (x.is_finite()
                        && y.is_finite()
                        && (x - y).abs() <= 1e-10 * x.abs().max(y.abs()).max(1.))
            }
            "<" => self.compare(&b)?.is_lt(),
            ">" => self.compare(&b)?.is_gt(),
            "<=" => self.compare(&b)?.is_le(),
            ">=" => self.compare(&b)?.is_ge(),
            "⇒" => !self.truth()? || b.truth()?,
            "⇔" => self.truth()? == b.truth()?,
            "∧" => self.truth()? && b.truth()?,
            "∨" => self.truth()? || b.truth()?,
            "∈" => b.contains(&self)?,
            "∉" => !b.contains(&self)?,
            "∋" => self.contains(&b)?,
            "∌" => !self.contains(&b)?,
            "⊂" | "⊊" => self.subset(&b)? && !self.equals(&b)?,
            "⊃" | "⊋" => b.subset(&self)? && !self.equals(&b)?,
            "⊆" => self.subset(&b)?,
            "⊈" => !self.subset(&b)?,
            "⊇" => b.subset(&self)?,
            "⊉" => !b.subset(&self)?,
            "∪" | "∩" | "∖" | "△" | "×" | "*" => {
                let (Set(lhs), Set(rhs)) = (&self, &b) else {
                    if matches!(op, "∪" | "∩" | "∖")
                        && matches!(self, Set(_) | Interval(..) | Open(..) | Domain(_))
                        && matches!(b, Set(_) | Interval(..) | Open(..) | Domain(_))
                    {
                        return self.set_operation(op, &b);
                    }
                    return Err(unsupported());
                };
                if matches!(op, "×" | "*") {
                    let cells = 1
                        + lhs.len() * rhs.len()
                        + (self.cells() - 1) * rhs.len()
                        + (b.cells() - 1) * lhs.len();
                    if cells > limits::SYMBOLIC_NODES {
                        return Err(Fault::limit("symbolic_nodes"));
                    }
                }
                let mut out = vec![];
                for item in lhs {
                    if matches!(op, "×" | "*") {
                        for v in rhs {
                            if out.len() >= limits::NODES {
                                return Err(Fault::limit("nodes"));
                            }
                            out.push(Vector(vec![item.clone(), v.clone()]));
                        }
                    } else if op == "∪" || b.contains(item)? == (op == "∩") {
                        out.push(item.clone());
                    }
                }
                if op == "∪" || op == "△" {
                    for item in rhs {
                        if !self.contains(item)? {
                            out.push(item.clone());
                        }
                    }
                }
                return Self::set(out);
            }
            _ => return Err(unsupported()),
        }))
    }
}

impl Engine<'_> {
    pub(super) fn quantify(&mut self, op: &str, binding: &Expr, body: &Expr) -> Res<Value> {
        let Expr::Binary {
            op: relation,
            left,
            right,
        } = binding
        else {
            return Err(bounds());
        };
        let Expr::Identifier { name } = left.as_ref() else {
            return Err(bounds());
        };
        if relation != "∈" {
            return Err(bounds());
        }
        let domain = self.eval(right)?;
        if let Domain(set) = &domain {
            return self.prove(op, name, set, body);
        }
        let (Set(values) | List(values)) = domain else {
            return Err(bounds());
        };
        let n = values.len();
        let mut count = 0;
        for v in values {
            let yes = self
                .scoped([(name.clone(), v)], |this| this.eval(body))?
                .truth()?;
            if yes {
                count += 1;
            }
            match op {
                "∀" if !yes => return Ok(Truth(false)),
                "∃" | "∄" if yes => return Ok(Truth(op == "∃")),
                "∃!" if count > 1 => return Ok(Truth(false)),
                _ => {}
            }
        }
        Ok(Truth(match op {
            "∀" => count == n,
            "∃" => count > 0,
            "∃!" => count == 1,
            "∄" => count == 0,
            _ => return Err(unsupported()),
        }))
    }

    // Decide degree-two predicates algebraically. For discrete domains
    // extrema occur next to the vertex, or at the boundary of the domain.
    fn prove(&mut self, quant: &str, name: &str, set: &str, body: &Expr) -> Res<Value> {
        let Expr::Binary { op, left, right } = symbolic::strip(body) else {
            return Err(unsupported());
        };
        if matches!(op.as_str(), "∈" | "∉")
            && matches!(left.as_ref(), Expr::Identifier { name: v } if v == name)
            && !symbolic::depends(right, name)
            && let other @ Domain(_) = self.eval(right)?
        {
            // The supported number domains are nested with infinite
            // intersections. The complement between distinct ranks is infinite.
            let subset = Domain(set.into()).subset(&other)?;
            return decide(
                quant,
                if op == "∈" {
                    (subset, true, false)
                } else {
                    (false, !subset, false)
                },
            );
        }
        if !matches!(set, "ℝ" | "ℚ" | "ℤ" | "ℕ")
            || !matches!(op.as_str(), "=" | "!=" | ">" | "<" | ">=" | "<=")
        {
            return Err(unsupported());
        }
        // Validate both sides before subtraction. Simplifying f(x)-f(x)
        // first would erase any excluded points of a non-polynomial f.
        let lhs = self.polynomial(left, name)?;
        let rhs = self.polynomial(right, name)?;
        let mut p = self.poly_op(lhs, "-", rhs)?;
        if p.len() > 3 || p.iter().any(|v| !matches!(v, Exact(_))) {
            return Err(unsupported());
        }
        p.resize(3, Value::int(0));
        let [c, b, a]: [Value; 3] = p.try_into().map_err(|_| unsupported())?;
        let zero = Value::int(0);
        let facts = if a.zero() && b.zero() {
            let t = c.logic(op, zero)?.truth()?;
            (t, t, false)
        } else if a.zero() {
            if matches!(op.as_str(), "=" | "!=") {
                let root = c.neg()?.binary("/", b)?;
                roots(op, usize::from(Domain(set.into()).contains(&root)?))
            } else if set == "ℕ" {
                let first = b.clone().binary("+", c)?;
                let second = first
                    .clone()
                    .binary("+", b.clone())?
                    .logic(op, zero.clone())?
                    .truth()?;
                let first = first.logic(op, zero.clone())?.truth()?;
                let later = b.logic(op, zero)?.truth()?;
                (first && later, first || later, first && !second)
            } else {
                (false, true, false)
            }
        } else {
            quadratic(set, op, a, b, c)?
        };
        decide(quant, facts)
    }
}

// Each predicate has three independent facts: all, some, exactly one.
fn decide(quant: &str, (all, some, unique): (bool, bool, bool)) -> Res<Value> {
    Ok(Truth(match quant {
        "∀" => all,
        "∃" => some,
        "∄" => !some,
        "∃!" => unique,
        _ => return Err(unsupported()),
    }))
}

fn roots(op: &str, n: usize) -> (bool, bool, bool) {
    if op == "=" {
        (false, n != 0, n == 1)
    } else {
        (n == 0, true, false)
    }
}

fn quadratic(set: &str, op: &str, a: Value, b: Value, c: Value) -> Res<(bool, bool, bool)> {
    let zero = Value::int(0);
    let positive = a.compare(&zero)?.is_gt();
    let outside = positive == op.starts_with('>');
    let equal = matches!(op, "=" | "!=");
    if !equal && matches!(set, "ℤ" | "ℕ") {
        let twice = Value::int(2).binary("*", a.clone())?;
        let Exact(vertex) = b.clone().neg()?.binary("/", twice)? else {
            return Err(unsupported());
        };
        let mut floor = vertex.n.div_floor(&vertex.d);
        if set == "ℕ" && floor < BigInt::one() {
            floor = BigInt::one()
        }
        // If only one integer satisfies an inward-facing inequality it must
        // be a nearest integer. Check the two neighbours for uniqueness.
        let mut count = 0;
        for offset in -1..=2 {
            let x = &floor + BigInt::from(offset);
            if set == "ℕ" && !x.is_positive() {
                continue;
            }
            let x = Value::int(x);
            let value = a
                .clone()
                .binary("*", x.clone())?
                .binary("+", b.clone())?
                .binary("*", x)?
                .binary("+", c.clone())?;
            if value.logic(op, zero.clone())?.truth()? {
                count += 1
            }
        }
        let tested = if set == "ℕ" && floor.is_one() { 3 } else { 4 };
        return Ok((
            outside && count == tested,
            outside || count != 0,
            !outside && count == 1,
        ));
    }
    let disc = b
        .clone()
        .binary("*", b.clone())?
        .binary("-", Value::int(4).binary("*", a.clone())?.binary("*", c)?)?;
    let sign = disc.compare(&zero)?;
    if equal {
        if sign.is_lt() {
            return Ok(roots(op, 0));
        }
        if set == "ℝ" {
            return Ok(roots(op, if sign.is_eq() { 1 } else { 2 }));
        }
        let Exact(d) = disc else {
            return Err(unsupported());
        };
        let Some(sqrt) = d.root(2)? else {
            return Ok(roots(op, 0));
        };
        let twice = Value::int(2).binary("*", a)?;
        let mut n = 0;
        for sign_op in ["+", "-"] {
            let root = b
                .clone()
                .neg()?
                .binary(sign_op, Exact(sqrt.clone()))?
                .binary("/", twice.clone())?;
            n += usize::from(Domain(set.into()).contains(&root)?);
            if sign.is_eq() {
                break;
            }
        }
        return Ok(roots(op, n));
    }
    let inclusive = op.ends_with('=');
    let all = outside && (sign.is_lt() || inclusive && sign.is_eq());
    let some = outside || sign.is_gt() || inclusive && sign.is_eq();
    Ok((all, some, !outside && inclusive && sign.is_eq()))
}
