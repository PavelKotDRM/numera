//! Dense operations on bounded vectors and matrices. Gaussian elimination
//! uses exact rational pivots whenever the inputs are rational.
use super::*;
use Value::*;
type Rows = Vec<Vec<Value>>;

fn check_size(m: usize, n: usize) -> Res<()> {
    if m == 0 || n == 0 {
        return Err(dimensions());
    }
    if m.saturating_mul(n) > limits::NODES {
        return Err(Fault::limit("nodes"));
    }
    Ok(())
}

fn identity(n: usize) -> Rows {
    (0..n)
        .map(|i| (0..n).map(|j| Value::int(usize::from(i == j))).collect())
        .collect()
}

fn transpose(rows: &Rows) -> Rows {
    (0..rows[0].len())
        .map(|j| rows.iter().map(|r| r[j].clone()).collect())
        .collect()
}

fn dot(a: &[Value], b: &[Value]) -> Res<Value> {
    if a.len() != b.len() {
        return Err(dimensions());
    }
    let mut total = Value::int(0);
    for (x, y) in a.iter().zip(b) {
        total = total.binary("+", x.clone().binary("*", y.clone())?)?;
    }
    Ok(total)
}

fn product(a: &Rows, b: &Rows) -> Res<Rows> {
    if a[0].len() != b.len() {
        return Err(dimensions());
    }
    check_size(a.len(), b[0].len())?;
    let cols = transpose(b);
    a.iter()
        .map(|r| cols.iter().map(|c| dot(r, c)).collect())
        .collect()
}

fn reduce(a: &mut Rows, cols: usize) -> Res<(usize, Value)> {
    let mut det = Value::int(1);
    let mut rank = 0;
    for col in 0..cols {
        let mut pivot = None;
        for i in rank..a.len() {
            let v = &a[i][col];
            if v.zero() {
                continue;
            }
            if v.has_formula() {
                return Err(unsupported());
            }
            if pivot.is_none()
                || v.approximate() && v.float()?.abs() > a[pivot.unwrap_or(0)][col].float()?.abs()
            {
                pivot = Some(i);
            }
        }
        let Some(pivot) = pivot else {
            det = Value::int(0);
            continue;
        };
        if pivot != rank {
            a.swap(pivot, rank);
            det = det.neg()?;
        }
        let d = a[rank][col].clone();
        det = det.binary("*", d.clone())?;
        for cell in &mut a[rank][col..] {
            *cell = cell.clone().binary("/", d.clone())?;
        }
        let top = a[rank].clone();
        for (i, row) in a.iter_mut().enumerate() {
            if i == rank || row[col].zero() {
                continue;
            }
            let multiple = row[col].clone();
            row[col] = Value::int(0);
            for (dest, v) in row.iter_mut().zip(&top).skip(col + 1) {
                *dest = dest
                    .clone()
                    .binary("-", multiple.clone().binary("*", v.clone())?)?;
            }
        }
        rank += 1;
    }
    Ok((rank, det))
}

fn inverse(mut a: Rows) -> Res<Rows> {
    let n = a.len();
    if a[0].len() != n {
        return Err(dimensions());
    }
    for (r, extra) in a.iter_mut().zip(identity(n)) {
        r.extend(extra)
    }
    let (rank, _) = reduce(&mut a, n)?;
    if rank != n {
        return Err(Fault::undefined(crate::tr().math_singular()));
    }
    Ok(a.into_iter().map(|mut row| row.split_off(n)).collect())
}

impl Value {
    pub(super) fn vector(v: Vec<Self>) -> Res<Self> {
        check_size(1, v.len())?;
        if !v.iter().all(Value::scalar) {
            return Err(dimensions());
        }
        Ok(Vector(v))
    }
    pub(super) fn transpose(self) -> Res<Self> {
        let Matrix(m) = self else {
            return Err(dimensions());
        };
        Ok(Matrix(transpose(&m)))
    }
    pub(super) fn det(self) -> Res<Self> {
        let Matrix(mut a) = self else {
            return Err(dimensions());
        };
        let n = a.len();
        if a[0].len() != n {
            return Err(dimensions());
        }
        Ok(reduce(&mut a, n)?.1)
    }
    pub(super) fn trace(self) -> Res<Self> {
        let Matrix(a) = self else {
            return Err(dimensions());
        };
        if a[0].len() != a.len() {
            return Err(dimensions());
        }
        a.into_iter()
            .enumerate()
            .try_fold(Self::int(0), |s, (i, r)| s.binary("+", r[i].clone()))
    }
    pub(super) fn norm(self) -> Res<Self> {
        let entries = match self {
            Vector(v) => v,
            Matrix(rows) => rows.into_iter().flatten().collect(),
            _ => return Err(dimensions()),
        };
        dot(&entries, &entries)?.root(2)
    }
    pub(super) fn linear(self, op: &str, b: Self) -> Res<Self> {
        match (self, op, b) {
            (Vector(a), "·" | "*", Vector(b)) => dot(&a, &b),
            (Vector(a), "⊥" | "∥", Vector(b)) => {
                if a.len() != b.len() {
                    return Err(dimensions());
                }
                if a.iter().chain(&b).any(|v| !matches!(v, Exact(_) | Real(_))) {
                    return Err(unsupported());
                }
                if op == "⊥" {
                    return Ok(Truth(dot(&a, &b)?.zero()));
                }
                let i = a.iter().position(|v| !v.zero()).ok_or_else(domain)?;
                if b.iter().all(Value::zero) {
                    return Err(domain());
                }
                for j in 0..a.len() {
                    let lhs = a[i].clone().binary("*", b[j].clone())?;
                    let rhs = a[j].clone().binary("*", b[i].clone())?;
                    if !lhs.compare(&rhs)?.is_eq() {
                        return Ok(Truth(false));
                    }
                }
                Ok(Truth(true))
            }
            (Vector(a), "×", Vector(b)) => {
                if a.len() != 3 || b.len() != 3 {
                    return Err(dimensions());
                }
                let mut out = vec![];
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    let k = (i + 2) % 3;
                    out.push(
                        a[j].clone()
                            .binary("*", b[k].clone())?
                            .binary("-", a[k].clone().binary("*", b[j].clone())?)?,
                    );
                }
                Ok(Vector(out))
            }
            (Vector(a), "⊗", Vector(b)) => {
                check_size(a.len(), b.len())?;
                Ok(Matrix(
                    a.iter()
                        .map(|x| b.iter().map(|y| x.clone().binary("*", y.clone())).collect())
                        .collect::<Res<Rows>>()?,
                ))
            }
            (Vector(a), "+" | "-", Vector(b)) if a.len() == b.len() => Ok(Vector(
                a.into_iter()
                    .zip(b)
                    .map(|(x, y)| x.binary(op, y))
                    .collect::<Res<_>>()?,
            )),
            (Matrix(a), "+" | "-", Matrix(b)) if a.len() == b.len() && a[0].len() == b[0].len() => {
                Ok(Matrix(
                    a.into_iter()
                        .zip(b)
                        .map(|(r, s)| r.into_iter().zip(s).map(|(x, y)| x.binary(op, y)).collect())
                        .collect::<Res<Rows>>()?,
                ))
            }
            (Matrix(a), "*" | "×" | "·", Matrix(b)) => Ok(Matrix(product(&a, &b)?)),
            (Matrix(a), "*" | "×" | "·", Vector(b)) => {
                Ok(Vector(a.iter().map(|r| dot(r, &b)).collect::<Res<_>>()?))
            }
            (Vector(a), "*" | "×" | "·", Matrix(b)) => Ok(Vector(
                transpose(&b)
                    .iter()
                    .map(|c| dot(&a, c))
                    .collect::<Res<_>>()?,
            )),
            (Matrix(mut a), "^", power) => {
                let mut n = power.integer()?;
                if n.unsigned_abs() > u64::from(limits::EXPONENT) {
                    return Err(Fault::limit("evaluation_exponent"));
                }
                if a.len() != a[0].len() {
                    return Err(dimensions());
                }
                if n < 0 {
                    a = inverse(a)?;
                    n = -n;
                }
                let mut r = identity(a.len());
                while n > 0 {
                    if n % 2 == 1 {
                        r = product(&r, &a)?;
                    }
                    n /= 2;
                    if n > 0 {
                        a = product(&a, &a)?;
                    }
                }
                Ok(Matrix(r))
            }
            (Vector(a), "*" | "×" | "·" | "/", b) if b.scalar() => Ok(Vector(
                a.into_iter()
                    .map(|x| x.binary(if op == "/" { "/" } else { "*" }, b.clone()))
                    .collect::<Res<_>>()?,
            )),
            (Matrix(a), "*" | "×" | "·" | "/", b) if b.scalar() => Ok(Matrix(
                a.into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|x| x.binary(if op == "/" { "/" } else { "*" }, b.clone()))
                            .collect()
                    })
                    .collect::<Res<Rows>>()?,
            )),
            (a, "*" | "×" | "·", b) if a.scalar() => b.linear("*", a),
            _ => Err(dimensions()),
        }
    }
}

impl Engine<'_> {
    pub(super) fn index(&mut self, base: &Expr, index: &Expr) -> Res<Value> {
        if let Expr::Identifier { name } = base {
            let index_name = format!("{name}_{}", canonical(index));
            if self.defs.contains_key(&index_name) {
                return self.id(&index_name);
            }
            // A sequence may be defined by individual terms instead of a
            // vector. Resolve the local index of a sum or product first.
            let prefix = format!("{name}_");
            if !matches!(index, Expr::Collection { .. })
                && self.defs.keys().any(|k| k.starts_with(&prefix))
            {
                let i = self.eval(index)?.integer()?;
                let key = format!("{prefix}{i}");
                if self.defs.contains_key(&key) {
                    return self.id(&key);
                }
            }
        }
        let mut v = self.eval(base)?;
        let indices = if let Expr::Collection {
            kind: CollectionKind::Tuple,
            items,
        } = index
        {
            items.as_slice()
        } else {
            std::slice::from_ref(index)
        };
        for i in indices {
            let j = self
                .eval(i)?
                .index()?
                .checked_sub(1)
                .ok_or_else(dimensions)?;
            v = match v {
                Vector(a) | List(a) => a.get(j).cloned().ok_or_else(dimensions)?,
                Matrix(rows) => Vector(rows.get(j).cloned().ok_or_else(dimensions)?),
                _ => return Err(dimensions()),
            }
        }
        Ok(v)
    }

    pub(super) fn matrix(&mut self, style: MatrixStyle, rows: &[Vec<Expr>]) -> Res<Value> {
        check_size(rows.len(), rows[0].len())?;
        if style == MatrixStyle::System && rows[0].len() == 2 {
            for row in rows {
                if self.eval(&row[1])?.truth()? {
                    return self.eval(&row[0]);
                }
            }
            return Err(domain());
        }
        if matches!(style, MatrixStyle::System | MatrixStyle::Aligned) && rows[0].len() == 1 {
            return self.solve(rows);
        }
        let data = rows
            .iter()
            .map(|r| r.iter().map(|e| self.eval(e)).collect())
            .collect::<Res<Rows>>()?;
        if !data.iter().flatten().all(Value::scalar) {
            return Err(dimensions());
        }
        match style {
            MatrixStyle::Determinant => Matrix(data).det(),
            MatrixStyle::Norm => Matrix(data).norm(),
            _ => Ok(Matrix(data)),
        }
    }

    fn solve(&mut self, rows: &[Vec<Expr>]) -> Res<Value> {
        let mut names = self.coordinates.clone();
        let mut differences = vec![];
        for row in rows {
            let Expr::Binary { op, left, right } = &row[0] else {
                return Err(unsupported());
            };
            if op != "=" {
                return Err(unsupported());
            }
            if self.coordinates.is_empty() {
                symbolic::variables(&row[0], &mut names);
            }
            differences.push(symbolic::binary((**left).clone(), "-", (**right).clone())?);
        }
        if self.coordinates.is_empty() {
            names.retain(|name| {
                !self.defs.contains_key(name) && !matches!(name.as_str(), "π" | "pi" | "e")
            });
            names.sort();
        }
        let cols = names.len();
        if cols == 0 {
            return Ok(Truth(
                differences
                    .iter()
                    .map(|e| self.eval(e))
                    .collect::<Res<Vec<_>>>()?
                    .iter()
                    .all(Value::zero),
            ));
        }
        check_size(rows.len(), cols)?;
        let mut a = vec![];
        for diff in differences {
            let mut row = self.affine(&diff, &names)?;
            row[cols] = row[cols].clone().neg()?;
            a.push(row);
        }
        let (rank, _) = reduce(&mut a, cols)?;
        if a.iter()
            .any(|r| r[..cols].iter().all(Value::zero) && !r[cols].zero())
        {
            return Err(Fault::undefined(crate::tr().math_no_solution()));
        }
        if rank < cols {
            return Err(Fault::undefined(crate::tr().math_many_solutions()));
        }
        Ok(Solution(
            names
                .into_iter()
                .zip(a.into_iter().map(|r| r[cols].clone()))
                .collect(),
        ))
    }

    fn affine(&mut self, e: &Expr, names: &[String]) -> Res<Vec<Value>> {
        self.step()?;
        let n = names.len();
        let mut out = vec![Value::int(0); n + 1];
        match e {
            Expr::Identifier { name } if names.contains(name) => {
                out[names.iter().position(|v| v == name).unwrap()] = Value::int(1)
            }
            Expr::Group { arg } => return self.affine(arg, names),
            Expr::Unary { op, arg } if op == "+" || op == "-" => {
                let a = self.affine(arg, names)?;
                return if op == "-" {
                    a.into_iter().map(Value::neg).collect()
                } else {
                    Ok(a)
                };
            }
            Expr::Binary { op, left, right } => return self.affine_pair(left, op, right, names),
            Expr::Fraction {
                numerator,
                denominator,
            } => return self.affine_pair(numerator, "/", denominator, names),
            _ => out[n] = self.eval(e)?,
        }
        Ok(out)
    }

    fn affine_pair(
        &mut self,
        left: &Expr,
        op: &str,
        right: &Expr,
        names: &[String],
    ) -> Res<Vec<Value>> {
        let n = names.len();
        let a = self.affine(left, names)?;
        let b = self.affine(right, names)?;
        match op {
            "+" | "-" => a.into_iter().zip(b).map(|(x, y)| x.binary(op, y)).collect(),
            "*" | "×" | "·" | "/" if b[..n].iter().all(Value::zero) => {
                a.into_iter().map(|x| x.binary(op, b[n].clone())).collect()
            }
            "*" | "×" | "·" if a[..n].iter().all(Value::zero) => {
                b.into_iter().map(|x| x.binary("*", a[n].clone())).collect()
            }
            _ => Err(unsupported()),
        }
    }
}
