//! Direct applications, variable arity operators and Strict CD applications.
use super::*;

pub(super) fn assoc(op: &str, a: Expr, b: Expr) -> Expr {
    // Make structural precedence visible in linear formats, including
    // negative bases and nested powers. The exponent already owns a slot.
    let slot = |x: Expr, right: bool| {
        let needs = match &x {
            Expr::Binary { op: inner, .. } => {
                let (l, r) = parser::binding(op);
                let (il, ir) = parser::binding(inner);
                if right { op != "^" && il < r } else { ir <= l }
            }
            Expr::Unary { op: s, .. } if matches!(s.as_str(), "+" | "-" | "±" | "∓") => {
                op == "^" && !right
            }
            // A delimited body fixes the endpoint in every exported notation.
            Expr::Quantifier { body: None, .. } => op != "^" || !right,
            Expr::Large { body: None, .. } => op == "^" && !right,
            _ => false,
        };
        if needs { group(x) } else { x }
    };
    binary(op, slot(a, false), slot(b, true))
}

pub(super) fn target<'a, 'b>(n: Xml<'a, 'b>) -> Res<Xml<'a, 'b>> {
    let mut op = n;
    for _ in 0..limits::XML_DEPTH {
        op = match tag(op) {
            "fn" => one(op)?,
            "semantics" => check::primary(op).ok_or_else(invalid)?,
            _ => return Ok(op),
        }
    }
    Err(Fault::limit("xml_depth"))
}
fn atomic(x: Expr) -> Expr {
    let needs_group = match &x {
        Expr::Unary { op, .. } => matches!(op.as_str(), "+" | "-" | "±" | "∓"),
        Expr::Quantifier { body, .. } | Expr::Large { body, .. } => body.is_none(),
        Expr::Binary { .. } => true,
        _ => false,
    };
    if needs_group { group(x) } else { x }
}
fn postfix_base(x: Expr) -> Expr {
    if matches!(&x, Expr::Binary { op, .. } if op == "^") {
        x
    } else {
        atomic(x)
    }
}
fn differential_start(x: &Expr) -> bool {
    match x {
        Expr::Identifier { name } => name.starts_with('d') && name.len() <= 2,
        Expr::Binary { left, .. }
        | Expr::Subscript { base: left, .. }
        | Expr::Apply { function: left, .. }
        | Expr::Postfix { arg: left, .. } => differential_start(left),
        Expr::Symbol { symbol } => symbol == "ⅆ" || symbol == "∂",
        Expr::Unary { op, .. } => op == "∂",
        _ => false,
    }
}
fn single(mut args: Vec<Expr>) -> Res<Expr> {
    if args.len() != 1 {
        return Err(invalid());
    }
    Ok(args.pop().unwrap())
}
fn pair(mut args: Vec<Expr>) -> Res<(Expr, Expr)> {
    if args.len() != 2 {
        return Err(invalid());
    }
    let b = args.pop().unwrap();
    Ok((args.pop().unwrap(), b))
}
fn log(base: Expr, arg: Expr) -> Expr {
    Expr::Apply {
        function: Box::new(Expr::Subscript {
            base: Box::new(id("log")),
            index: Box::new(base),
        }),
        args: vec![arg],
    }
}
fn plain_call(name: &str, args: Vec<Expr>) -> Res<Expr> {
    if lex::function(name) {
        Ok(Expr::Call {
            name: name.into(),
            arg: Box::new(single(args)?),
        })
    } else if args.is_empty() {
        Ok(call("apply", vec![id(name)]))
    } else {
        Ok(call(name, args))
    }
}
fn native_arg(name: &str, args: Vec<Expr>) -> Res<Expr> {
    if matches!(name, "applyToList" | "predicateOnList") && args.len() == 2 {
        return plain_call(name, args);
    }
    if args.is_empty() {
        return Ok(call("apply", vec![call("operator", vec![string(name)])]));
    }
    if name == "image" && args.len() == 2 {
        return plain_call(name, args);
    }
    if !matches!(
        name,
        "mean"
            | "sdev"
            | "variance"
            | "mode"
            | "median"
            | "min"
            | "max"
            | "gcd"
            | "lcm"
            | "xor"
            | "cartesianproduct"
            | "compose"
            | "moment"
            | "partialOf"
            | "list"
            | "multiset"
            | "piecewise"
            | "piece"
            | "matrixRow"
            | "declare"
            | "setBuilder"
            | "listBuilder"
            | "apply"
            | "right_compose"
            | "momentabout"
            | "nthdiff"
    ) && args.len() != dictionary::fixed_arity(name).unwrap_or(1)
    {
        return Err(invalid());
    }
    plain_call(name, args)
}

impl<'a, 'b> Decoder<'_, 'a, 'b> {
    pub(super) fn apply(&mut self, n: Xml<'a, 'b>, items: &[Xml<'a, 'b>]) -> Res<Expr> {
        let (&operator, items) = items.split_first().ok_or_else(invalid)?;
        let mut op = target(operator)?;
        let mut seen = HashSet::new();
        while tag(op) == "share" {
            if !seen.insert(op.id()) || seen.len() > limits::DEPTH {
                return Err(Fault::format(crate::tr().xml_share()));
            }
            op = target(*self.ids.get(check::reference(op)?).ok_or_else(invalid)?)?;
        }
        let name = if tag(op) == "csymbol" || dictionary::operator(tag(op)) {
            dictionary::resolve(op)
        } else {
            None
        };
        let strict = tag(op) == "csymbol";
        let quals = items.iter().any(|v| bind::qualifier(tag(*v)));
        // An explicit apply treats the head as an expression in its own
        // right. Decoding it as a native call first would discard e.g.
        // operator("grad") or turn apply(f_2; x) into f₂(x).
        if tag(n) == "apply" && marked(n, EXPLICIT_APPLY) && !quals {
            let mut args = Vec::with_capacity(items.len() + 1);
            args.push(self.read(operator)?);
            args.extend(self.read_many(items)?);
            return Ok(call("apply", args));
        }
        if let Some(name) = name {
            if tag(n) == "apply"
                && !quals
                && marked(n, NAMED_CALL)
                && let Some(alias) = named_call(name, items.len())
            {
                return Ok(call(alias, self.read_many(items)?));
            }
            if name == "partialdiff" && !quals && items.len() == 2 {
                let args = self.read_many(items)?;
                return self.strict(name, &args)?.ok_or_else(invalid);
            }
            if matches!(
                name,
                "int"
                    | "sum"
                    | "product"
                    | "limit"
                    | "diff"
                    | "partialdiff"
                    | "forall"
                    | "exists"
                    | "lambda"
                    | "contourIntegral"
                    | "surfaceIntegral"
                    | "volumeIntegral"
            ) && (!strict || quals || name == "lambda" || tag(n) == "bind")
                || quals
                    && matches!(
                        name,
                        "grad" | "curl" | "laplacian" | "divergence" | "union" | "intersect"
                    )
            {
                return self.binding(name, items);
            }
            if matches!(name, "root" | "log")
                && let [q, body] = items
                && tag(*q) == if name == "root" { "degree" } else { "logbase" }
            {
                let base = self.read(one(*q)?)?;
                let x = self.read(*body)?;
                return Ok(if name == "log" {
                    log(base, x)
                } else {
                    Expr::Root {
                        degree: Some(Box::new(base)),
                        radicand: Box::new(x),
                    }
                });
            }
        }
        let args = if quals {
            self.qualified(items)?
        } else {
            self.read_many(items)?
        };
        let Some(name) = name else {
            if tag(op) == "ci" && !quals && tag(n) != "bind" && elements(op).is_empty() {
                let key = leaf(op);
                if identifier::validate(&key).is_ok()
                    && (!lex::reserved(&key) || lex::function(&key))
                {
                    return plain_call(&key, args);
                }
            }
            let function = self.read(op)?;
            // Strict calculus differentiates functions, which are often
            // immediately applied. Keep the complete lambda parameter list,
            // including coordinates not used by a partial derivative.
            if matches!(
                function,
                Expr::Derivative { .. }
                    | Expr::Large {
                        lower: None,
                        upper: None,
                        ..
                    }
            ) && tag(op) == "apply"
                && let Some(&last) = elements(op).last()
                && matches!(tag(last), "bind" | "lambda")
                && let Some((_, params)) =
                    application(&self.read(last)?, "lambda").and_then(|xs| xs.split_last())
            {
                if params == args.as_slice() {
                    return Ok(function);
                }
                let mut closure = params.to_vec();
                closure.push(function);
                let mut parts = vec![call("lambda", closure)];
                parts.extend(args);
                return Ok(call("apply", parts));
            }
            if matches!(function, Expr::Subscript { .. } | Expr::Postfix { .. })
                && tag(n) == "apply"
                && !quals
            {
                return Ok(Expr::Apply {
                    function: Box::new(function),
                    args,
                });
            }
            let mut v = vec![function];
            v.extend(args);
            return Ok(call(if tag(n) == "bind" { "bind" } else { "apply" }, v));
        };
        if quals {
            if name == "moment" {
                return native_arg(name, args);
            }
            if items
                .iter()
                .any(|q| matches!(tag(*q), "momentabout" | "logbase" | "degree"))
            {
                return Err(invalid());
            }
            let mut data = vec![string(name)];
            data.extend(args);
            return Ok(call("over", data));
        }
        // The default root index and log base are explicit in Strict Content.
        // Validate the operands before restoring their abbreviated spelling.
        if strict {
            match (name, n.attribute("class"), args.as_slice()) {
                ("moment", _, [degree, about, samples @ ..]) if !samples.is_empty() => {
                    let mut parts = Vec::with_capacity(args.len());
                    if !marked(n, DEFAULT_DEGREE)
                        || !matches!(degree, Expr::Number { literal } if literal == "1")
                    {
                        parts.push(call("degree", vec![degree.clone()]));
                    }
                    if !marked(n, DEFAULT_ABOUT)
                        || !matches!(about, Expr::Number { literal } if literal == "0")
                    {
                        parts.push(call("momentabout", vec![about.clone()]));
                    }
                    parts.extend_from_slice(samples);
                    return Ok(call("moment", parts));
                }
                ("ident", Some("numera-group"), [x]) => return Ok(group(x.clone())),
                ("ident", Some("numera-boxed"), [_]) => return Ok(call("boxed", args)),
                ("root", Some("numera-sqrt"), [x, Expr::Number { literal }]) if literal == "2" => {
                    return Ok(Expr::Root {
                        degree: None,
                        radicand: Box::new(x.clone()),
                    });
                }
                ("log", Some("numera-decimal-log"), [Expr::Number { literal }, x])
                    if literal == "10" =>
                {
                    return plain_call("log", vec![x.clone()]);
                }
                (
                    "min" | "max",
                    Some("numera-arguments"),
                    [
                        Expr::Collection {
                            kind: CollectionKind::Set,
                            items,
                        },
                    ],
                ) if items.len() > 1 => {
                    return plain_call(name, items.clone());
                }
                ("matrix", _, columns)
                    if op.attribute("cd") == Some("linalg3") && !columns.is_empty() =>
                {
                    let mut rows: Vec<Vec<Expr>> = Vec::new();
                    for column in columns {
                        let Expr::Collection {
                            kind: CollectionKind::Vector,
                            items,
                        } = column
                        else {
                            return Err(invalid());
                        };
                        if rows.is_empty() {
                            rows.resize_with(items.len(), Vec::new);
                        }
                        if rows.len() != items.len() || rows.is_empty() {
                            return Err(invalid());
                        }
                        for (row, v) in rows.iter_mut().zip(items) {
                            row.push(v.clone())
                        }
                    }
                    return Ok(Expr::Matrix {
                        style: MatrixStyle::Plain,
                        rows,
                    });
                }
                _ => {}
            }
        }
        if strict && let Some(mut expr) = self.strict(name, &args)? {
            if let Some(class) = n.attribute("class").and_then(|v| v.strip_prefix("numera-")) {
                if name == "list" && !args.is_empty() {
                    if class == "tuple" && args.len() >= 2 {
                        return Ok(collection(CollectionKind::Tuple, args));
                    }
                    if matches!(class, "numericList" | "lexicographicList") {
                        return Ok(call(class, args));
                    }
                }
                if let Expr::Matrix { style, .. } = &mut expr
                    && let Some(kind) = MatrixStyle::from_name(class)
                {
                    *style = kind;
                }
            }
            return Ok(expr);
        }
        if name == "minus" && args.len() == 1 || name == "negate" {
            let arg = single(args)?;
            let inner = if matches!(&arg,Expr::Binary{op,..} if parser::binding(op).0<11) {
                group(arg)
            } else {
                arg
            };
            return Ok(unary("-", inner));
        }
        if name == "divide" && n.attribute("class") != Some("numera-inline") || name == "rational" {
            let (a, b) = pair(args)?;
            // Explicit divide(dx,dy) is a quotient, even though its usual
            // typeset form would be recognized as a Leibniz derivative.
            let a = if differential_start(&a) && differential_start(&b) {
                group(a)
            } else {
                a
            };
            return Ok(Expr::Fraction {
                numerator: Box::new(a),
                denominator: Box::new(b),
            });
        }
        if let Some(sign) = dictionary::infix(name) {
            if !dictionary::infix_arity(name, args.len()) {
                return Err(invalid());
            }
            if args.len() < 2 {
                return Ok(args.into_iter().next().unwrap_or_else(|| match name {
                    "plus" => num(0),
                    "times" => num(1),
                    "and" => symbol("⊤"),
                    "or" => symbol("⊥"),
                    "union" => symbol("∅"),
                    _ => id("universalSet"),
                }));
            }
            if args.len() > limits::DEPTH {
                return Err(Fault::limit("depth"));
            }
            if args.len() > 2 && matches!(name, "prsubset" | "subset") {
                return Ok(call(name, args));
            }
            let mut args = args.into_iter();
            let mut expr = args.next().unwrap();
            for mut b in args {
                if name == "tendsto"
                    && let Some(direction @ ("above" | "below")) = op.attribute("type")
                {
                    b = post(
                        if direction == "above" { "⁺" } else { "⁻" },
                        postfix_base(b),
                    )
                }
                expr = assoc(sign, expr, b)
            }
            return Ok(expr);
        }
        match name {
            "root" => {
                let (x, d) = if args.len() == 1 {
                    (single(args)?, None)
                } else {
                    let (x, d) = pair(args)?;
                    (x, Some(Box::new(d)))
                };
                Ok(Expr::Root {
                    degree: d,
                    radicand: Box::new(x),
                })
            }
            "log" if args.len() == 2 => {
                let (base, x) = pair(args)?;
                Ok(log(base, x))
            }
            "binomial" => {
                let (a, b) = pair(args)?;
                Ok(Expr::Binomial {
                    n: Box::new(a),
                    k: Box::new(b),
                })
            }
            "factorial" | "doubleFactorial" => {
                let arg = postfix_base(single(args)?);
                // Two nested single factorials require a visible group.
                // A double factorial has its own unambiguous spelling.
                let arg = if name == "factorial"
                    && matches!(&arg, Expr::Postfix { op, .. } if op == "!")
                {
                    group(arg)
                } else {
                    arg
                };
                Ok(post(if name == "factorial" { "!" } else { "!!" }, arg))
            }
            "selector" | "vector_selector" | "matrix_selector" => {
                let mut v = args;
                if v.len() < 2 {
                    return Err(invalid());
                }
                let base = if name == "selector" {
                    v.remove(0)
                } else {
                    v.pop().unwrap()
                };
                let index = if v.len() == 1 {
                    v.pop().unwrap()
                } else {
                    collection(CollectionKind::Tuple, v)
                };
                Ok(Expr::Subscript {
                    base: Box::new(atomic(base)),
                    index: Box::new(index),
                })
            }
            "transpose" => Ok(assoc("^", single(args)?, id("T"))),
            "grad" | "curl" | "divergence" | "laplacian" | "not" | "vec" | "positive" => {
                let x = single(args)?;
                Ok(unary(
                    match name {
                        "grad" => "∇",
                        "curl" => "∇×",
                        "divergence" => "∇·",
                        "laplacian" => "∇²",
                        "not" => "¬",
                        "vec" => "vec",
                        _ => "+",
                    },
                    x,
                ))
            }
            "determinant" => plain_call("det", args),
            "trace" => plain_call("tr", args),
            "complex_cartesian" | "complex_polar" => native_arg(
                if name == "complex_polar" {
                    "polar"
                } else {
                    "complex"
                },
                args,
            ),
            "percent" | "ratio" | "binary" | "unary" | "postfix" | "derivative" | "large"
            | "symbol" | "quantifier" | "call" | "intervalList" | "subscript"
                if strict && op.attribute("cd") == Some("numera") =>
            {
                write::extension(name, args)
            }
            _ if dictionary::constant(name).is_some() => Err(invalid()),
            _ => native_arg(name, args),
        }
    }

    fn strict(&mut self, name: &str, args: &[Expr]) -> Res<Option<Expr>> {
        let lambda = |e: &Expr| -> Option<(String, Expr)> {
            if let Some([Expr::Identifier { name }, body]) = application(e, "lambda") {
                return Some((name.clone(), body.clone()));
            }
            // Strict definite integrals, limits and finite folds also accept
            // a named function in place of a lambda. Eta-expand it with a
            // local coordinate so the symbolic engine can use bindings.
            if !matches!(name, "defint" | "sum" | "product" | "limit" | "int") {
                return None;
            }
            let v = if matches!(name, "sum" | "product") {
                "k"
            } else {
                "x"
            };
            let v = if matches_name(e, v) { "t" } else { v };
            let body = match e {
                Expr::Identifier { name } => plain_call(name, vec![id(v)]).ok()?,
                Expr::Symbol { symbol } if lex::function(symbol) => {
                    plain_call(symbol, vec![id(v)]).ok()?
                }
                _ if application(e, "csymbol").is_some() => call("apply", vec![e.clone(), id(v)]),
                _ => return None,
            };
            Some((v.to_owned(), body))
        };
        let res = match (name, args) {
            (
                "interval_cc" | "interval_co" | "interval_oc" | "interval_oo" | "integer_interval"
                | "oriented_interval",
                [a, b],
            ) => {
                if name == "interval_cc" {
                    collection(CollectionKind::Interval, args.to_vec())
                } else {
                    call(
                        match name {
                            "interval_co" => "closedOpen",
                            "interval_oc" => "openClosed",
                            "interval_oo" => "openInterval",
                            "oriented_interval" => "orientedInterval",
                            _ => "integerInterval",
                        },
                        vec![a.clone(), b.clone()],
                    )
                }
            }
            ("list", v) if !v.is_empty() => call("list", args.to_vec()),
            ("list", []) => id("emptyList"),
            ("multiset", []) => id("emptyMultiset"),
            ("vector", []) => id("emptyVector"),
            ("matrixrow", []) => id("emptyRow"),
            ("matrix", []) => id("emptyMatrix"),
            ("piecewise", []) => id("emptyPiecewise"),
            ("set", _) => collection(CollectionKind::Set, args.to_vec()),
            ("vector" | "matrixcolumn", _) if !args.is_empty() => {
                collection(CollectionKind::Vector, args.to_vec())
            }
            ("matrixrow", _) => call("matrixRow", args.to_vec()),
            ("matrix", _) if args.iter().all(|e| matches_name(e, "emptyRow")) => {
                call("matrixOf", args.to_vec())
            }
            ("matrix", _) if !args.is_empty() => {
                let rows = args
                    .iter()
                    .map(|x| {
                        if let Expr::Collection {
                            kind: CollectionKind::Vector,
                            items,
                        } = x
                        {
                            return Ok(items.clone());
                        }
                        application(x, "matrixRow")
                            .map(<[Expr]>::to_vec)
                            .ok_or_else(invalid)
                    })
                    .collect::<Res<Vec<_>>>()?;
                if rows[0].is_empty() || rows.iter().any(|r| r.len() != rows[0].len()) {
                    return Err(invalid());
                }
                Expr::Matrix {
                    style: MatrixStyle::Plain,
                    rows,
                }
            }
            ("based_integer" | "based_float", [Expr::Number { literal }, Expr::Text { text }]) => {
                numbers::radix(
                    self.job,
                    text,
                    literal.parse().map_err(|_| invalid())?,
                    name == "based_integer",
                )?
            }
            ("bigfloat", [mantissa, base, exp]) => {
                assoc("*", mantissa.clone(), assoc("^", base.clone(), exp.clone()))
            }
            ("defint", [domain, f])
                if application(f, "lambda").is_some_and(|p| matches!(p.len(), 3 | 4)) =>
            {
                let (body, params) = application(f, "lambda").unwrap().split_last().unwrap();
                let vars = params
                    .iter()
                    .map(|p| match p {
                        Expr::Identifier { name } => Ok(name.clone()),
                        _ => Err(invalid()),
                    })
                    .collect::<Res<Vec<_>>>()?;
                let (lo, hi) = if let Some(ranges) = application(domain, "cartesianproduct")
                    && ranges.len() == vars.len()
                    && ranges.windows(2).all(|p| p[0] == p[1])
                    && let Some([a, b]) = application(&ranges[0], "orientedInterval")
                {
                    (a.clone(), Some(Box::new(b.clone())))
                } else {
                    (domain.clone(), None)
                };
                Expr::Large {
                    op: if vars.len() == 2 { "∬" } else { "∭" }.into(),
                    lower: Some(Box::new(lo)),
                    upper: hi,
                    body: Some(Box::new(body.clone())),
                    differentials: vars,
                }
            }
            ("sum" | "product" | "defint", [domain, f]) if lambda(f).is_some() => {
                let (v, body) = lambda(f).unwrap();
                let integral = name == "defint";
                let endpoints = if let Expr::Collection {
                    kind: CollectionKind::Interval,
                    items,
                } = domain
                {
                    Some(items.as_slice())
                } else {
                    application(domain, "integerInterval")
                        .or_else(|| application(domain, "orientedInterval"))
                };
                let (lo, hi) = if let Some([a, b]) = endpoints {
                    (
                        if integral {
                            a.clone()
                        } else {
                            binary("=", id(&v), a.clone())
                        },
                        Some(Box::new(b.clone())),
                    )
                } else {
                    (
                        if integral {
                            domain.clone()
                        } else {
                            binary("∈", id(&v), domain.clone())
                        },
                        None,
                    )
                };
                Expr::Large {
                    op: match name {
                        "sum" => "∑",
                        "product" => "∏",
                        _ => "∫",
                    }
                    .into(),
                    lower: Some(Box::new(lo)),
                    upper: hi,
                    body: Some(Box::new(body)),
                    differentials: if integral { vec![v] } else { vec![] },
                }
            }
            ("int" | "diff", [f]) if lambda(f).is_some() => {
                let (v, body) = lambda(f).unwrap();
                if name == "int" {
                    Expr::Large {
                        op: "∫".into(),
                        lower: None,
                        upper: None,
                        body: Some(Box::new(body)),
                        differentials: vec![v],
                    }
                } else {
                    Expr::Derivative {
                        partial: false,
                        variables: vec![v],
                        arg: Some(Box::new(body)),
                    }
                }
            }
            ("limit", [point, dir, f]) if lambda(f).is_some() => {
                let (v, body) = lambda(f).unwrap();
                let side = match application(dir, "operator") {
                    Some([Expr::Text { text }]) => text.as_str(),
                    _ => return Err(invalid()),
                };
                let bound = match side {
                    "above" => post("⁺", point.clone()),
                    "below" => post("⁻", point.clone()),
                    "null" | "both_sides" => point.clone(),
                    _ => return Err(invalid()),
                };
                Expr::Large {
                    op: "lim".into(),
                    lower: Some(Box::new(binary("→", id(v), bound))),
                    upper: None,
                    body: Some(Box::new(body)),
                    differentials: vec![],
                }
            }
            ("partialdiff", [orders, f]) => {
                let Some(parts) = application(f, "lambda") else {
                    return Ok(Some(call("partialOf", args.to_vec())));
                };
                let (body, params) = parts.split_last().ok_or_else(invalid)?;
                let indices = match orders {
                    Expr::Collection { items, .. } => items.as_slice(),
                    x => application(x, "list").unwrap_or(std::slice::from_ref(x)),
                };
                let mut vars = vec![];
                for index in indices {
                    let Expr::Number { literal } = index else {
                        return Err(invalid());
                    };
                    let i = literal
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_sub(1))
                        .ok_or_else(invalid)?;
                    let Some(Expr::Identifier { name }) = params.get(i) else {
                        return Err(invalid());
                    };
                    vars.push(name.clone())
                }
                if vars.is_empty() || vars.len() > limits::DEPTH {
                    return Err(invalid());
                }
                Expr::Derivative {
                    partial: true,
                    variables: vars,
                    arg: Some(Box::new(body.clone())),
                }
            }
            ("partialdiffdegree", [orders, total, f]) => {
                let Some(parts) = application(f, "lambda") else {
                    return Ok(Some(call("partialDegrees", args.to_vec())));
                };
                let (body, params) = parts.split_last().ok_or_else(invalid)?;
                let degrees = application(orders, "list").ok_or_else(invalid)?;
                if params.len() != degrees.len() {
                    return Err(invalid());
                }
                let mut variables = vec![];
                for (var, d) in params.iter().zip(degrees) {
                    let (Expr::Identifier { name }, Expr::Number { literal }) = (var, d) else {
                        return Ok(Some(call("partialDegrees", args.to_vec())));
                    };
                    let degree = literal.parse::<usize>().map_err(|_| invalid())?;
                    if degree > limits::DEPTH - variables.len() {
                        return Err(Fault::limit("derivative_order"));
                    }
                    variables.extend(std::iter::repeat_n(name.clone(), degree))
                }
                if variables.is_empty() {
                    return Err(invalid());
                }
                if let Expr::Number { literal } = total
                    && literal.parse::<usize>().ok() != Some(variables.len())
                {
                    return Err(invalid());
                }
                Expr::Derivative {
                    partial: true,
                    variables,
                    arg: Some(Box::new(body.clone())),
                }
            }
            ("grad" | "divergence" | "curl" | "laplacian", [f])
                if application(f, "lambda").is_some_and(|args| args.len() > 1) =>
            {
                call(name, application(f, "lambda").unwrap().to_vec())
            }
            ("diff", [f]) => post("′", postfix_base(f.clone())),
            ("nthdiff", [Expr::Number { literal }, f]) => {
                let n = literal.parse::<usize>().map_err(|_| invalid())?;
                if !(1..=limits::DEPTH).contains(&n) {
                    return Err(Fault::limit("derivative_order"));
                }
                if let Some((v, body)) = lambda(f) {
                    Expr::Derivative {
                        partial: false,
                        variables: vec![v; n],
                        arg: Some(Box::new(body)),
                    }
                } else if n <= 4 {
                    post(["′", "″", "‴", "⁗"][n - 1], postfix_base(f.clone()))
                } else {
                    call("nthdiff", args.to_vec())
                }
            }
            ("piecewise", _) if !args.is_empty() => {
                let mut rows = vec![];
                for (i, p) in args.iter().enumerate() {
                    if let Some([body, c]) = application(p, "piece") {
                        rows.push(vec![body.clone(), c.clone()]);
                    } else if let Some([body]) = application(p, "otherwise")
                        && i + 1 == args.len()
                    {
                        rows.push(vec![body.clone(), symbol("⊤")])
                    } else {
                        return Err(invalid());
                    }
                }
                Expr::Matrix {
                    style: MatrixStyle::System,
                    rows,
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(res))
    }
}
