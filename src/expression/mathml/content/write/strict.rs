//! Strict Content MathML 3. Emit the binding forms directly from the
//! expression tree, including the free arguments of calculus operators.
//! <https://www.w3.org/TR/MathML3/chapter4.html#contm.strict>
use super::*;

fn write(x: &Expr) -> String {
    render::<true>(x)
}
fn many(args: &[Expr]) -> String {
    args.iter().map(write).collect()
}
fn sym(cd: &str, name: &str) -> String {
    format!(r#"<csymbol cd="{}">{}</csymbol>"#, xml(cd), xml(name))
}
fn apply(name: &str, body: &str) -> String {
    operation::<true>(name, body)
}
pub(super) fn marked(class: &str, name: &str, args: &str) -> String {
    format!(
        r#"<apply class="numera-{class}">{}{args}</apply>"#,
        operator(name)
    )
}

pub(super) fn operator(name: &str) -> String {
    symbol_id(name).map_or_else(|| ci(name), |(cd, key)| sym(cd, key))
}

pub(super) fn symbol_id(name: &str) -> Option<(&'static str, &str)> {
    // Use the reader's dictionary for symbols with identical MathML and
    // OpenMath names. Keep aliases and alternate dictionaries import-only.
    Some(match name {
        "negate" => ("arith1", "unary_minus"),
        "rem" => ("integer1", "remainder"),
        "factorof" => ("integer1", "factorof"),
        "codomain" => ("fns1", "range"),
        "cartesianproduct" => ("set1", "cartesian_product"),
        "laplacian" => ("veccalc1", "Laplacian"),
        "cons" | "first" | "rest" | "append" | "reverse" => ("list2", name),
        "arg" => ("complex1", "argument"),
        "ident" => ("fns1", "identity"),
        "compose" => ("fns1", "left_compose"),
        "card" => ("set1", "size"),
        "integers" => ("setname1", "Z"),
        "reals" => ("setname1", "R"),
        "rationals" => ("setname1", "Q"),
        "naturalnumbers" => ("setname1", "N"),
        "complexes" => ("setname1", "C"),
        "primes" => ("setname1", "P"),
        "imaginaryi" => ("nums1", "i"),
        "exponentiale" => ("nums1", "e"),
        "notanumber" => ("nums1", "NaN"),
        "eulergamma" => ("nums1", "gamma"),
        "matrix" | "vector" | "matrixrow" => ("linalg2", name),
        "multiset" => ("multiset1", name),
        "scalarproduct" => ("linalg1", "scalarproduct"),
        "vectorproduct" => ("linalg1", "vectorproduct"),
        "outerproduct" => ("linalg1", "outerproduct"),
        "applyToList" => ("fns2", "apply_to_list"),
        "predicateOnList" => ("fns2", "predicate_on_list"),
        "partialDegrees" => ("calculus1", "partialdiffdegree"),
        "complex" => ("complex1", "complex_cartesian"),
        "polar" => ("complex1", "complex_polar"),
        "integerInterval" => ("interval1", "integer_interval"),
        "orientedInterval" => ("interval1", "oriented_interval"),
        "openInterval" => ("interval1", "interval_oo"),
        "openClosed" => ("interval1", "interval_oc"),
        "closedOpen" => ("interval1", "interval_co"),
        "map" | "suchthat" => ("set1", name),
        "listMap" => ("list1", "map"),
        "listSuchThat" => ("list1", "suchthat"),
        _ => {
            let cd = [
                "arith1",
                "integer1",
                "nums1",
                "logic1",
                "relation1",
                "transc1",
                "complex1",
                "rounding1",
                "set1",
                "calculus1",
                "fns1",
                "fns2",
                "limit1",
                "interval1",
                "veccalc1",
                "quant1",
                "s_data1",
                "minmax1",
                "list1",
                "piece1",
                "linalg1",
                "combinat1",
                "numera",
            ]
            .into_iter()
            .find(|cd| dictionary::named(cd, name) == Some(name))?;
            (cd, name)
        }
    })
}

fn bind(op: &str, vars: &str, body: &str) -> String {
    format!("<bind>{op}{vars}{body}</bind>")
}
fn lambda(var: &str, body: &str) -> String {
    bind(&operator("lambda"), &bvar(var), body)
}

fn derivative(partial: bool, vars: &[String], arg: &Expr) -> String {
    let mut params = String::new();
    let mut degrees = String::new();
    let mut free = String::new();
    let mut names = Vec::new();
    let mut indices = String::new();
    let mut interleaved = false;
    for run in vars.chunk_by(|a, b| a == b) {
        let i = if let Some(i) = names.iter().position(|v| *v == &run[0]) {
            interleaved = true;
            i + 1
        } else {
            names.push(&run[0]);
            params += &bvar(&run[0]);
            degrees += &cn(&run.len().to_string());
            free += &ci(&run[0]);
            names.len()
        };
        indices += &cn(&i.to_string()).repeat(run.len());
    }
    let f = bind(&operator("lambda"), &params, &write(arg));
    let n = cn(&vars.len().to_string());
    let differentiated = if partial && interleaved {
        apply("partialdiff", &(apply("list", &indices) + &f))
    } else if partial {
        apply("partialdiffdegree", &(apply("list", &degrees) + &n + &f))
    } else if vars.len() > 1 {
        apply("nthdiff", &(n + &f))
    } else {
        apply("diff", &f)
    };
    app(&differentiated, &free)
}

fn large(
    op: &str,
    lo: Option<&Expr>,
    hi: Option<&Expr>,
    body: Option<&Expr>,
    diffs: &[String],
) -> String {
    let special = || {
        let mut args = cs(op);
        for x in [lo, hi, body] {
            args += &apply("list", &x.map(write).unwrap_or_default());
        }
        for var in diffs {
            args += &ci(var)
        }
        extra("large", &args)
    };
    if matches!(op, "∬" | "∭")
        && diffs.len() == symbols::multiplicity(op)
        && let (Some(a), Some(b)) = (lo, body)
    {
        // Emit a product of identical intervals for shared scalar bounds.
        // Never duplicate arbitrary subexpressions recursively.
        let simple = |e: &Expr| {
            matches!(
                e,
                Expr::Number { .. } | Expr::Identifier { .. } | Expr::Symbol { .. }
            )
        };
        let domain = match hi {
            None => write(a),
            Some(upper) if simple(a) && simple(upper) => {
                let interval = apply("orientedInterval", &(write(a) + &write(upper)));
                apply("cartesianproduct", &interval.repeat(diffs.len()))
            }
            _ => return special(),
        };
        let params = diffs.iter().map(|v| bvar(v)).collect::<String>();
        return apply(
            "defint",
            &(domain + &bind(&operator("lambda"), &params, &write(b))),
        );
    }
    let name = match op {
        "∫" => "int",
        "∑" => "sum",
        "∏" => "product",
        "lim" => "limit",
        _ => return special(),
    };
    let Some(body) = body else {
        return if lo.is_none() && hi.is_none() && diffs.is_empty() {
            operator(name)
        } else {
            special()
        };
    };
    if op == "∫" {
        let [v] = diffs else { return special() };
        let domain = match (lo, hi) {
            (Some(a), Some(b)) => apply("orientedInterval", &(write(a) + &write(b))),
            (Some(d), None) => write(d),
            (None, None) => return app(&apply("int", &lambda(v, &write(body))), &ci(v)),
            _ => return special(),
        };
        return apply("defint", &(domain + &lambda(v, &write(body))));
    }
    let Some(Expr::Binary {
        op: relation,
        left,
        right,
    }) = lo
    else {
        return special();
    };
    let Expr::Identifier { name: v } = left.as_ref() else {
        return special();
    };
    let domain = match (name, relation.as_str(), hi) {
        ("limit", "→", None) => {
            let (side, point) = match right.as_ref() {
                Expr::Postfix { op, arg } if op == "⁺" => ("above", arg.as_ref()),
                Expr::Postfix { op, arg } if op == "⁻" => ("below", arg.as_ref()),
                x => ("both_sides", x),
            };
            write(point) + &operator(side)
        }
        ("sum" | "product", "=", Some(upper)) => {
            apply("integerInterval", &(write(right) + &write(upper)))
        }
        ("sum" | "product", "∈", None) => write(right),
        _ => return special(),
    };
    apply(name, &(domain + &lambda(v, &write(body))))
}

fn quantifier(op: &str, binding: &Expr, body: Option<&Expr>) -> String {
    let fallback = || {
        extra(
            "quantifier",
            &(cs(op) + &write(binding) + &body.map(write).unwrap_or_default()),
        )
    };
    let Some(body) = body else { return fallback() };
    let (key, guard) = match op {
        "∀" => ("forall", "implies"),
        "∃" => ("exists", "and"),
        _ => return fallback(),
    };
    let (var, expr) = match binding {
        Expr::Identifier { name } => (name, write(body)),
        Expr::Binary { op, left, .. }
            if op == "∈"
                && let Expr::Identifier { name } = left.as_ref() =>
        {
            (name, apply(guard, &(write(binding) + &write(body))))
        }
        _ => return fallback(),
    };
    bind(&operator(key), &bvar(var), &expr)
}

// A Strict csymbol contains an NCName and a dictionary name. Preserve
// mixed or unscoped symbols through the ordinary symbolic constructor.
fn token(s: &str) -> bool {
    s.starts_with(|c: char| c == '_' || c.is_alphabetic())
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn strict_symbol(args: &[Expr]) -> Option<String> {
    let [
        Expr::Text { text: cd },
        Expr::Text { text: name },
        rest @ ..,
    ] = args
    else {
        return None;
    };
    if !token(cd) || !token(name) {
        return None;
    }
    match rest {
        [] => Some(sym(cd, name)),
        [Expr::Text { text: url }, Expr::Text { text: base }]
            if url.is_empty() && check::dictionary_url(base) =>
        {
            Some(format!(
                r#"<csymbol cd="{}" cdbase="{}">{}</csymbol>"#,
                xml(cd),
                xml(base),
                xml(name)
            ))
        }
        _ => None,
    }
}

pub(super) fn moment(degree: Option<&Expr>, about: Option<&Expr>, samples: &[Expr]) -> String {
    // Strict moments require both parameters. Remember which were supplied
    // by the writer, including when a user explicitly entered 1 or 0.
    let mut defaults = Vec::new();
    let degree = degree.map(write).unwrap_or_else(|| {
        defaults.push(DEFAULT_DEGREE);
        cn("1")
    });
    let about = about.map(write).unwrap_or_else(|| {
        defaults.push(DEFAULT_ABOUT);
        cn("0")
    });
    let body = degree + &about + &many(samples);
    if defaults.is_empty() {
        apply("moment", &body)
    } else {
        format!(
            r#"<apply class="{}">{}{body}</apply>"#,
            defaults.join(" "),
            operator("moment")
        )
    }
}

// Content qualifiers describe a binding context. The strict syntax uses
// functions and sets instead. The single-variable rewrites below preserve
// input multiplicity for lists and leave other domains as symbolic calls.
fn qualified<'a>(name: &str, items: &'a [Expr]) -> Option<String> {
    use Expr::*;
    let (op, items) = match (name, items) {
        ("over", [Text { text }, rest @ ..])
            if matches!(text.as_str(), "max" | "min" | "plus" | "times") =>
        {
            (text.as_str(), rest)
        }
        ("setBuilder" | "listBuilder" | "sumOver" | "productOver" | "restrictedLambda", _) => {
            (name, items)
        }
        _ => return None,
    };
    let (v, rest) = items.split_first()?;
    let [Identifier { name: var }] = application(v, "bvar")? else {
        return None;
    };
    let mut domain = None;
    let mut condition = None;
    let mut low = None;
    let mut high = None;
    let mut body = None;
    for q in rest {
        if let Some([d]) = application(q, "domainofapplication") {
            domain.replace(d).is_none().then_some(())?;
        } else if let Some([a]) = application(q, "lowlimit") {
            low.replace(a).is_none().then_some(())?;
        } else if let Some([b]) = application(q, "uplimit") {
            high.replace(b).is_none().then_some(())?;
        } else if let Some([predicate]) = application(q, "condition") {
            let membership = |e: &'a Expr| -> Option<&'a Expr> {
                if let Binary { op, left, right } = e
                    && op == "∈"
                    && matches_name(left, var)
                {
                    Some(right.as_ref())
                } else {
                    None
                }
            };
            let (d, filter) = match predicate {
                Binary { op, left, right } if op == "∧" && membership(left).is_some() => {
                    (membership(left), Some(right.as_ref()))
                }
                e if membership(e).is_some() => (membership(e), None),
                e => (None, Some(e)),
            };
            if let Some(d) = d {
                domain.replace(d).is_none().then_some(())?;
            }
            if let Some(p) = filter {
                condition.replace(p).is_none().then_some(())?;
            }
        } else if matches!(q,Apply{function,..} if matches!(&**function,Identifier{name} if super::super::bind::qualifier(name)))
            || body.replace(q).is_some()
        {
            return None;
        }
    }
    let list = op == "listBuilder";
    let mut base = match (domain, low, high) {
        (Some(d), None, None) => write(d),
        (None, Some(a), Some(b)) => apply(
            if op == "restrictedLambda" {
                "interval_cc"
            } else {
                "integerInterval"
            },
            &(write(a) + &write(b)),
        ),
        _ => return None,
    };
    if let Some(predicate) = condition {
        let filter = if list { "listSuchThat" } else { "suchthat" };
        base = apply(filter, &(base + &lambda(var, &write(predicate))));
    }
    let arg = match body {
        Some(body) => write(body),
        None if matches!(op, "setBuilder" | "listBuilder") => ci(var),
        _ => return None,
    };
    let f = lambda(var, &arg);
    Some(match op {
        "restrictedLambda" => apply("restriction", &(f + &base)),
        "sumOver" | "plus" => apply("sum", &(base + &f)),
        "productOver" | "times" => apply("product", &(base + &f)),
        "min" | "max" => apply(op, &apply("map", &(f + &base))),
        _ => apply(if list { "listMap" } else { "map" }, &(f + &base)),
    })
}

fn application_xml(f: &Expr, args: &[Expr]) -> String {
    use Expr::*;
    if let Subscript { base, index } = f
        && matches_name(base, "log")
        && let [value] = args
    {
        return apply("log", &(write(index) + &write(value)));
    }
    let Identifier { name } = f else {
        return app(&write(f), &many(args));
    };
    let key = name.as_str();
    let local = || app(&ci(name), &many(args));
    if let Some(xml) = qualified(key, args) {
        return xml;
    }
    match (key, args) {
        ("float64", [n]) if scalar(n).is_some() => super::application_xml(f, args),
        ("boxed", [value]) => marked("boxed", "ident", &write(value)),
        ("identifier", [Text { text }]) if !text.trim().is_empty() => ci(text),
        ("bytes", [Text { text }]) if check::valid_bytes(text) => elem("cbytes", &xml(text)),
        ("csymbol", _) => strict_symbol(args).unwrap_or_else(local),
        ("cerror", [head, rest @ ..]) => {
            let first = write(head);
            if first.starts_with("<csymbol ") {
                elem("cerror", &(first + &many(rest)))
            } else {
                local()
            }
        }
        ("operator", [Text { text }])
            if matches!(text.as_str(), "above" | "below" | "both_sides" | "null") =>
        {
            operator(text)
        }
        ("lambda", [_, ..]) => {
            let (body, params) = args.split_last().unwrap();
            let mut vars = String::new();
            for p in params {
                let Identifier { name } = p else {
                    return local();
                };
                vars += &bvar(name);
            }
            bind(&operator("lambda"), &vars, &write(body))
        }
        ("bind", [op, rest @ ..]) if !rest.is_empty() => {
            let (body, params) = rest.split_last().unwrap();
            let mut vars = String::new();
            for p in params {
                let Some([Identifier { name }]) = application(p, "bvar") else {
                    return local();
                };
                vars += &bvar(name)
            }
            bind(&write(op), &vars, &write(body))
        }
        ("apply", [head, rest @ ..]) => app(&write(head), &many(rest)),
        ("matrixOf", _)
            if args.iter().all(|e| {
                matches!(
                    e,
                    Collection {
                        kind: CollectionKind::Vector,
                        ..
                    }
                )
            }) =>
        {
            let rows = args
                .iter()
                .map(|e| {
                    let Collection { items, .. } = e else {
                        unreachable!()
                    };
                    apply("matrixrow", &many(items))
                })
                .collect::<String>();
            apply("matrix", &rows)
        }
        ("matrixOf", _) if args.iter().all(|e| matches_name(e, "emptyRow")) => {
            apply("matrix", &many(args))
        }
        ("matrixRow", _) => apply("matrixrow", &many(args)),
        ("numericList" | "lexicographicList", _) => marked(key, "list", &many(args)),
        (
            "trunc" | "round" | "complex" | "polar" | "nthdiff" | "partialDegrees" | "cons"
            | "append" | "reverse" | "first" | "rest" | "restriction" | "applyToList"
            | "predicateOnList" | "right_compose" | "map" | "suchthat" | "listMap" | "listSuchThat"
            | "orientedInterval" | "integerInterval" | "openInterval" | "closedOpen" | "openClosed"
            | "list" | "multiset",
            _,
        ) => apply(key, &many(args)),
        ("min" | "max", [_, _, ..]) => marked("arguments", key, &apply("set", &many(args))),
        ("grad" | "curl" | "laplacian" | "divergence", [_, _, ..]) => {
            let (body, params) = args.split_last().unwrap();
            let mut vars = String::new();
            for p in params {
                let Identifier { name } = p else {
                    return local();
                };
                vars += &bvar(name)
            }
            apply(key, &bind(&operator("lambda"), &vars, &write(body)))
        }
        _ if dictionary::operator(key) && dictionary::constant(key).is_none() => {
            apply(key, &many(args))
        }
        _ => local(),
    }
}

pub(super) fn special(e: &Expr) -> Option<String> {
    use Expr::*;
    Some(match e {
        Identifier { name } => apply(
            match name.as_str() {
                "emptyList" => "list",
                "emptyMultiset" => "multiset",
                "emptyVector" => "vector",
                "emptyRow" => "matrixrow",
                "emptyMatrix" => "matrix",
                "emptyPiecewise" => "piecewise",
                _ => return None,
            },
            "",
        ),
        Apply { function, args } => application_xml(function, args),
        Derivative {
            partial,
            variables,
            arg: Some(arg),
        } => derivative(*partial, variables, arg),
        Quantifier { op, binding, body } => quantifier(op, binding, body.as_deref()),
        Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => large(
            op,
            lower.as_deref(),
            upper.as_deref(),
            body.as_deref(),
            differentials,
        ),
        Collection { kind, items } => {
            let args = many(items);
            match kind {
                CollectionKind::Set => apply("set", &args),
                CollectionKind::Vector => apply("vector", &args),
                CollectionKind::Tuple => marked("tuple", "list", &args),
                CollectionKind::Interval if items.len() == 2 => apply("interval_cc", &args),
                CollectionKind::Interval => extra("intervalList", &args),
            }
        }
        Matrix {
            style: MatrixStyle::System,
            rows,
        } if rows.iter().all(|r| r.len() == 2) => {
            let mut parts = String::new();
            for (i, row) in rows.iter().enumerate() {
                if i + 1 == rows.len() && row[1] == symbol("⊤") {
                    parts += &apply("otherwise", &write(&row[0]));
                } else {
                    parts += &apply("piece", &many(row));
                }
            }
            apply("piecewise", &parts)
        }
        Matrix { style, rows } => {
            let data = rows
                .iter()
                .map(|r| apply("matrixrow", &many(r)))
                .collect::<String>();
            if *style == MatrixStyle::Plain {
                apply("matrix", &data)
            } else {
                marked(style.name(), "matrix", &data)
            }
        }
        _ => return None,
    })
}
