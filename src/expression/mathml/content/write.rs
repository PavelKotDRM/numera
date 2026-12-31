//! Semantic export. Only names from closed tables become XML elements.
//! Vendor extensions use ordinary csymbol applications with validated data.
use super::*;
use literal::xml;

mod strict;

fn document(body: &str) -> String {
    format!(r#"<math xmlns="{NAMESPACE}">{body}</math>"#)
}
fn elem(tag: &str, body: &str) -> String {
    format!("<{tag}>{body}</{tag}>")
}
fn cn(s: &str) -> String {
    if s.contains(',') {
        return format!(
            r#"<cn type="real" class="{DECIMAL_COMMA}">{}</cn>"#,
            xml(&s.replace(',', "."))
        );
    }
    let kind = if s.contains('.') { "real" } else { "integer" };
    format!(r#"<cn type="{kind}">{}</cn>"#, xml(s))
}
fn ci(s: &str) -> String {
    elem("ci", &xml(s))
}
fn cs(s: &str) -> String {
    elem("cs", &xml(s))
}
fn cd(name: &str) -> String {
    format!(r#"<csymbol cd="numera">{name}</csymbol>"#)
}
fn app(op: &str, body: &str) -> String {
    format!("<apply>{op}{body}</apply>")
}
fn operator<const STRICT: bool>(name: &str) -> String {
    if STRICT {
        strict::operator(name)
    } else {
        format!("<{name}/>")
    }
}
fn operation<const STRICT: bool>(name: &str, body: &str) -> String {
    app(&operator::<STRICT>(name), body)
}
fn apply(name: &str, body: &str) -> String {
    operation::<false>(name, body)
}
fn extra(name: &str, body: &str) -> String {
    app(&cd(name), body)
}
fn many(items: &[Expr]) -> String {
    items.iter().map(write).collect()
}
fn bvar(s: &str) -> String {
    elem("bvar", &ci(s))
}
pub(in crate::expression) fn export(e: &Expr, strict: bool) -> String {
    document(&if strict { render::<true>(e) } else { write(e) })
}

fn constant(s: &str) -> Option<&'static str> {
    dictionary::NAMES
        .split_ascii_whitespace()
        .find(|k| dictionary::constant(k) == Some(s))
}
fn write(e: &Expr) -> String {
    render::<false>(e)
}

fn is_qualifier(e: &Expr) -> bool {
    matches!(e, Expr::Apply { function, .. }
        if matches!(&**function, Expr::Identifier { name } if bind::qualifier(name)))
}

// Keep native Content operators for other readers. The class distinguishes
// an explicit function from e.g. a subscript exported with the same selector.
fn named_application<const STRICT: bool>(name: &str, args: &[Expr]) -> Option<String> {
    let many = |items: &[Expr]| items.iter().map(render::<STRICT>).collect::<String>();
    let local = || app(&ci(name), &many(args));
    if name == "moment" {
        let mut samples = args;
        let mut parameter = |key| {
            let (q, tail) = samples.split_first()?;
            let [value] = application(q, key)? else {
                return None;
            };
            samples = tail;
            Some(value)
        };
        let degree = parameter("degree");
        let about = parameter("momentabout");
        if samples.is_empty() || samples.iter().any(is_qualifier) {
            return Some(local());
        }
        return STRICT.then(|| strict::moment(degree, about, samples));
    }
    if name != "apply" && args.iter().any(is_qualifier) {
        // A qualifier in a local call is data. The separate binder and
        // builder forms below own the actual XML qualifier positions.
        return dictionary::operator(name).then(local);
    }
    if dictionary::fixed_arity(name).is_some_and(|n| n != args.len())
        || (dictionary::infix(name).is_some() && !dictionary::infix_arity(name, args.len()))
        || (name == "selector" && args.len() < 2)
        || (name == "image" && args.len() > 2)
    {
        return Some(local());
    }
    let op = match (name, args) {
        // Qualified binders, integrals and derivatives have their own AST
        // forms. An ordinary call with the same name is a local function.
        ("int" | "diff" | "partialdiff" | "limit" | "sum" | "product" | "forall" | "exists", _) => {
            return Some(local());
        }
        ("grad" | "curl" | "laplacian" | "divergence", [params @ .., _])
            if params.iter().any(|e| !matches!(e, Expr::Identifier { .. })) =>
        {
            return Some(local());
        }
        ("operator", [Expr::Text { text }]) if dictionary::operator(text) => {
            if !STRICT {
                return Some(format!(r#"<{text} class="{OPERATOR_REF}"/>"#));
            }
            if let Some((cd, key)) = strict::symbol_id(text)
                && dictionary::named(cd, key) == Some(text.as_str())
            {
                return Some(format!(
                    r#"<csymbol cd="{cd}" class="{OPERATOR_REF}">{}</csymbol>"#,
                    xml(key)
                ));
            }
            return Some(app(&ci(name), &cs(text)));
        }
        ("apply", [head, tail @ ..]) => {
            let op = match head {
                Expr::Identifier { name } => ci(name),
                _ => render::<STRICT>(head),
            };
            return Some(format!(
                r#"<apply class="{EXPLICIT_APPLY}">{op}{}</apply>"#,
                many(tail)
            ));
        }
        ("integralOver", _) if !STRICT => "int",
        ("derivativeOf", _) if !STRICT => "diff",
        _ => name,
    };
    if named_call(op, args.len()) == Some(name) {
        return Some(format!(
            r#"<apply class="{NAMED_CALL}">{}{}</apply>"#,
            operator::<STRICT>(op),
            many(args)
        ));
    }
    None
}

fn render<const STRICT: bool>(e: &Expr) -> String {
    use Expr::*;
    let write = render::<STRICT>;
    let many = |items: &[Expr]| items.iter().map(write).collect::<String>();
    let apply = operation::<STRICT>;
    let op_xml = operator::<STRICT>;
    if let Apply { function, args } = e
        && let Identifier { name } = function.as_ref()
        && let Some(xml) = named_application::<STRICT>(name, args)
    {
        return xml;
    }
    if STRICT && let Some(s) = strict::special(e) {
        return s;
    }
    match e {
        Number { literal } => cn(literal),
        Text { text } => cs(text),
        Identifier { name } => {
            if let Some(tag) = constant(name) {
                op_xml(tag)
            } else {
                match name.as_str() {
                    "emptyList" => "<list/>".into(),
                    "emptyRow" => "<matrixrow/>".into(),
                    "emptyMultiset" => r#"<set type="multiset"/>"#.into(),
                    "emptyMatrix" => "<matrix/>".into(),
                    "emptyVector" => "<vector/>".into(),
                    "emptyPiecewise" => "<piecewise/>".into(),
                    _ => ci(name),
                }
            }
        }
        Symbol { symbol: s } => {
            if let Some(tag) = constant(s) {
                op_xml(tag)
            } else if lex::function(s) && dictionary::operator(s) {
                op_xml(s)
            } else if let Some((key, _)) = dictionary::INFIX.iter().find(|p| p.1 == s) {
                op_xml(key)
            } else if let Some(key) = match s.as_str() {
                "√" => Some("root"),
                "!" => Some("factorial"),
                "¬" => Some("not"),
                "∇" => Some("grad"),
                "∇·" => Some("divergence"),
                "∇×" => Some("curl"),
                "∇²" => Some("laplacian"),
                "∀" => Some("forall"),
                "∃" => Some("exists"),
                _ => None,
            } {
                op_xml(key)
            } else {
                extra("symbol", &cs(s))
            }
        }
        // The W3C XSD does not accept a nested semantics in an apply.
        // Identity is value-preserving even if another tool ignores class.
        Group { arg } => strict::marked("group", "ident", &write(arg)),
        Unary { op, arg } => {
            let value = write(arg);
            match op.as_str() {
                "-" => apply(if STRICT { "negate" } else { "minus" }, &value),
                "+" => extra("positive", &value),
                "¬" => apply("not", &value),
                "vec" => extra("vec", &value),
                "∇" => apply("grad", &value),
                "∇·" => apply("divergence", &value),
                "∇×" => apply("curl", &value),
                "∇²" => apply("laplacian", &value),
                _ => extra("unary", &(cs(op) + &value)),
            }
        }
        Binary { op, left, right } => {
            if op == "^" && matches_name(right, "T") {
                return apply("transpose", &write(left));
            }
            let both = write(left) + &write(right);
            if op == "/" {
                format!(
                    r#"<apply class="numera-inline">{}{both}</apply>"#,
                    op_xml("divide")
                )
            } else if let Some((key, _)) = dictionary::INFIX.iter().find(|p| p.1 == op) {
                apply(key, &both)
            } else {
                extra("binary", &(cs(op) + &both))
            }
        }
        Fraction {
            numerator,
            denominator,
        } => apply("divide", &(write(numerator) + &write(denominator))),
        Root { degree, radicand } => {
            if STRICT {
                let arg = write(radicand);
                return match degree {
                    Some(d) => apply("root", &(arg + &write(d))),
                    None => strict::marked("sqrt", "root", &(arg + &cn("2"))),
                };
            }
            let d = degree
                .as_ref()
                .map(|d| elem("degree", &write(d)))
                .unwrap_or_default();
            apply("root", &(d + &write(radicand)))
        }
        Call { name, arg } => match name.as_str() {
            "log" if STRICT => strict::marked("decimal-log", "log", &(cn("10") + &write(arg))),
            "tr" => extra("trace", &write(arg)),
            "norm" => extra("norm", &write(arg)),
            "det" => apply("determinant", &write(arg)),
            s if dictionary::operator(s) => apply(s, &write(arg)),
            _ => app(&ci(name), &write(arg)),
        },
        Subscript { base, index } => {
            let ix = if let Collection {
                kind: CollectionKind::Tuple,
                items,
            } = &**index
            {
                many(items)
            } else {
                write(index)
            };
            if STRICT {
                let name = if matches!(
                    **index,
                    Collection {
                        kind: CollectionKind::Tuple,
                        ..
                    }
                ) {
                    "matrix_selector"
                } else {
                    "vector_selector"
                };
                apply(name, &(ix + &write(base)))
            } else {
                apply("selector", &(write(base) + &ix))
            }
        }
        Postfix { op, arg } => match op.as_str() {
            "!" => apply("factorial", &write(arg)),
            "!!" => extra("doubleFactorial", &write(arg)),
            "′" if matches!(arg.as_ref(), Identifier { .. } | Symbol { .. }) => {
                apply("diff", &write(arg))
            }
            "″" | "‴" | "⁗" => app(
                r#"<csymbol cd="calculus1">nthdiff</csymbol>"#,
                &(cn(match op.as_str() {
                    "″" => "2",
                    "‴" => "3",
                    _ => "4",
                }) + &write(arg)),
            ),
            _ => extra("postfix", &(cs(op) + &write(arg))),
        },
        Apply { function, args } => application_xml(function, args),
        Binomial { n, k } => app(
            r#"<csymbol cd="combinat1">binomial</csymbol>"#,
            &(write(n) + &write(k)),
        ),
        Derivative {
            partial,
            variables,
            arg,
        } => {
            let key = if *partial { "partialdiff" } else { "diff" };
            let mut s = String::new();
            for run in variables.chunk_by(|a, b| a == b) {
                let mut v = ci(&run[0]);
                if run.len() > 1 {
                    v += &elem("degree", &cn(&run.len().to_string()))
                }
                s += &elem("bvar", &v);
            }
            if let Some(b) = arg {
                apply(key, &(s + &write(b)))
            } else {
                extra(
                    "derivative",
                    &(cs(key) + &variables.iter().map(|v| ci(v)).collect::<String>()),
                )
            }
        }
        Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => large_xml(
            op,
            lower.as_deref(),
            upper.as_deref(),
            body.as_deref(),
            differentials,
        ),
        Quantifier { op, binding, body } => {
            let (variable, domain) = if let Binary { op, left, right } = &**binding
                && op == "∈"
            {
                (&**left, Some(&**right))
            } else {
                (&**binding, None)
            };
            if let (Identifier { name }, Some(body)) = (variable, body)
                && matches!(op.as_str(), "∀" | "∃")
            {
                let mut xml = bvar(name);
                if let Some(d) = domain {
                    xml += &elem("domainofapplication", &write(d))
                }
                apply(
                    if op == "∀" { "forall" } else { "exists" },
                    &(xml + &write(body)),
                )
            } else {
                extra(
                    "quantifier",
                    &(cs(op) + &write(binding) + &body.as_deref().map(write).unwrap_or_default()),
                )
            }
        }
        Collection { kind, items } => {
            let data = many(items);
            match kind {
                CollectionKind::Set => elem("set", &data),
                CollectionKind::Tuple => format!(r#"<list class="numera-tuple">{data}</list>"#),
                CollectionKind::Interval if items.len() == 2 => elem("interval", &data),
                CollectionKind::Interval => extra("intervalList", &data),
                CollectionKind::Vector => elem("vector", &data),
            }
        }
        Matrix { style, rows } => {
            if *style == MatrixStyle::System && rows.iter().all(|r| r.len() == 2) {
                let parts = rows
                    .iter()
                    .enumerate()
                    .map(|(i, row)| {
                        if i + 1 == rows.len() && row[1] == symbol("⊤") {
                            elem("otherwise", &write(&row[0]))
                        } else {
                            elem("piece", &many(row))
                        }
                    })
                    .collect::<String>();
                return elem("piecewise", &parts);
            }
            let data = rows
                .iter()
                .map(|r| elem("matrixrow", &many(r)))
                .collect::<String>();
            if *style == MatrixStyle::Plain {
                elem("matrix", &data)
            } else {
                format!(r#"<matrix class="numera-{}">{data}</matrix>"#, style.name())
            }
        }
    }
}

fn large_xml(
    op: &str,
    lower: Option<&Expr>,
    upper: Option<&Expr>,
    body: Option<&Expr>,
    diffs: &[String],
) -> String {
    let kind = match op {
        "∫" | "∬" | "∭" => "int",
        "∮" => "contourIntegral",
        "∯" => "surfaceIntegral",
        "∰" => "volumeIntegral",
        "∑" => "sum",
        "∏" => "product",
        "lim" => "limit",
        "⋂" => "intersect",
        "⋃" => "union",
        _ => "",
    };
    let integral = symbols::integral(op);
    let ext = || {
        let mut data = cs(op);
        for x in [lower, upper, body] {
            data += &if let Some(e) = x {
                elem("list", &write(e))
            } else {
                "<list/>".to_string()
            }
        }
        for d in diffs {
            data += &ci(d)
        }
        extra("large", &data)
    };
    let Some(value) = body else {
        if lower.is_none()
            && upper.is_none()
            && diffs.is_empty()
            && matches!(op, "∫" | "∑" | "∏" | "lim")
        {
            return format!("<{kind}/>");
        }
        return ext();
    };
    let mut args = String::new();
    if integral {
        if diffs.is_empty() || kind == "int" && diffs.len() != symbols::multiplicity(op) {
            return ext();
        }
        for v in diffs {
            args += &bvar(v)
        }
        match (lower, upper) {
            (Some(a), Some(b)) => {
                args += &(elem("lowlimit", &write(a)) + &elem("uplimit", &write(b)))
            }
            (Some(a), None) => args += &elem("domainofapplication", &write(a)),
            (None, None) => {}
            _ => return ext(),
        }
    } else {
        let Some(Expr::Binary {
            op: relation,
            left,
            right,
        }) = lower
        else {
            return ext();
        };
        let Expr::Identifier { name } = left.as_ref() else {
            return ext();
        };
        args += &bvar(name);
        match (relation.as_str(), upper) {
            ("=", Some(b)) => {
                args += &(elem("lowlimit", &write(right)) + &elem("uplimit", &write(b)))
            }
            ("∈", None) => args += &elem("domainofapplication", &write(right)),
            ("→", None) if op == "lim" => {
                if let Expr::Postfix { op: dir, arg } = right.as_ref()
                    && matches!(dir.as_str(), "⁺" | "⁻")
                {
                    let side = if dir == "⁺" { "above" } else { "below" };
                    args += &elem(
                        "condition",
                        &app(
                            &format!(r#"<tendsto type="{side}"/>"#),
                            &(ci(name) + &write(arg)),
                        ),
                    )
                } else {
                    args += &elem("lowlimit", &write(right))
                }
            }
            _ => return ext(),
        }
    }
    args += &write(value);
    if dictionary::operator(kind) {
        apply(kind, &args)
    } else {
        extra(kind, &args)
    }
}

fn qualifier(q: &Expr) -> String {
    if let Expr::Apply { function, args } = q
        && let Expr::Identifier { name } = function.as_ref()
        && bind::qualifier(name)
    {
        if let ("bvar", [v, d]) = (name.as_str(), args.as_slice()) {
            return elem("bvar", &(write(v) + &elem("degree", &write(d))));
        }
        return elem(name, &many(args));
    }
    write(q)
}
fn token_part(e: &Expr) -> String {
    match e {
        Expr::Text { text } => xml(text),
        _ => notation::presentation_child(e),
    }
}
fn application_xml(f: &Expr, args: &[Expr]) -> String {
    use Expr::*;
    if let Subscript { base, index } = f
        && matches_name(base, "log")
        && let [value] = args
    {
        return apply("log", &(elem("logbase", &write(index)) + &write(value)));
    }
    if let Identifier { name } = f {
        let key = name.as_str();
        match (key, args) {
            ("float64", [n]) if scalar(n).is_some() => {
                return format!(r#"<cn type="double">{}</cn>"#, xml(&scalar(n).unwrap()));
            }
            ("complex" | "polar", [a, b]) if scalar(a).is_some() && scalar(b).is_some() => {
                let ty = if key == "complex" {
                    "complex-cartesian"
                } else {
                    "complex-polar"
                };
                return format!(
                    r#"<cn type="{ty}">{}<sep/>{}</cn>"#,
                    xml(&scalar(a).unwrap()),
                    xml(&scalar(b).unwrap())
                );
            }
            ("openInterval" | "openClosed" | "closedOpen", [_, _]) => {
                let closure = match key {
                    "openInterval" => "open",
                    "openClosed" => "open-closed",
                    _ => "closed-open",
                };
                return format!(r#"<interval closure="{closure}">{}</interval>"#, many(args));
            }
            ("integerInterval", [_, _]) => {
                return app(
                    r#"<csymbol cd="interval1">integer_interval</csymbol>"#,
                    &many(args),
                );
            }
            ("orientedInterval", [_, _]) => {
                return app(
                    r#"<csymbol cd="interval1">oriented_interval</csymbol>"#,
                    &many(args),
                );
            }
            ("partialDegrees", [_, _, _]) => {
                return app(
                    r#"<csymbol cd="calculus1">partialdiffdegree</csymbol>"#,
                    &many(args),
                );
            }
            ("applyToList" | "predicateOnList", [_, _]) => {
                let label = if key == "applyToList" {
                    "apply_to_list"
                } else {
                    "predicate_on_list"
                };
                return app(
                    &format!(r#"<csymbol cd="fns2">{label}</csymbol>"#),
                    &many(args),
                );
            }
            (
                "map" | "suchthat" | "listMap" | "listSuchThat" | "cons" | "first" | "rest"
                | "append" | "reverse",
                _,
            ) => {
                return app(&strict::operator(key), &many(args));
            }
            ("restriction", [_, _]) => {
                return app(r#"<csymbol cd="fns1">restriction</csymbol>"#, &many(args));
            }
            ("right_compose", _) => {
                return app(r#"<csymbol cd="fns2">right_compose</csymbol>"#, &many(args));
            }
            ("nthdiff", [_, _]) => {
                return app(r#"<csymbol cd="calculus1">nthdiff</csymbol>"#, &many(args));
            }
            ("trunc" | "round", [_]) => {
                return app(
                    &format!(r#"<csymbol cd="rounding1">{key}</csymbol>"#),
                    &many(args),
                );
            }
            ("identifier", [Text { text }]) => return ci(text),
            // A mixed <ci> token contains actual text. With only presentation
            // children the reader would interpret identifier(x,y) as x*y.
            ("identifier", [_, _, ..])
                if args
                    .iter()
                    .any(|e| matches!(e, Text { text } if !text.trim().is_empty())) =>
            {
                return elem("ci", &args.iter().map(token_part).collect::<String>());
            }
            ("boxed", [value]) => return strict::marked("boxed", "ident", &write(value)),
            ("bytes", [Text { text }]) => return elem("cbytes", &xml(text)),
            ("typedNumber", [Text { text: kind }, Number { literal: base }, parts @ ..])
                if !parts.is_empty()
                    && parts.iter().all(|e| matches!(e, Text { .. }))
                    && base.parse::<u32>().is_ok_and(|v| (2..=36).contains(&v)) =>
            {
                let body = parts
                    .iter()
                    .filter_map(|p| {
                        if let Text { text } = p {
                            Some(xml(text))
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("<sep/>");
                return format!(r#"<cn type="{}" base="{base}">{body}</cn>"#, xml(kind));
            }
            ("constant", [Text { text }]) => {
                return format!(r#"<cn type="constant">{}</cn>"#, xml(text));
            }
            ("csymbol", [Text { text: cd }, label, rest @ ..]) if rest.len() <= 2 => {
                let mut attr = if cd.is_empty() {
                    String::new()
                } else {
                    format!(r#" cd="{}""#, xml(cd))
                };
                for (&k, v) in ["definitionURL", "cdbase"].iter().zip(rest) {
                    if let Text { text } = v
                        && check::dictionary_url(text)
                        && (!text.is_empty() || rest.len() == 1)
                    {
                        attr += &format!(r#" {k}="{}""#, xml(text))
                    }
                }
                let name = if let Some(parts) = application(label, "identifier") {
                    parts.iter().map(token_part).collect::<String>()
                } else {
                    token_part(label)
                };
                return format!("<csymbol{attr}>{name}</csymbol>");
            }
            ("cerror", [head, rest @ ..]) => {
                let first = write(head);
                let is_symbol = first.starts_with("<csymbol");
                let body = first + &many(rest);
                return if is_symbol {
                    elem("cerror", &body)
                } else {
                    app(&ci(key), &body)
                };
            }
            ("apply" | "bind" | "declare" | "list" | "lambda", [_, ..]) => {
                if key == "lambda"
                    && let Some((body, params)) = args.split_last()
                    && params.iter().all(|v| matches!(v, Identifier { .. }))
                {
                    let vars = params
                        .iter()
                        .map(|p| elem("bvar", &write(p)))
                        .collect::<String>();
                    return elem("lambda", &(vars + &write(body)));
                }
                if key != "lambda" {
                    return elem(key, &args.iter().map(qualifier).collect::<String>());
                }
            }
            ("numericList" | "lexicographicList", _) => {
                let order = if key == "numericList" {
                    "numeric"
                } else {
                    "lexicographic"
                };
                return format!(r#"<list order="{order}">{}</list>"#, many(args));
            }
            ("multiset", _) => return format!(r#"<set type="multiset">{}</set>"#, many(args)),
            ("matrixOf", _) => return elem("matrix", &many(args)),
            (
                "setBuilder" | "listBuilder" | "matrixBuilder" | "rowBuilder" | "vectorBuilder"
                | "restrictedLambda" | "matrixRow",
                _,
            ) => {
                let tag = match key {
                    "restrictedLambda" => "lambda",
                    "matrixRow" | "rowBuilder" => "matrixrow",
                    other => other.strip_suffix("Builder").unwrap(),
                };
                let body = args.iter().map(qualifier).collect::<String>();
                return if key == "matrixRow" {
                    elem(tag, &body)
                } else {
                    format!(r#"<{tag} class="{BUILDER}">{body}</{tag}>"#)
                };
            }
            ("over", [Text { text }, rest @ ..]) if dictionary::operator(text) => {
                return apply(text, &rest.iter().map(qualifier).collect::<String>());
            }
            (
                "partialOf" | "derivativeOf" | "sumOver" | "productOver" | "integralOver"
                | "limitOf" | "forallOver" | "existsOver",
                _,
            ) => {
                let op = match key {
                    "partialOf" => "partialdiff",
                    "derivativeOf" => "diff",
                    "integralOver" => "int",
                    "limitOf" => "limit",
                    other => other.strip_suffix("Over").unwrap(),
                };
                return apply(op, &args.iter().map(qualifier).collect::<String>());
            }
            ("grad" | "curl" | "laplacian" | "divergence", items) if items.len() > 1 => {
                let (body, vars) = items.split_last().unwrap();
                return apply(
                    key,
                    &(vars
                        .iter()
                        .map(|v| elem("bvar", &write(v)))
                        .collect::<String>()
                        + &write(body)),
                );
            }
            ("complex" | "polar", [_, _]) => {
                let op = if key == "complex" {
                    "complex_cartesian"
                } else {
                    "complex_polar"
                };
                return app(
                    &format!(r#"<csymbol cd="complex1">{op}</csymbol>"#),
                    &many(args),
                );
            }
            ("ident", [_]) => return apply(key, &many(args)),
            _ if dictionary::operator(key) && dictionary::constant(key).is_none() => {
                return apply(key, &args.iter().map(qualifier).collect::<String>());
            }
            _ => return app(&ci(name), &many(args)),
        }
    }
    app(&write(f), &many(args))
}

// The XML is untrusted even when the CD name is Numera. Validate dependent
// slots before passing operators to formatters that emit their spelling.
pub(super) fn extension(name: &str, args: Vec<Expr>) -> Res<Expr> {
    use Expr::*;
    match (name, args.as_slice()) {
        ("intervalList", items) if !items.is_empty() => {
            Ok(collection(CollectionKind::Interval, args))
        }
        ("percent", [a]) => Ok(call("percent", vec![a.clone()])),
        ("ratio", [a, b]) => Ok(call("ratio", vec![a.clone(), b.clone()])),
        ("symbol", [Text { text: s }])
            if matches!(
                symbols::token(s),
                Some(
                    Token::Op(_)
                        | Token::Post(_)
                        | Token::Prefix(_)
                        | Token::Differential
                        | Token::Symbol(_)
                        | Token::Quant(_)
                )
            ) || matches!(
                s.as_str(),
                "∃!" | "∇²" | "∇·" | "∇×" | "∛" | "∜" | "ⅆ" | "ⅈ" | "!!"
            ) || lex::function(s) =>
        {
            Ok(symbol(s))
        }
        ("binary", [Text { text: s }, a, b])
            if matches!(symbols::token(s), Some(Token::Op(_))) || s == "⊥" =>
        {
            Ok(apply::assoc(s, a.clone(), b.clone()))
        }
        ("unary", [Text { text: s }, a]) if matches!(s.as_str(), "∂" | "±" | "∓") => {
            Ok(unary(s, a.clone()))
        }
        ("postfix", [Text { text: s }, a])
            if matches!(symbols::token(s), Some(Token::Post(_)))
                || matches!(s.as_str(), "⁺" | "⁻") =>
        {
            Ok(post(s, a.clone()))
        }
        ("quantifier", [Text { text: s }, a, body @ ..])
            if matches!(s.as_str(), "∀" | "∃" | "∄" | "∃!") && body.len() <= 1 =>
        {
            Ok(Quantifier {
                op: s.clone(),
                binding: Box::new(a.clone()),
                body: body.first().cloned().map(Box::new),
            })
        }
        ("large", [Text { text: s }, lo, hi, arg, rest @ ..])
            if matches!(symbols::token(s), Some(Token::Large(_))) =>
        {
            let value = |e: &Expr| {
                if matches_name(e, "emptyList") {
                    Ok(None)
                } else if let Some([item]) = application(e, "list") {
                    Ok(Some(Box::new(item.clone())))
                } else {
                    Err(invalid())
                }
            };
            Ok(Large {
                op: s.clone(),
                lower: value(lo)?,
                upper: value(hi)?,
                body: value(arg)?,
                differentials: names(rest)?,
            })
        }
        ("derivative", [Text { text: s }, rest @ ..])
            if matches!(s.as_str(), "diff" | "partialdiff") && !rest.is_empty() =>
        {
            Ok(Derivative {
                partial: s == "partialdiff",
                variables: names(rest)?,
                arg: None,
            })
        }
        _ => Err(invalid()),
    }
}
fn names(items: &[Expr]) -> Res<Vec<String>> {
    if items.len() > limits::DEPTH {
        return Err(invalid());
    }
    items
        .iter()
        .map(|e| {
            if let Expr::Identifier { name } = e {
                Ok(name.clone())
            } else {
                Err(invalid())
            }
        })
        .collect()
}

pub(in crate::expression) fn typed(kind: Kind, value: &str, strict: bool) -> Res<String> {
    let apply = if strict {
        operation::<true> as fn(&str, &str) -> String
    } else {
        operation::<false>
    };
    use Kind::*;
    let (sign, body) = number::split_sign(value);
    let signed = |s: String| match sign {
        "-" => apply(if strict { "negate" } else { "minus" }, &s),
        "+" => extra("positive", &s),
        _ => s,
    };
    let data = match kind {
        Integer | Decimal => cn(value),
        Identifier => ci(value),
        Fraction | MixedFraction => {
            let (whole, frac) = body
                .split_once(' ')
                .map_or((None, body), |(w, f)| (Some(w), f));
            let (n, d) = frac.split_once('/').ok_or_else(invalid)?;
            let part = apply("divide", &(cn(n) + &cn(d)));
            signed(if let Some(w) = whole {
                apply("plus", &(cn(w) + &part))
            } else {
                part
            })
        }
        Percent => extra("percent", &cn(value.strip_suffix('%').ok_or_else(invalid)?)),
        Ratio => {
            let (a, b) = value.split_once(':').ok_or_else(invalid)?;
            extra("ratio", &(cn(a) + &cn(b)))
        }
        Power | Scientific => {
            let (base, exp) = value.split_once(['^', 'e']).ok_or_else(invalid)?;
            let p = apply("power", &(cn("10") + &cn(exp)));
            if kind == Power {
                p
            } else {
                apply("times", &(cn(base) + &p))
            }
        }
        _ => return Err(invalid()),
    };
    Ok(document(&data))
}

fn scalar(e: &Expr) -> Option<String> {
    match e {
        Expr::Number { literal } => Some(literal.clone()),
        Expr::Unary { op, arg }
            if matches!(op.as_str(), "+" | "-") && matches!(**arg, Expr::Number { .. }) =>
        {
            Some(op.clone() + &scalar(arg)?)
        }
        _ => None,
    }
}
fn frac(e: &Expr) -> Option<String> {
    match e {
        Expr::Fraction {
            numerator,
            denominator,
        } => Some(format!("{}/{}", scalar(numerator)?, scalar(denominator)?)),
        Expr::Binary { op, left, right } if op == "/" => {
            Some(format!("{}/{}", scalar(left)?, scalar(right)?))
        }
        _ => None,
    }
}
fn power(e: &Expr) -> Option<String> {
    if let Expr::Binary { op, left, right } = e
        && op == "^"
        && scalar(left)? == "10"
    {
        Some(format!("10^{}", scalar(right)?))
    } else {
        None
    }
}
pub(in crate::expression) fn as_typed(kind: Kind, e: &Expr) -> Option<String> {
    if let Expr::Unary { op, arg } = e
        && matches!(op.as_str(), "+" | "-")
        && matches!(kind, Kind::Fraction | Kind::MixedFraction)
    {
        return Some(op.clone() + &as_typed(kind, arg)?);
    }
    match (kind, e) {
        (Kind::Integer | Kind::Decimal, _) => scalar(e),
        (Kind::Identifier, Expr::Identifier { name }) => Some(name.clone()),
        (Kind::Fraction, _) => frac(e),
        (Kind::MixedFraction, Expr::Binary { op, left, right }) if op == "+" => {
            Some(format!("{} {}", scalar(left)?, frac(right)?))
        }
        (Kind::Ratio, _) => {
            let [a, b] = application(e, "ratio")? else {
                return None;
            };
            Some(format!("{}:{}", scalar(a)?, scalar(b)?))
        }
        (Kind::Percent, _) => {
            let [a] = application(e, "percent")? else {
                return None;
            };
            Some(format!("{}%", scalar(a)?))
        }
        (Kind::Power, _) => power(e),
        (Kind::Scientific, Expr::Binary { op, left, right }) if op == "*" => {
            Some(format!("{}*{}", scalar(left)?, power(right)?))
        }
        _ => None,
    }
}
