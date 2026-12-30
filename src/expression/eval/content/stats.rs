use super::*;

// Fallible comparison avoids unwrapping unordered or nonscalar data.
pub(super) fn sort(data: &mut [Value]) -> Res<()> {
    for i in 1..data.len() {
        let mut j = i;
        while j > 0 && data[j - 1].compare(&data[j])?.is_gt() {
            data.swap(j - 1, j);
            j -= 1;
        }
    }
    Ok(())
}
fn flatten(mut data: Vec<Value>) -> Vec<Value> {
    if data.len() == 1 && matches!(data[0], Vector(_) | Set(_) | List(_)) {
        return match data.remove(0) {
            Vector(v) | Set(v) | List(v) => v,
            _ => unreachable!(),
        };
    }
    data
}
fn average(data: &[Value]) -> Res<Value> {
    if data.is_empty() {
        return Err(domain());
    }
    data.iter()
        .try_fold(Value::int(0), |s, x| s.binary("+", x.clone()))?
        .binary("/", Value::int(data.len()))
}
fn moment(data: &[Value], degree: usize, base: Value) -> Res<Value> {
    if data.is_empty() {
        return Err(domain());
    }
    if degree > limits::EXPONENT as usize {
        return Err(Fault::limit("evaluation_exponent"));
    }
    if degree == 0 {
        return Ok(Value::int(1));
    }
    let terms = data
        .iter()
        .map(|x| {
            x.clone()
                .binary("-", base.clone())?
                .binary("^", Value::int(degree))
        })
        .collect::<Res<Vec<_>>>()?;
    average(&terms)
}
impl Engine<'_> {
    pub(super) fn moment(&mut self, items: &[Expr]) -> Res<Value> {
        let mut degree = None;
        let mut about = None;
        let mut samples = vec![];
        for item in items {
            if let Some([d]) = args(item, "degree") {
                if degree.replace(self.eval(d)?.index()?).is_some() {
                    return Err(domain());
                }
            } else if let Some([b]) = args(item, "momentabout") {
                if about.replace(self.eval(b)?).is_some() {
                    return Err(domain());
                }
            } else {
                samples.push(self.eval(item)?)
            }
        }
        moment(
            &flatten(samples),
            degree.unwrap_or(1),
            about.unwrap_or_else(|| Value::int(0)),
        )
    }
    pub(in crate::expression::eval::content) fn aggregate(
        &mut self,
        name: &str,
        mut list: Vec<Value>,
    ) -> Res<Value> {
        if name == "cartesianproduct" {
            let mut rows = vec![vec![]];
            for v in list {
                let Set(items) = v else {
                    return Err(unsupported());
                };
                let len = items.len().saturating_mul(rows.len());
                if len > limits::NODES {
                    return Err(Fault::limit("nodes"));
                }
                let mut out = Vec::with_capacity(len);
                let mut cells = 1;
                for row in &rows {
                    for x in &items {
                        self.step()?;
                        let mut r = row.clone();
                        r.push(x.clone());
                        cells += 1 + r.iter().map(Value::cells).sum::<usize>();
                        if cells > limits::SYMBOLIC_NODES {
                            return Err(Fault::limit("symbolic_nodes"));
                        }
                        out.push(r)
                    }
                }
                rows = out
            }
            return Value::set(rows.into_iter().map(Vector).collect());
        }
        if name == "subset" || name == "prsubset" {
            for p in list.windows(2) {
                if !p[0]
                    .clone()
                    .binary(if name == "subset" { "⊆" } else { "⊊" }, p[1].clone())?
                    .truth()?
                {
                    return Ok(Truth(false));
                }
            }
            return Ok(Truth(true));
        }
        list = flatten(list);
        if name == "xor" {
            let mut result = false;
            for x in list {
                result ^= x.truth()?
            }
            return Ok(Truth(result));
        }
        if name == "gcd" || name == "lcm" {
            let mut result = BigInt::from(i32::from(name == "lcm"));
            for x in &list {
                self.step()?;
                let n = integer(x)?;
                result = if name == "gcd" {
                    result.gcd(n)
                } else {
                    result.lcm(n)
                };
                if result.bits() > limits::COMPONENT_BITS {
                    return Err(Fault::limit("component_bits"));
                }
            }
            return Ok(Value::int(result.abs()));
        }
        if list.is_empty() {
            return Err(domain());
        }
        match name {
            "mean" => average(&list),
            "variance" | "sdev" => {
                let variance = moment(&list, 2, average(&list)?)?;
                if name == "variance" {
                    Ok(variance)
                } else {
                    variance.root(2)
                }
            }
            "min" | "max" => {
                let mut best = &list[0];
                for v in &list[1..] {
                    let cmp = v.compare(best)?;
                    if name == "min" && cmp.is_lt() || name == "max" && cmp.is_gt() {
                        best = v
                    }
                }
                Ok(best.clone())
            }
            "median" => {
                sort(&mut list)?;
                let k = list.len() / 2;
                if list.len().is_multiple_of(2) {
                    average(&list[k - 1..=k])
                } else {
                    Ok(list[k].clone())
                }
            }
            "mode" => {
                let mut groups = Vec::<(Value, usize)>::new();
                'next: for x in list {
                    for (prev, count) in &mut groups {
                        self.step()?;
                        if x.equals(prev)? {
                            *count += 1;
                            continue 'next;
                        }
                    }
                    groups.push((x, 1))
                }
                let count = groups.iter().map(|x| x.1).max().unwrap_or(0);
                let mut modes = groups
                    .into_iter()
                    .filter(|x| x.1 == count)
                    .map(|x| x.0)
                    .collect::<Vec<_>>();
                if modes.len() == 1 {
                    Ok(modes.remove(0))
                } else {
                    Value::set(modes)
                }
            }
            _ => Err(unsupported()),
        }
    }
}
