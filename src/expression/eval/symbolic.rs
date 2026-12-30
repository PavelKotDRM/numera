//! Small symbolic algebra for calculus. The intermediate tree is bounded
//! independently of the input, including after substitution and expansion.
use super::*;
use Expr::Number;
use Expr::*;

pub(super) fn num(n: i64) -> Expr {
    if n < 0 {
        neg(Number {
            literal: n.unsigned_abs().to_string(),
        })
    } else {
        Number {
            literal: n.to_string(),
        }
    }
}
pub(super) fn id(name: &str) -> Expr {
    Identifier { name: name.into() }
}
pub(super) fn call(name: &str, arg: Expr) -> Expr {
    Call {
        name: name.into(),
        arg: Box::new(arg),
    }
}
pub(super) fn neg(arg: Expr) -> Expr {
    if integer(&arg) == Some(0) {
        return num(0);
    }
    if let Unary { op, arg: inner } = &arg
        && op == "-"
    {
        return (**inner).clone();
    }
    Unary {
        op: "-".into(),
        arg: Box::new(arg),
    }
}

pub(super) fn integer(e: &Expr) -> Option<i64> {
    match e {
        Number { literal } => literal.parse().ok(),
        Group { arg } => integer(arg),
        Unary { op, arg } if op == "-" => integer(arg)?.checked_neg(),
        _ => None,
    }
}
pub(super) fn strip(e: &Expr) -> &Expr {
    match e {
        Group { arg } => strip(arg),
        _ => e,
    }
}
pub(super) fn variables(e: &Expr, out: &mut Vec<String>) {
    if let Identifier { name } = e {
        if !out.contains(name) {
            out.push(name.clone());
        }
    } else if let Apply { args, .. } = e {
        for arg in args {
            variables(arg, out)
        }
    } else {
        e.children(|a| variables(a, out));
    }
}
pub(super) fn depends(e: &Expr, name: &str) -> bool {
    if let Identifier { name: n } = e {
        return n == name;
    }
    let mut found = false;
    e.children(|a| found = found || depends(a, name));
    found
}

pub(super) fn size(e: &Expr) -> (usize, usize) {
    let (mut n, mut h) = (1, 1);
    e.children(|a| {
        let (m, k) = size(a);
        n += m;
        h = h.max(k + 1);
    });
    (n, h)
}
pub(super) fn checked(e: Expr) -> Res<Expr> {
    let (n, d) = size(&e);
    if n > limits::SYMBOLIC_NODES {
        return Err(Fault::limit("symbolic_nodes"));
    }
    if d > limits::DEPTH {
        return Err(Fault::limit("depth"));
    }
    Ok(e)
}
pub(super) fn formula(e: Expr) -> Res<Value> {
    expression(e, false)
}

pub(super) fn expression(e: Expr, approximate: bool) -> Res<Value> {
    Ok(Value::Formula {
        expr: Box::new(checked(e)?),
        approximate,
    })
}

pub(super) fn coefficient(e: &Expr) -> Option<(i64, Expr)> {
    if let Some(n) = integer(e) {
        return Some((n, num(1)));
    }
    if let Unary { op, arg } = e
        && op == "-"
    {
        let (k, t) = coefficient(arg)?;
        return Some((k.checked_neg()?, t));
    }
    if let Binary { op, left, right } = e
        && op == "*"
    {
        let (k, t) = coefficient(left)?;
        if k != 1 {
            return Some((
                k,
                if integer(&t) == Some(1) {
                    (**right).clone()
                } else {
                    Binary {
                        op: op.clone(),
                        left: Box::new(t),
                        right: right.clone(),
                    }
                },
            ));
        }
    }
    Some((1, e.clone()))
}

pub(super) fn binary(a: Expr, op: &str, b: Expr) -> Res<Expr> {
    let (x, y) = (integer(&a), integer(&b));
    if let (Some(x), Some(y)) = (x, y) {
        let n = match op {
            "+" => x.checked_add(y),
            "-" => x.checked_sub(y),
            "*" => x.checked_mul(y),
            "/" if y != 0 && x.checked_rem(y) == Some(0) => x.checked_div(y),
            "^" if (1..=32).contains(&y) => x.checked_pow(y as u32),
            _ => None,
        };
        if let Some(n) = n {
            return Ok(num(n));
        }
    }
    match (op, x, y) {
        ("+", Some(0), _) | ("*", Some(1), _) => return Ok(b),
        ("+" | "-", _, Some(0)) | ("*" | "/" | "^", _, Some(1)) => return Ok(a),
        ("-", Some(0), _) | ("*", Some(-1), _) => return checked(neg(b)),
        ("*", _, Some(-1)) => return checked(neg(a)),
        ("*", Some(0), _) | ("*", _, Some(0)) => return Ok(num(0)),
        ("^", _, Some(0)) if x != Some(0) => return Ok(num(1)),
        ("*", None, Some(_)) => return binary(b, "*", a),
        ("*", Some(n), None)
            if let Binary { op, left, right } = &b
                && op == "*"
                && let Some(m) = integer(left)
                && let Some(p) = m.checked_mul(n) =>
        {
            return binary(num(p), "*", (**right).clone());
        }
        ("*", _, _)
            if let (Some((p, u)), Some((q, v))) = (coefficient(&a), coefficient(&b))
                && let Some(n) = p.checked_mul(q)
                && (p != 1 || q != 1)
                && !(x.is_some() && q == 1) =>
        {
            let term = binary(u, "*", v)?;
            return binary(num(n), "*", term);
        }
        ("*", _, _) if a == b => return binary(a, "^", num(2)),
        ("/", _, _)
            if let Binary { op, left, right } = &a
                && op == "/" =>
        {
            return binary((**left).clone(), "/", binary((**right).clone(), "*", b)?);
        }
        ("+", _, _) if a == b => return binary(num(2), "*", a),
        ("-", _, _) if a == b => return Ok(num(0)),
        ("+", _, _)
            if let Unary { op, arg } = &b
                && op == "-" =>
        {
            return binary(a, "-", (**arg).clone());
        }
        ("-", _, _)
            if let Unary { op, arg } = &b
                && op == "-" =>
        {
            return binary(a, "+", (**arg).clone());
        }
        _ => {}
    }
    checked(Binary {
        op: op.into(),
        left: Box::new(a),
        right: Box::new(b),
    })
}

pub(super) fn priority(e: &Expr) -> u8 {
    match e {
        Binary { op, .. } if matches!(op.as_str(), "+" | "-") => 1,
        Fraction { .. } => 2,
        Binary { op, .. } if op == "^" => 4,
        Binary { .. } => 2,
        Unary { .. } => 3,
        _ => 5,
    }
}
fn parens(e: &Expr, level: u8) -> String {
    let s = display(e);
    if priority(e) < level {
        format!("({s})")
    } else {
        s
    }
}
pub(super) fn display(e: &Expr) -> String {
    match e {
        Binary { op, left, right } => {
            let p = priority(e);
            format!(
                "{}{op}{}",
                parens(left, p + u8::from(op == "^")),
                parens(right, p + u8::from(matches!(op.as_str(), "-" | "/")))
            )
        }
        Unary { op, arg } => format!("{op}{}", parens(arg, 3)),
        Group { arg } => format!("({})", display(arg)),
        Call { name, arg } => format!("{name}({})", display(arg)),
        Fraction {
            numerator,
            denominator,
        } => format!("{}/{}", parens(numerator, 2), parens(denominator, 3)),
        Root { degree, radicand } => {
            if let Some(d) = degree {
                format!("root({},{})", display(d), display(radicand))
            } else {
                format!("sqrt({})", display(radicand))
            }
        }
        _ => canonical(e),
    }
}

pub(super) fn as_expr(v: Value) -> Res<Expr> {
    match v {
        Value::Formula { expr, .. } => Ok(*expr),
        Value::Exact(r) => {
            let mut n = Number {
                literal: r.n.abs().to_string(),
            };
            if r.n.is_negative() {
                n = neg(n);
            }
            if r.d.is_one() {
                Ok(n)
            } else {
                binary(
                    n,
                    "/",
                    Number {
                        literal: r.d.to_string(),
                    },
                )
            }
        }
        Value::Real(x) => {
            let n = Number {
                literal: x.abs().to_string(),
            };
            Ok(if x < 0. { neg(n) } else { n })
        }
        _ => Err(unsupported()),
    }
}

pub(super) fn combine(a: Value, op: &str, b: Value) -> Res<Value> {
    let approximate = a.approximate() || b.approximate();
    let e = binary(as_expr(a)?, op, as_expr(b)?)?;
    if !approximate && let Some(n) = integer(&e) {
        Ok(Value::int(n))
    } else {
        expression(e, approximate)
    }
}
pub(super) fn root(v: Value, d: usize) -> Res<Value> {
    let approximate = v.approximate();
    expression(
        Root {
            degree: if d == 2 {
                None
            } else {
                Some(Box::new(num(d as i64)))
            },
            radicand: Box::new(as_expr(v)?),
        },
        approximate,
    )
}

fn product(a: Expr, b: Expr) -> Res<Expr> {
    binary(a, "*", b)
}
fn quotient(a: Expr, b: Expr) -> Res<Expr> {
    binary(a, "/", b)
}
fn power(a: Expr, n: i64) -> Res<Expr> {
    binary(a, "^", num(n))
}

impl Engine<'_> {
    // Inline only mathematical definitions. Evaluation-point bindings such
    // as x=2 must be applied after differentiation with respect to x.
    pub(super) fn expand(&mut self, e: &Expr, protected: &[String]) -> Res<Expr> {
        self.expand_at(e, protected, &[], 1)
    }
    pub(super) fn substitute(
        &mut self,
        e: &Expr,
        x: &str,
        v: &Expr,
        protected: &[String],
    ) -> Res<Expr> {
        self.expand_at(e, protected, &[(x.to_owned(), v.clone())], 1)
    }
    fn expand_at(
        &mut self,
        e: &Expr,
        protected: &[String],
        local: &[(String, Expr)],
        depth: usize,
    ) -> Res<Expr> {
        self.step()?;
        if depth > limits::DEPTH {
            return Err(Fault::limit("depth"));
        }
        let defined = matches!(e,Identifier{name} if !protected.contains(name) && self.defs.contains_key(name));
        let mut next = |arg: &Expr| self.expand_at(arg, protected, local, depth + 1);
        let expr = match e {
            Identifier { name } if local.iter().any(|(s, _)| s == name) => {
                local.iter().find(|(s, _)| s == name).unwrap().1.clone()
            }
            Identifier { name } if defined => {
                return self.expand_definition(name, vec![], protected, depth);
            }
            Apply { function, args } if matches!(&**function, Identifier { .. }) => {
                let Identifier { name } = function.as_ref() else {
                    unreachable!()
                };
                let actual = args.iter().map(&mut next).collect::<Res<Vec<_>>>()?;
                return self.expand_definition(name, actual, protected, depth);
            }
            Apply { function, args }
                if let Subscript { base, index } = function.as_ref()
                    && matches!(&**base,Identifier{name} if name=="log")
                    && let [arg] = args.as_slice() =>
            {
                return quotient(call("ln", next(arg)?), call("ln", next(index)?));
            }
            // Expansion substitutes definitions, preserving the original
            // domain even for expressions such as 0*(1/x) or x^0.
            Binary { op, left, right } => Binary {
                op: if op == "×" && parser::named_product(left, right) {
                    "*".into()
                } else {
                    op.clone()
                },
                left: Box::new(next(left)?),
                right: Box::new(next(right)?),
            },
            Unary { op, arg } => Unary {
                op: op.clone(),
                arg: Box::new(next(arg)?),
            },
            Fraction {
                numerator,
                denominator,
            } => Binary {
                op: "/".into(),
                left: Box::new(next(numerator)?),
                right: Box::new(next(denominator)?),
            },
            Call { name, arg } => call(name, next(arg)?),
            Group { arg } => next(arg)?,
            Root { degree, radicand } => Root {
                degree: degree.as_deref().map(&mut next).transpose()?.map(Box::new),
                radicand: Box::new(next(radicand)?),
            },
            Collection { kind, items } => Collection {
                kind: *kind,
                items: items.iter().map(&mut next).collect::<Res<Vec<_>>>()?,
            },
            _ => e.clone(),
        };
        checked(expr)
    }

    fn expand_definition(
        &mut self,
        name: &str,
        args: Vec<Expr>,
        protected: &[String],
        depth: usize,
    ) -> Res<Expr> {
        let def = self.defs.get(name).ok_or_else(|| unbound(name))?.clone();
        if self.active.iter().any(|s| s == name) {
            return Err(Fault::invalid("bindings", crate::tr().math_recursion()));
        }
        if def.parameters.len() != args.len() {
            return Err(bad_binding());
        }
        let local = def.parameters.into_iter().zip(args).collect::<Vec<_>>();
        self.active.push(name.into());
        let res = self.expand_at(&def.expr, protected, &local, depth + 1);
        self.active.pop();
        res
    }

    pub(super) fn derive(&mut self, e: &Expr, x: &str) -> Res<Expr> {
        self.step()?;
        if !depends(e, x) {
            return Ok(num(0));
        }
        match e {
            Identifier { .. } => Ok(num(1)),
            Group { arg } => self.derive(arg, x),
            Unary { op, arg } if op == "+" => self.derive(arg, x),
            Unary { op, arg } if op == "-" => checked(neg(self.derive(arg, x)?)),
            Binary { op, left, right } => {
                let a = (**left).clone();
                let b = (**right).clone();
                let da = self.derive(left, x)?;
                let db = self.derive(right, x)?;
                match op.as_str() {
                    "+" | "-" => binary(da, op, db),
                    "*" => binary(product(da, b)?, "+", product(a, db)?),
                    "/" if integer(&db) == Some(0) => quotient(da, b),
                    "/" => quotient(
                        binary(product(da, b.clone())?, "-", product(a, db)?)?,
                        power(b, 2)?,
                    ),
                    "^" if integer(&db) == Some(0) => {
                        let p = binary(b.clone(), "-", num(1))?;
                        product(product(b, binary(a, "^", p)?)?, da)
                    }
                    "^" => {
                        if matches!(&a,Identifier{name} if name=="e") && integer(&da) == Some(0) {
                            return product(e.clone(), db);
                        }
                        let u = product(db, call("ln", a.clone()))?;
                        let v = if b == a {
                            da
                        } else {
                            product(b, quotient(da, a)?)?
                        };
                        product(e.clone(), binary(u, "+", v)?)
                    }
                    _ => Err(unsupported()),
                }
            }
            Fraction {
                numerator,
                denominator,
            } => self.derive(
                &quotient((**numerator).clone(), (**denominator).clone())?,
                x,
            ),
            Root { degree, radicand } => {
                let n = degree
                    .as_deref()
                    .map(integer)
                    .unwrap_or(Some(2))
                    .filter(|n| *n > 0 && *n <= 32)
                    .ok_or_else(unsupported)?;
                quotient(
                    self.derive(radicand, x)?,
                    product(num(n), power(e.clone(), n - 1)?)?,
                )
            }
            Call { name, arg } => {
                let a = (**arg).clone();
                let da = self.derive(arg, x)?;
                let df = match name.as_str() {
                    "sin" => call("cos", a),
                    "cos" => neg(call("sin", a)),
                    "tan" => quotient(num(1), power(call("cos", a), 2)?)?,
                    "cot" => neg(quotient(num(1), power(call("sin", a), 2)?)?),
                    "sec" => product(e.clone(), call("tan", a))?,
                    "csc" => neg(product(e.clone(), call("cot", a))?),
                    "exp" => e.clone(),
                    "ln" => return quotient(da, a),
                    "log" => return quotient(da, product(a, call("ln", num(10)))?),
                    "sinh" => call("cosh", a),
                    "cosh" => call("sinh", a),
                    "tanh" => quotient(num(1), power(call("cosh", a), 2)?)?,
                    "abs" => quotient(a, e.clone())?,
                    "arctan" => quotient(num(1), binary(num(1), "+", power(a, 2)?)?)?,
                    "arcsin" | "arccos" => {
                        let r = Root {
                            degree: None,
                            radicand: Box::new(binary(num(1), "-", power(a, 2)?)?),
                        };
                        quotient(num(if name == "arcsin" { 1 } else { -1 }), r)?
                    }
                    _ => return Err(unsupported()),
                };
                product(df, da)
            }
            Collection { kind, items } => checked(Collection {
                kind: *kind,
                items: items
                    .iter()
                    .map(|arg| self.derive(arg, x))
                    .collect::<Res<_>>()?,
            }),
            _ => Err(unsupported()),
        }
    }

    pub(super) fn differentiate(
        &mut self,
        arg: &Expr,
        vars: &[String],
        partial: bool,
    ) -> Res<Value> {
        if vars.is_empty() {
            return Err(bounds());
        }
        if let Identifier { name } = arg
            && !vars.contains(name)
            && !self.defs.contains_key(name)
            && (!partial || matches!(name.as_str(), "f" | "g" | "h"))
        {
            return Err(unbound(name));
        }
        let mut expr = if let Identifier { name } = arg
            && let Some(def) = self.defs.get(name)
            && !def.parameters.is_empty()
        {
            let body = def.expr.clone();
            if !partial && def.parameters.len() == 1 && vars.iter().all(|x| x == &vars[0]) {
                let param = def.parameters[0].clone();
                self.substitute(&body, &param, &id(&vars[0]), vars)?
            } else {
                self.expand(&body, vars)?
            }
        } else {
            self.expand(arg, vars)?
        };
        for x in vars {
            // At a supplied point the original function must exist as well
            // as its derivative. Differentiating ln(x) alone loses x > 0.
            self.symbolic(&expr)?;
            expr = self.derive(&expr, x)?;
        }
        self.symbolic(&expr)
    }

    pub(super) fn prime(&mut self, arg: &Expr, n: usize, at: Option<Vec<Value>>) -> Res<Value> {
        let mut expr = arg.clone();
        let mut var = None;
        if let Symbol { symbol } = arg
            && lex::function(symbol)
        {
            let x = self.coordinates.first().map_or("x", String::as_str);
            expr = call(symbol, id(x));
            var = Some(x.into());
        } else if let Identifier { name } = arg
            && let Some(def) = self.defs.get(name)
        {
            if def.parameters.len() > 1 {
                return Err(unsupported());
            }
            var = def.parameters.first().cloned();
            expr = def.expr.clone();
        } else if let Identifier { name } = arg
            && (at.is_some() || matches!(name.as_str(), "f" | "g" | "h" | "y"))
        {
            return Err(unbound(name));
        }
        let x = if let Some(v) = var {
            v
        } else if let Some(v) = self.coordinates.first() {
            v.clone()
        } else {
            let mut vars = vec![];
            variables(&expr, &mut vars);
            if vars.len() == 1 {
                vars.remove(0)
            } else {
                "x".into()
            }
        };
        let vars = vec![x.clone(); n];
        if let Some(values) = at {
            let [value]: [Value; 1] = values.try_into().map_err(|_| bad_binding())?;
            self.scoped([(x, value)], |this| this.differentiate(&expr, &vars, false))
        } else {
            self.differentiate(&expr, &vars, false)
        }
    }

    pub(super) fn nabla(&mut self, op: &str, arg: &Expr) -> Res<Value> {
        let mut coords = self.coordinates.clone();
        let arg = match strip(arg) {
            Unary { op, arg } if op == "vec" => strip(arg),
            e => e,
        };
        let source = if let Identifier { name } = arg
            && let Some(def) = self.defs.get(name)
            && !def.parameters.is_empty()
        {
            if coords.is_empty() {
                coords = def.parameters.clone();
            }
            def.expr.clone()
        } else {
            arg.clone()
        };
        let conventional = ["x", "y", "z"].map(str::to_owned);
        let e = self.expand(
            &source,
            if coords.is_empty() {
                &conventional
            } else {
                &coords
            },
        )?;
        let expr = if let Unary { op, arg } = &e
            && op == "vec"
        {
            strip(arg)
        } else {
            strip(&e)
        };
        if matches!(op, "∇" | "∇²") {
            if coords.is_empty() {
                variables(expr, &mut coords);
                coords.retain(|v| !matches!(v.as_str(), "π" | "pi" | "e"));
                coords.sort();
                if coords.is_empty() {
                    coords = conventional.to_vec();
                }
            }
            if coords.len() > limits::FIELDS {
                return Err(Fault::limit("context_fields"));
            }
            let mut out = vec![];
            for x in coords {
                let d = self.derive(expr, &x)?;
                let d = if op == "∇²" {
                    self.derive(&d, &x)?
                } else {
                    d
                };
                out.push(self.symbolic(&d)?);
            }
            if op == "∇²" {
                return out
                    .into_iter()
                    .try_fold(Value::int(0), |a, b| a.binary("+", b));
            }
            return Value::vector(out);
        }
        let Collection { items, .. } = expr else {
            return Err(dimensions());
        };
        let n = items.len();
        if coords.is_empty() {
            coords = conventional.iter().take(n).cloned().collect();
        }
        if coords.len() != n {
            return Err(dimensions());
        }
        if op == "∇·" {
            let mut result = Value::int(0);
            for (field, var) in items.iter().zip(coords) {
                let d = self.derive(field, &var)?;
                result = result.binary("+", self.symbolic(&d)?)?;
            }
            return Ok(result);
        }
        if n != 3 && n != 2 {
            return Err(dimensions());
        }
        let mut result = vec![];
        for i in if n == 3 { 0..3 } else { 2..3 } {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let d = binary(
                self.derive(&items[k], &coords[j])?,
                "-",
                self.derive(&items[j], &coords[k])?,
            )?;
            result.push(self.symbolic(&d)?);
        }
        if n == 2 {
            Ok(result.pop().unwrap())
        } else {
            Value::vector(result)
        }
    }
}
