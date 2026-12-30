//! Bound variables, domains, qualifiers and function bodies.
use super::*;

pub(super) fn qualifier(s: &str) -> bool {
    matches!(
        s,
        "bvar"
            | "degree"
            | "condition"
            | "domainofapplication"
            | "lowlimit"
            | "uplimit"
            | "logbase"
            | "momentabout"
    )
}
fn qualifier_of<'a>(e: &'a Expr, s: &str) -> Option<&'a Expr> {
    match application(e, s)? {
        [a] => Some(a),
        _ => None,
    }
}

fn order(e: &Expr) -> Res<Option<usize>> {
    if let Expr::Number { literal } = e {
        let d = literal.parse::<usize>().map_err(|_| invalid())?;
        if d == 0 || d > limits::DEPTH {
            return Err(Fault::limit("derivative_order"));
        }
        Ok(Some(d))
    } else if matches!(e,Expr::Unary{op,..} if op=="-") {
        Err(invalid())
    } else {
        Ok(None)
    }
}
impl<'a, 'b> Decoder<'_, 'a, 'b> {
    pub(super) fn qualified(&mut self, items: &[Xml<'a, 'b>]) -> Res<Vec<Expr>> {
        let mut out = vec![];
        let mut phase = 0;
        for &q in items {
            let tag_name = tag(q);
            if tag_name == "bvar" {
                if phase != 0 {
                    return Err(invalid());
                }
                let parts = elements(q);
                let name = parts
                    .iter()
                    .find(|x| tag(**x) != "degree")
                    .ok_or_else(invalid)?;
                let var = self.read(*name)?;
                let mut args = vec![var];
                if let Some(degree) = parts.iter().find(|x| tag(**x) == "degree") {
                    args.push(self.read(one(*degree)?)?);
                }
                out.push(call("bvar", args))
            } else if qualifier(tag_name) {
                if phase == 2 {
                    return Err(invalid());
                }
                phase = 1;
                out.push(call(tag_name, vec![self.read(one(q)?)?]))
            } else {
                phase = 2;
                out.push(self.read(q)?)
            }
        }
        Ok(out)
    }
    pub(super) fn binding(&mut self, name: &str, items: &[Xml<'a, 'b>]) -> Res<Expr> {
        let mut args = self.qualified(items)?;
        let mut vars = vec![];
        let mut lower = None;
        let mut upper = None;
        let mut domain = None;
        let mut condition = None;
        let mut degree = None;
        let mut extended = false;
        let mut pos = 0;
        for (i, e) in args.iter().enumerate() {
            let qname = tag(items[i]);
            if qname == "bvar" {
                let v = application(e, "bvar").ok_or_else(invalid)?;
                let Some(Expr::Identifier { name: s }) = v.first() else {
                    extended = true;
                    continue;
                };
                let d = if let Some(value) = v.get(1) {
                    if !matches!(name, "diff" | "partialdiff") {
                        extended = true
                    }
                    match order(value)? {
                        Some(k) => k,
                        None => {
                            extended = true;
                            1
                        }
                    }
                } else {
                    1
                };
                if vars.len() + d > limits::DEPTH {
                    return Err(Fault::limit("derivative_order"));
                }
                vars.extend(std::iter::repeat_n(s.clone(), d));
            } else if qualifier(qname) {
                let value = qualifier_of(e, qname).ok_or_else(invalid)?.clone();
                let slot = match qname {
                    "lowlimit" => &mut lower,
                    "uplimit" => &mut upper,
                    "domainofapplication" => &mut domain,
                    "condition" => &mut condition,
                    "degree" => &mut degree,
                    _ => {
                        extended = true;
                        continue;
                    }
                };
                if slot.replace(value).is_some() {
                    extended = true
                }
            } else if qname == "interval"
                && matches!(
                    name,
                    "int" | "sum" | "product" | "lambda" | "limit" | "forall" | "exists"
                )
                && i + 1 < args.len()
            {
                if domain.replace(e.clone()).is_some() {
                    extended = true
                }
            } else {
                break;
            }
            pos = i + 1;
        }
        let custom = match name {
            "set" => "setBuilder",
            "list" => "listBuilder",
            "vector" => "vectorBuilder",
            "matrix" => "matrixBuilder",
            "matrixrow" => "rowBuilder",
            "lambda" => "restrictedLambda",
            "int" => "integralOver",
            "sum" => "sumOver",
            "product" => "productOver",
            "diff" => "derivativeOf",
            "partialdiff" => "partialOf",
            "limit" => "limitOf",
            "forall" => "forallOver",
            "exists" => "existsOver",
            x => x,
        };
        if matches!(name, "set" | "list" | "vector" | "matrix" | "matrixrow") {
            if args.is_empty() {
                return Err(invalid());
            }
            return Ok(call(custom, args));
        }
        if extended || args.len() != pos + 1 {
            if args.is_empty() || pos >= args.len() {
                return Err(invalid());
            }
            return Ok(call(custom, args));
        }
        let mut body = args.pop().ok_or_else(invalid)?;
        let has_domain =
            domain.is_some() || condition.is_some() || lower.is_some() || upper.is_some();
        let fallback = |body: Expr| {
            args.push(body);
            Ok(call(custom, args))
        };
        if name == "lambda" {
            if has_domain || degree.is_some() {
                return fallback(body);
            }
            let mut list = vars.into_iter().map(id).collect::<Vec<_>>();
            list.push(body);
            return Ok(call("lambda", list));
        }
        if matches!(name, "grad" | "curl" | "divergence" | "laplacian") {
            if vars.is_empty() || has_domain || degree.is_some() {
                return fallback(body);
            }
            let mut args = vars.into_iter().map(id).collect::<Vec<_>>();
            args.push(body);
            return Ok(call(name, args));
        }
        if matches!(name, "diff" | "partialdiff") {
            if has_domain {
                return fallback(body);
            }
            if vars.is_empty() {
                if name == "diff"
                    && degree.is_none()
                    && matches!(body, Expr::Identifier { .. } | Expr::Symbol { .. })
                {
                    return Ok(post("′", body));
                }
                return fallback(body);
            }
            if name == "diff" && vars.iter().any(|s| s != &vars[0]) {
                return Err(invalid());
            }
            if let Some(k) = degree {
                let Some(d) = order(&k)? else {
                    return fallback(body);
                };
                if vars.len() == 1 {
                    vars.resize(d, vars[0].clone())
                } else if vars.len() != d {
                    return Err(invalid());
                }
            }
            return Ok(Expr::Derivative {
                partial: name == "partialdiff",
                variables: vars,
                arg: Some(Box::new(body)),
            });
        }
        if degree.is_some() {
            return fallback(body);
        }
        if matches!(name, "forall" | "exists") {
            if vars.is_empty() || lower.is_some() || upper.is_some() {
                return fallback(body);
            }
            // Strict quantifiers express a restricted domain by a guard.
            if vars.len() == 1
                && domain.is_none()
                && condition.is_none()
                && let Expr::Binary { op, left, right } = &body
                && op == if name == "forall" { "⇒" } else { "∧" }
                && let Expr::Binary {
                    op,
                    left: var,
                    right: set,
                } = left.as_ref()
                && op == "∈"
                && matches_name(var, &vars[0])
            {
                domain = Some((**set).clone());
                body = (**right).clone();
            }
            if domain.is_none()
                && let Some(Expr::Binary { op, left, right }) = &condition
                && op == "∈"
                && vars.len() == 1
                && matches_name(left, &vars[0])
            {
                domain = Some((**right).clone());
                condition = None;
            }
            if let Some(c) = condition {
                body = apply::assoc(if name == "forall" { "⇒" } else { "∧" }, c, body)
            }
            for v in vars.into_iter().rev() {
                let binding = if let Some(d) = domain.clone() {
                    binary("∈", id(v), d)
                } else {
                    id(v)
                };
                body = Expr::Quantifier {
                    op: if name == "forall" { "∀" } else { "∃" }.into(),
                    binding: Box::new(binding),
                    body: Some(Box::new(body)),
                };
            }
            return Ok(body);
        }
        if vars.is_empty() {
            if let Some(parts) = application(&body, "lambda")
                && parts.len() >= 2
            {
                for part in &parts[..parts.len() - 1] {
                    let Expr::Identifier { name } = part else {
                        return fallback(body);
                    };
                    vars.push(name.clone());
                }
                body = parts.last().unwrap().clone();
            } else if name == "int" && !has_domain {
                return Ok(Expr::Large {
                    op: "∫".into(),
                    lower: None,
                    upper: None,
                    body: Some(Box::new(body)),
                    differentials: vec![],
                });
            } else {
                return fallback(body);
            }
        }
        if condition.is_some() && domain.is_some()
            || (condition.is_some() || domain.is_some()) && (lower.is_some() || upper.is_some())
        {
            return fallback(body);
        }
        if let Some(Expr::Collection {
            kind: CollectionKind::Interval,
            items,
        }) = &domain
            && items.len() == 2
        {
            lower = Some(items[0].clone());
            upper = Some(items[1].clone());
            domain = None;
        }
        let op = match (name, vars.len()) {
            ("int", 1) => "∫",
            ("int", 2) => "∬",
            ("int", 3) => "∭",
            ("contourIntegral", _) => "∮",
            ("surfaceIntegral", _) => "∯",
            ("volumeIntegral", _) => "∰",
            ("sum", 1) => "∑",
            ("product", 1) => "∏",
            ("limit", 1) => "lim",
            ("union", 1) => "⋃",
            ("intersect", 1) => "⋂",
            _ => return fallback(body),
        };
        let integral = symbols::integral(op);
        if let Some(c) = condition {
            if matches!(name, "sum" | "product")
                && !matches!(&c,Expr::Binary{op,..} if matches!(op.as_str(),"="|"∈"))
            {
                return fallback(body);
            }
            lower = Some(c);
        } else if let Some(d) = domain {
            lower = Some(if integral {
                d
            } else {
                binary("∈", id(&vars[0]), d)
            });
        } else {
            if name == "limit" && (lower.is_none() || upper.is_some())
                || name != "limit" && lower.is_some() != upper.is_some()
            {
                return Err(invalid());
            }
            if !integral {
                lower = Some(if let Some(bound) = lower {
                    binary(if op == "lim" { "→" } else { "=" }, id(&vars[0]), bound)
                } else {
                    id(&vars[0])
                })
            }
        }
        Ok(Expr::Large {
            op: op.into(),
            lower: lower.map(Box::new),
            upper: upper.map(Box::new),
            body: Some(Box::new(body)),
            differentials: if integral { vars } else { vec![] },
        })
    }
}
