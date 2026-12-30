//! Evaluate finite binding domains with lexical scoping and a joint size
//! bound for all produced cells. Domains are data, never Rust predicates.
use super::*;

struct Bound<'a> {
    names: Vec<String>,
    domains: Vec<&'a Expr>,
    tests: Vec<&'a Expr>,
    lo: Option<&'a Expr>,
    hi: Option<&'a Expr>,
    bodies: Vec<&'a Expr>,
}

impl<'a> Bound<'a> {
    fn condition(&mut self, t: &'a Expr) {
        match t {
            Expr::Group { arg } => self.condition(arg),
            Expr::Binary { op, left, right } if op == "∧" => {
                self.condition(left);
                self.condition(right);
            }
            Expr::Binary { op, left, right }
                if op == "∈"
                    && self.domains.len() < self.names.len()
                    && identifier(left).ok().as_ref() == self.names.get(self.domains.len()) =>
            {
                self.domains.push(right)
            }
            _ => self.tests.push(t),
        }
    }

    fn parse(items: &'a [Expr]) -> Res<Self> {
        let mut b = Self {
            names: vec![],
            domains: vec![],
            tests: vec![],
            lo: None,
            hi: None,
            bodies: vec![],
        };
        for (i, item) in items.iter().enumerate() {
            if let Some([id]) = args(item, "bvar") {
                let name = identifier(id)?;
                if b.names.contains(&name) {
                    return Err(domain());
                }
                b.names.push(name);
            } else if let Some([q]) = args(item, "domainofapplication") {
                b.domains.push(q)
            } else if let Some([t]) = args(item, "condition") {
                b.condition(t)
            } else if let Some([lo]) = args(item, "lowlimit") {
                if b.lo.replace(lo).is_some() {
                    return Err(bounds());
                }
            } else if let Some([hi]) = args(item, "uplimit") {
                if b.hi.replace(hi).is_some() {
                    return Err(bounds());
                }
            } else if matches!(
                item,
                Expr::Collection {
                    kind: CollectionKind::Interval,
                    ..
                }
            ) && !b.names.is_empty()
                && b.bodies.is_empty()
                && b.domains.is_empty()
                && i + 1 < items.len()
            {
                b.domains.push(item)
            } else {
                b.bodies.push(item)
            }
        }
        Ok(b)
    }
    fn enumerate(&self, engine: &mut Engine<'_>) -> Res<Vec<Vec<Value>>> {
        let mut pools = vec![];
        if let (Some(a), Some(b)) = (self.lo, self.hi) {
            if !self.domains.is_empty() {
                return Err(unsupported());
            }
            pools.push(ints(engine.eval(a)?, engine.eval(b)?)?)
        } else if self.lo.is_some() || self.hi.is_some() {
            return Err(bounds());
        } else {
            for d in &self.domains {
                pools.push(match engine.eval(d)? {
                    Set(x) | Vector(x) | List(x) => x,
                    Interval(a, b) => ints(*a, *b)?,
                    _ => return Err(unsupported()),
                })
            }
        }
        if pools.is_empty() {
            return Err(bounds());
        }
        if pools.len() != 1 && pools.len() != self.names.len() {
            return Err(dimensions());
        }
        let mut n = 1usize;
        let mut cells = 0;
        // Check the Cartesian size before duplicating a common domain.
        for i in 0..self.names.len() {
            let v = &pools[i % pools.len()];
            cells += v.iter().map(Value::cells).sum::<usize>();
            if cells > limits::ITERATIONS {
                return Err(Fault::limit("iterations"));
            }
            n = n.saturating_mul(v.len());
            if n > limits::ITERATIONS {
                return Err(Fault::limit("iterations"));
            }
        }
        if pools.len() == 1 && self.names.len() > 1 {
            pools.resize(self.names.len(), pools[0].clone())
        }
        Ok(pools)
    }
}
fn ints(a: Value, b: Value) -> Res<Vec<Value>> {
    let (a, b) = (a.integer()?, b.integer()?);
    if b >= a && a.abs_diff(b) >= limits::ITERATIONS as u64 {
        return Err(Fault::limit("iterations"));
    }
    Ok((a..=b).map(Value::int).collect())
}
impl Engine<'_> {
    pub(super) fn restricted(&mut self, items: &[Expr], values: Vec<Value>) -> Res<Value> {
        let b = Bound::parse(items)?;
        let [body] = b.bodies.as_slice() else {
            return Err(domain());
        };
        if values.len() != b.names.len() || b.domains.len() > 1 && b.domains.len() != values.len() {
            return Err(dimensions());
        }
        for (i, v) in values.iter().enumerate() {
            if let Some(d) = b.domains.get(i).or_else(|| b.domains.first())
                && !v.clone().binary("∈", self.eval(d)?)?.truth()?
            {
                return Err(domain());
            }
            if let Some(a) = b.lo
                && v.compare(&self.eval(a)?)?.is_lt()
            {
                return Err(domain());
            }
            if let Some(a) = b.hi
                && v.compare(&self.eval(a)?)?.is_gt()
            {
                return Err(domain());
            }
        }
        self.scoped(b.names.into_iter().zip(values), |this| {
            for test in b.tests {
                if !this.eval(test)?.truth()? {
                    return Err(domain());
                }
            }
            this.eval(body)
        })
    }

    pub(super) fn construct(&mut self, name: &str, items: &[Expr]) -> Res<Value> {
        let (op, items) = match (name, items) {
            ("over", [Expr::Text { text }, rest @ ..]) => (text.as_str(), rest),
            ("sumOver", _) => ("plus", items),
            ("productOver", _) => ("times", items),
            ("existsOver", _) => ("or", items),
            ("forallOver", _) => ("and", items),
            _ => (name, items),
        };
        let b = Bound::parse(items)?;
        let mut results = vec![];
        let mut cells = 1;
        let mut cols = 0;
        if b.names.is_empty() {
            for domain in b.domains {
                let val = self.eval(domain)?;
                cells += val.cells();
                if cells > limits::SYMBOLIC_NODES {
                    return Err(Fault::limit("symbolic_nodes"));
                }
                results.extend(values(val)?)
            }
            for body in b.bodies {
                let val = self.eval(body)?;
                cells += val.cells();
                if cells > limits::SYMBOLIC_NODES {
                    return Err(Fault::limit("symbolic_nodes"));
                }
                results.push(val)
            }
            if !b.tests.is_empty() || b.lo.is_some() || b.hi.is_some() {
                return Err(unsupported());
            }
        } else {
            let pools = b.enumerate(self)?;
            let n = pools.iter().map(Vec::len).product::<usize>();
            if op == "matrixBuilder" && pools.len() == 2 {
                cols = pools[1].len()
            }
            for i in 0..n {
                self.step()?;
                let mut k = i;
                let mut row = vec![];
                for pool in pools.iter().rev() {
                    row.push(pool[k % pool.len()].clone());
                    k /= pool.len()
                }
                row.reverse();
                let params = b.names.iter().cloned().zip(row.iter().cloned());
                let value = self.scoped(params, |this| {
                    for test in &b.tests {
                        if !this.eval(test)?.truth()? {
                            return Ok(None);
                        }
                    }
                    Ok(Some(match b.bodies.as_slice() {
                        [] if row.len() == 1 => row[0].clone(),
                        [] => List(row.clone()),
                        [expr] => this.eval(expr)?,
                        many => List(many.iter().map(|e| this.eval(e)).collect::<Res<_>>()?),
                    }))
                })?;
                let Some(v) = value else { continue };
                if op == "and" && !v.truth()? {
                    return Ok(Truth(false));
                }
                if op == "or" && v.truth()? {
                    return Ok(Truth(true));
                }
                cells += v.cells();
                if cells > limits::SYMBOLIC_NODES {
                    return Err(Fault::limit("symbolic_nodes"));
                }
                results.push(v)
            }
        }
        match op {
            "setBuilder" => Value::set(results),
            "listBuilder" | "rowBuilder" => Ok(List(results)),
            "vectorBuilder" => Value::vector(results),
            "matrixBuilder"
                if cols != 0
                    && !results.is_empty()
                    && results.len().is_multiple_of(cols)
                    && results.iter().all(Value::scalar) =>
            {
                Ok(Matrix(
                    results.chunks(cols).map(|row| row.to_vec()).collect(),
                ))
            }
            "and" | "or" | "plus" | "times" | "union" | "intersect" => {
                let (operator, init) = match op {
                    "plus" => ("+", Value::int(0)),
                    "times" => ("*", Value::int(1)),
                    "union" => ("∪", Set(vec![])),
                    "intersect" => ("∩", results.pop().ok_or_else(domain)?),
                    "and" => ("∧", Truth(true)),
                    _ => ("∨", Truth(false)),
                };
                results
                    .into_iter()
                    .try_fold(init, |a, b| a.binary(operator, b))
            }
            _ => self.aggregate(op, results),
        }
    }

    pub(super) fn function_set(&mut self, name: &str, f: &Expr) -> Res<Value> {
        if let Some(items) = args(f, "restrictedLambda") {
            let parsed = Bound::parse(items)?;
            return match name {
                "domain" if parsed.domains.len() == 1 && parsed.tests.is_empty() => {
                    self.eval(parsed.domains[0])
                }
                "domain" => {
                    self.construct("setBuilder", &items[..items.len() - parsed.bodies.len()])
                }
                "image" => self.construct("setBuilder", items),
                _ => Err(unsupported()),
            };
        }
        let fun = match f {
            Expr::Symbol { symbol } | Expr::Identifier { name: symbol } => symbol.as_str(),
            _ => return Err(unsupported()),
        };
        Ok(match (name, fun) {
            ("image", "sin" | "cos") | ("domain", "arcsin" | "arccos") => {
                Interval(Box::new(Value::int(-1)), Box::new(Value::int(1)))
            }
            ("image", "exp") | ("domain", "ln" | "log") => {
                Open(Box::new(Value::int(0)), Box::new(Infinity(1)), false, false)
            }
            ("domain", "sin" | "cos" | "exp" | "abs" | "arctan" | "cosh" | "sinh" | "tanh")
            | ("image", "ln" | "log" | "sinh" | "tan") => Domain("ℝ".into()),
            ("codomain", s) if lex::function(s) && !matches!(s, "tr" | "norm" | "det") => {
                Domain("ℝ".into())
            }
            _ => return Err(unsupported()),
        })
    }
}
