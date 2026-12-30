//! Content operators also available as ordinary function calls in the
//! linear grammars. Function arguments, domains and predicates stay lazy.
use super::*;
use Value::*;
mod domains;
mod stats;

fn args<'a>(e: &'a Expr, s: &str) -> Option<&'a [Expr]> {
    match e {
        Expr::Apply { function, args } if matches!(&**function,Expr::Identifier{name} if name==s) => {
            Some(args)
        }
        _ => None,
    }
}
fn single<T>(v: &[T]) -> Res<&T> {
    if let [x] = v { Ok(x) } else { Err(domain()) }
}
fn pair<T>(v: &[T]) -> Res<(&T, &T)> {
    if let [a, b] = v {
        Ok((a, b))
    } else {
        Err(domain())
    }
}
fn identifier(e: &Expr) -> Res<String> {
    match e {
        Expr::Identifier { name } => Ok(name.clone()),
        _ => Err(unsupported()),
    }
}
fn integer(v: &Value) -> Res<&BigInt> {
    if let Exact(x) = v
        && x.d.is_one()
    {
        Ok(&x.n)
    } else {
        Err(domain())
    }
}
fn values(v: Value) -> Res<Vec<Value>> {
    match v {
        Set(v) | Vector(v) | List(v) => Ok(v),
        _ => Err(domain()),
    }
}

impl Engine<'_> {
    fn arguments(&mut self, items: &[Expr]) -> Res<Vec<Value>> {
        let mut size = 0;
        let mut result = Vec::with_capacity(items.len());
        for item in items {
            let v = self.eval(item)?;
            size += v.cells();
            if size > limits::SYMBOLIC_NODES {
                return Err(Fault::limit("symbolic_nodes"));
            }
            result.push(v)
        }
        Ok(result)
    }

    fn invoke(&mut self, func: &Expr, values: Vec<Value>) -> Res<Value> {
        self.step()?;
        if self.depth >= limits::DEPTH + 12 {
            return Err(Fault::limit("depth"));
        }
        self.depth += 1;
        let result = self.invoke_inner(func, values);
        self.depth -= 1;
        result
    }
    fn invoke_inner(&mut self, func: &Expr, mut values: Vec<Value>) -> Res<Value> {
        if let Some(params) = args(func, "lambda") {
            let (body, params) = params.split_last().ok_or_else(domain)?;
            if values.len() != params.len() {
                return Err(domain());
            }
            let names = params.iter().map(identifier).collect::<Res<Vec<_>>>()?;
            if names
                .iter()
                .enumerate()
                .any(|(i, k)| names[..i].contains(k))
            {
                return Err(domain());
            }
            return self.scoped(names.into_iter().zip(values), |this| this.eval(body));
        }
        if let Some(parts) = args(func, "restrictedLambda") {
            return self.restricted(parts, values);
        }
        if let Some([f, d]) = args(func, "restriction") {
            let x = single(&values)?.clone();
            // A restricted function can be applied on an infinite domain
            // without enumerating the domain to construct a filtered set.
            let allowed = if let Some([domain, predicate]) = args(d, "suchthat") {
                x.clone().binary("∈", self.eval(domain)?)?.truth()?
                    && self.invoke(predicate, vec![x])?.truth()?
            } else {
                x.binary("∈", self.eval(d)?)?.truth()?
            };
            if !allowed {
                return Err(domain());
            }
            return self.invoke(f, values);
        }
        if let Some([_, Expr::Text { text }, ..]) = args(func, "csymbol")
            && self.defs.contains_key(text)
        {
            // External dictionaries cannot silently acquire the semantics
            // of a built-in just by using its name.
            return self.apply(text, values);
        }
        if let Some(steps) = args(func, "compose").or_else(|| args(func, "right_compose")) {
            let reverse = args(func, "compose").is_some();
            for i in 0..steps.len() {
                let f = &steps[if reverse { steps.len() - 1 - i } else { i }];
                values = vec![self.invoke(f, values)?]
            }
            return single(&values).cloned();
        }
        if let Some([target]) = args(func, "inverse") {
            let name = match target {
                Expr::Identifier { name } | Expr::Symbol { symbol: name } => name.as_str(),
                _ => return Err(unsupported()),
            };
            let inverse = match name {
                "exp" => "ln",
                "ln" => "exp",
                "sin" => "arcsin",
                "cos" => "arccos",
                "tan" => "arctan",
                "arcsin" => "sin",
                "arccos" => "cos",
                "arctan" => "tan",
                "sinh" => "arcsinh",
                "tanh" => "arctanh",
                "cosh" => "arccosh",
                "arcsinh" => "sinh",
                "arctanh" => "tanh",
                "arccosh" => "cosh",
                _ => return Err(unsupported()),
            };
            return self.invoke(&symbolic::id(inverse), values);
        }
        if let Some([Expr::Text { text }]) = args(func, "operator") {
            if text == "ident" {
                return single(&values).cloned();
            }
            if text == "root" {
                return single(&values)?.clone().root(2);
            }
            if text == "factorial" {
                return single(&values)?.clone().factorial(1);
            }
            return self.invoke(&symbolic::id(text), values);
        }
        if let Expr::Symbol { symbol: s } = func
            && !lex::function(s)
        {
            if s == "√" {
                return single(&values)?.clone().root(2);
            }
            if s == "!" {
                return single(&values)?.clone().factorial(1);
            }
            if s == "-" && values.len() == 1 {
                return values.pop().unwrap().neg();
            }
            let mut it = values.into_iter();
            let init = it.next().ok_or_else(domain)?;
            return it.try_fold(init, |a, b| a.binary(s, b));
        }
        let name = match func {
            Expr::Identifier { name } | Expr::Symbol { symbol: name } => name,
            _ => return Err(unsupported()),
        };
        if lex::function(name) {
            let v = single(&values)?;
            return self.function_value(name, v.clone(), &v.tree());
        }
        if self.defs.contains_key(name) {
            return self.apply(name, values);
        }
        let items = values.iter().map(Value::tree).collect::<Vec<_>>();
        self.content_operation(name, &items)?
            .ok_or_else(unsupported)
    }

    pub(super) fn content_operation(&mut self, name: &str, items: &[Expr]) -> Res<Option<Value>> {
        let v = match name {
            "boxed" => self.eval(single(items)?)?,
            "apply" => {
                let (func, params) = items.split_first().ok_or_else(domain)?;
                let values = self.arguments(params)?;
                self.invoke(func, values)?
            }
            "applyToList" | "predicateOnList" => {
                let (f, items) = pair(items)?;
                let values = values(self.eval(items)?)?;
                if name == "applyToList" {
                    self.invoke(f, values)?
                } else {
                    for pair in values.windows(2) {
                        if !self.invoke(f, pair.to_vec())?.truth()? {
                            return Ok(Some(Truth(false)));
                        }
                    }
                    Truth(true)
                }
            }
            "cerror" => return Err(domain()),
            "csymbol"
                if let [_, Expr::Text { text }, ..] = items
                    && self.defs.contains_key(text) =>
            {
                self.apply(text, vec![])?
            }
            "csymbol" | "bind" | "typedNumber" | "identifier" | "operator" | "constant"
            | "bytes" => return Err(unsupported()),
            "grad" | "curl" | "laplacian" | "divergence" => {
                let (expr, vars) = items.split_last().ok_or_else(domain)?;
                let names = vars.iter().map(identifier).collect::<Res<Vec<_>>>()?;
                let prev = std::mem::replace(&mut self.coordinates, names);
                let result = self.nabla(
                    match name {
                        "grad" => "∇",
                        "curl" => "∇×",
                        "divergence" => "∇·",
                        _ => "∇²",
                    },
                    expr,
                );
                self.coordinates = prev;
                result?
            }
            "setBuilder" | "listBuilder" | "matrixBuilder" | "vectorBuilder" | "rowBuilder"
            | "over" | "sumOver" | "productOver" | "forallOver" | "existsOver" => {
                self.construct(name, items)?
            }
            "map" | "suchthat" | "listMap" | "listSuchThat" | "image" if items.len() == 2 => {
                let (f, domain) = pair(items)?;
                let filter = matches!(name, "suchthat" | "listSuchThat");
                let (f, domain) = if filter { (domain, f) } else { (f, domain) };
                let collection = self.eval(domain)?;
                let list = matches!(name, "listMap" | "listSuchThat")
                    || name == "image" && matches!(collection, List(_));
                let mut out = vec![];
                let mut total = 1;
                for x in values(collection)? {
                    let val = self.invoke(f, vec![x.clone()])?;
                    let y = if filter {
                        if !val.truth()? {
                            continue;
                        }
                        x
                    } else {
                        val
                    };
                    total += y.cells();
                    if total > limits::SYMBOLIC_NODES {
                        return Err(Fault::limit("symbolic_nodes"));
                    }
                    out.push(y)
                }
                if list { List(out) } else { Value::set(out)? }
            }
            "interval" | "openInterval" | "openClosed" | "closedOpen" | "orientedInterval" => {
                let (a, b) = pair(items)?;
                Value::interval(
                    self.eval(a)?,
                    self.eval(b)?,
                    matches!(name, "closedOpen" | "interval" | "orientedInterval"),
                    matches!(name, "openClosed" | "interval" | "orientedInterval"),
                )?
            }
            "integerInterval" => {
                let (a, b) = pair(items)?;
                let (a, b) = (self.eval(a)?.integer()?, self.eval(b)?.integer()?);
                if a <= b && b.abs_diff(a) >= limits::NODES as u64 {
                    return Err(Fault::limit("nodes"));
                }
                Set((a..=b).map(Value::int).collect())
            }
            "matrixOf" => {
                let rows = self
                    .arguments(items)?
                    .into_iter()
                    .map(|row| match row {
                        List(cells) | Vector(cells) => Ok(cells),
                        _ => Err(domain()),
                    })
                    .collect::<Res<Vec<_>>>()?;
                if rows.is_empty()
                    || rows[0].is_empty()
                    || rows.iter().any(|r| r.len() != rows[0].len())
                {
                    return Err(domain());
                }
                Matrix(rows)
            }
            "list" | "matrixRow" | "multiset" | "lexicographicList" | "numericList" => {
                let mut data = self.arguments(items)?;
                if name == "numericList" {
                    stats::sort(&mut data)?
                }
                if name == "lexicographicList" {
                    data.sort_by_cached_key(Value::show)
                }
                List(data)
            }
            "moment" => self.moment(items)?,
            "gcd" | "lcm" | "max" | "min" | "mean" | "sdev" | "variance" | "median" | "mode"
            | "xor" | "cartesianproduct" | "subset" | "prsubset" => {
                let data = self.arguments(items)?;
                self.aggregate(name, data)?
            }
            "quotient" | "rem" | "factorof" => {
                let (a, b) = pair(items)?;
                let (x, y) = (self.eval(a)?, self.eval(b)?);
                let (x, y) = (integer(&x)?, integer(&y)?);
                match name {
                    "factorof" => Truth(!x.is_zero() && (y % x).is_zero()),
                    _ if y.is_zero() => return Err(domain()),
                    "quotient" => Value::int(x / y),
                    _ => Value::int(x % y),
                }
            }
            "notprsubset" => {
                let (a, b) = pair(items)?;
                Truth(!self.eval(a)?.binary("⊊", self.eval(b)?)?.truth()?)
            }
            "complex" | "polar" => {
                let (a, b) = pair(items)?;
                let (x, y) = (self.eval(a)?.float()?, self.eval(b)?.float()?);
                if name == "polar" {
                    if x < 0. {
                        return Err(domain());
                    }
                    Value::from_complex(x * y.cos(), x * y.sin())?
                } else {
                    Value::from_complex(x, y)?
                }
            }
            "ratio" | "percent" => {
                if name == "ratio" {
                    let (a, b) = pair(items)?;
                    self.eval(a)?.binary("/", self.eval(b)?)?
                } else {
                    self.eval(single(items)?)?.binary("/", Value::int(100))?
                }
            }
            "arccosh" | "arccot" | "arccoth" | "arccsc" | "arccsch" | "arcsec" | "arcsech"
            | "arcsinh" | "arctanh" | "sech" | "csch" | "coth" | "floor" | "ceiling" | "trunc"
            | "round" | "conjugate" | "arg" | "real" | "imaginary" | "card" | "float64"
            | "ident" | "inverse" | "first" | "rest" | "domain" | "codomain" | "image" => {
                let arg = single(items)?;
                if matches!(name, "domain" | "codomain" | "image") {
                    return self.function_set(name, arg).map(Some);
                }
                elementary(name, self.eval(arg)?)?
            }
            "cons" => {
                let (a, b) = pair(items)?;
                let mut result = values(self.eval(b)?)?;
                result.insert(0, self.eval(a)?);
                List(result)
            }
            "append" => {
                let (a, b) = pair(items)?;
                let mut result = values(self.eval(a)?)?;
                result.extend(values(self.eval(b)?)?);
                List(result)
            }
            "reverse" => {
                let mut result = values(self.eval(single(items)?)?)?;
                result.reverse();
                List(result)
            }
            _ => return Ok(None),
        };
        Ok(Some(v))
    }
}

fn elementary(name: &str, v: Value) -> Res<Value> {
    Ok(match name {
        "ident" => v,
        "inverse" => v.binary("^", Value::int(-1))?,
        "card" => match v {
            Set(a) | List(a) | Vector(a) => Value::int(a.len()),
            Interval(..) | Open(..) | Domain(_) => Infinity(1),
            _ => return Err(domain()),
        },
        "first" | "rest" => {
            let mut list = values(v)?;
            if list.is_empty() {
                return Err(domain());
            }
            if name == "first" {
                list.remove(0)
            } else {
                list.remove(0);
                List(list)
            }
        }
        "conjugate" | "real" | "imaginary" | "arg" => match v {
            Exact(_) | Real(_) if name != "arg" => {
                if name == "imaginary" {
                    Value::int(0)
                } else {
                    v
                }
            }
            _ => {
                let (x, y) = v.complex()?;
                match name {
                    "conjugate" => Value::from_complex(x, -y)?,
                    "real" => Value::real(x)?,
                    "imaginary" => Value::real(y)?,
                    _ if x == 0. && y == 0. => return Err(domain()),
                    _ => Value::real(y.atan2(x))?,
                }
            }
        },
        "floor" | "ceiling" | "trunc" | "round" => {
            let n = match v {
                Exact(r) => match name {
                    "floor" => r.n.div_floor(&r.d),
                    "ceiling" => r.n.div_ceil(&r.d),
                    "round" => (r.n.abs() * 2 + &r.d) / (&r.d * 2) * r.n.signum(),
                    _ => r.n / r.d,
                },
                Real(v) => {
                    use num_traits::FromPrimitive;
                    BigInt::from_f64(match name {
                        "floor" => v.floor(),
                        "ceiling" => v.ceil(),
                        "round" => v.round(),
                        _ => v.trunc(),
                    })
                    .ok_or_else(domain)?
                }
                _ => return Err(domain()),
            };
            Value::int(n)
        }
        _ => {
            let x = v.float()?;
            if !x.is_finite() {
                return Err(domain());
            }
            if matches!(v, Exact(_)) && x == 0. {
                if matches!(name, "arcsinh" | "arctanh") {
                    return Ok(Value::int(0));
                }
                if name == "sech" {
                    return Ok(Value::int(1));
                }
            }
            if matches!(v, Exact(_)) && x == 1. && matches!(name, "arccosh" | "arcsech" | "arcsec")
            {
                return Ok(Value::int(0));
            }
            Value::real(match name {
                "float64" => x,
                "arccosh" => x.acosh(),
                "arccot" => 1_f64.atan2(x),
                "arccoth" => (1. / x).atanh(),
                "arccsc" => (1. / x).asin(),
                "arccsch" => (1. / x).asinh(),
                "arcsec" => (1. / x).acos(),
                "arcsech" => (1. / x).acosh(),
                "arcsinh" => x.asinh(),
                "arctanh" => x.atanh(),
                "sech" => 1. / x.cosh(),
                "csch" => 1. / x.sinh(),
                "coth" => 1. / x.tanh(),
                _ => return Err(unsupported()),
            })?
        }
    })
}
