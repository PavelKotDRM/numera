//! Structural validation and inert local reference resolution.
use super::*;

pub(super) fn primary<'a, 'b>(n: Xml<'a, 'b>) -> Option<Xml<'a, 'b>> {
    let mut children = n.children().filter(Node::is_element);
    let first = children.next()?;
    if dictionary::known(tag(first)) {
        return Some(first);
    }
    children
        .filter(|x| {
            tag(*x) == "annotation-xml"
                && matches!(
                    x.attribute("encoding"),
                    Some(
                        "MathML-Content"
                            | "application/mathml-content+xml"
                            | "application/mathml+xml"
                            | "Content MathML"
                    )
                )
        })
        .filter_map(|v| one(v).ok())
        .filter_map(|v| {
            if tag(v) == "math" {
                one(v).ok()
            } else {
                Some(v)
            }
        })
        .find(|v| dictionary::known(tag(*v)))
}
pub(super) fn is_content(n: Xml<'_, '_>) -> bool {
    if tag(n) == "semantics" {
        primary(n).is_some()
    } else {
        dictionary::known(tag(n))
    }
}
pub(super) fn bytes(n: Xml<'_, '_>) -> Res<String> {
    let s = raw(n).split_ascii_whitespace().collect::<String>();
    if !valid_bytes(&s) {
        return Err(invalid());
    }
    Ok(s)
}
pub(super) fn valid_bytes(s: &str) -> bool {
    let body = s.trim_end_matches('=');
    // XML Schema base64Binary requires unused bits in the last sextet to be zero.
    let tail = match s.len() - body.len() {
        0 => true,
        1 => body.ends_with(|c| "AEIMQUYcgkosw048".contains(c)),
        2 => body.ends_with(['A', 'Q', 'g', 'w']),
        _ => false,
    };
    s.len().is_multiple_of(4)
        && tail
        && body
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/'))
}
pub(super) fn reference<'a, 'b>(n: Xml<'a, 'b>) -> Res<&'a str> {
    let mut references = [
        n.attribute("src"),
        n.attribute("href"),
        n.attribute(("http://www.w3.org/1999/xlink", "href")),
    ]
    .into_iter()
    .flatten();
    references
        .next()
        .filter(|_| references.next().is_none())
        .and_then(|s| s.strip_prefix('#'))
        .filter(|s| !s.is_empty() && !s.contains('#'))
        .ok_or_else(|| Fault::unsupported(crate::tr().xml_share()))
}
fn presentation(name: &str) -> bool {
    matches!(
        name,
        "mi" | "mo"
            | "mn"
            | "mtext"
            | "ms"
            | "mrow"
            | "mstyle"
            | "mspace"
            | "mfrac"
            | "mroot"
            | "msqrt"
            | "msub"
            | "msup"
            | "msubsup"
            | "mover"
            | "munder"
            | "munderover"
            | "mtable"
            | "mtr"
            | "mtd"
            | "mfenced"
            | "mmultiscripts"
            | "mprescripts"
            | "none"
            | "menclose"
            | "mphantom"
            | "mpadded"
            | "mglyph"
            | "merror"
            | "malignmark"
            | "mlabeledtr"
            | "maligngroup"
    )
}
fn allowed_child(n: Xml<'_, '_>) -> bool {
    let Some(parent) = n.parent_element() else {
        return true;
    };
    let (a, b) = (tag(parent), tag(n));
    if matches!(b, "annotation" | "annotation-xml") {
        return a == "semantics";
    }
    if presentation(b) {
        return presentation(a)
            || matches!(a, "ci" | "csymbol" | "cn" | "semantics" | "annotation-xml");
    }
    match b {
        "math" => a == "annotation-xml",
        "sep" => a == "cn",
        "bvar" | "domainofapplication" | "lowlimit" | "uplimit" | "condition" => matches!(
            a,
            "apply"
                | "bind"
                | "lambda"
                | "set"
                | "list"
                | "vector"
                | "matrix"
                | "matrixrow"
                | "reln"
        ),
        "degree" => matches!(a, "apply" | "bind" | "bvar"),
        "momentabout" | "logbase" => matches!(a, "apply" | "bind"),
        "piece" | "otherwise" => a == "piecewise",
        _ => dictionary::known(b),
    }
}
/// These fields are inert identifiers. Keep relative references when the tree
/// is serialized via another notation, using the same rules in both directions.
pub(super) fn dictionary_url(value: &str) -> bool {
    !value.chars().any(char::is_control)
        && value
            .split_once(':')
            .is_none_or(|(scheme, _)| matches!(scheme, "http" | "https" | "urn" | "omdoc"))
}
fn check_attr(n: Xml<'_, '_>) -> Res<()> {
    let name = tag(n);
    for a in n.attributes() {
        let key = a.name();
        let value = a.value();
        let allowed = match a.namespace() {
            Some("http://www.w3.org/XML/1998/namespace") => matches!(key, "id" | "lang" | "space"),
            Some("http://www.w3.org/1999/xlink") => name == "share" && key == "href",
            Some(_) => false,
            None => {
                matches!(
                    key,
                    "id" | "class"
                        | "xref"
                        | "cdbase"
                        | "definitionURL"
                        | "encoding"
                        | "mathcolor"
                        | "mathbackground"
                        | "dir"
                        | "intent"
                        | "arg"
                ) || matches!(
                    (name, key),
                    (
                        "math",
                        "display"
                            | "overflow"
                            | "alttext"
                            | "displayStyle"
                            | "displaystyle"
                            | "altimg-width"
                            | "altimg-height"
                            | "altimg-valign"
                    ) | ("cn", "type" | "base")
                        | ("csymbol", "type" | "cd")
                        | ("ci" | "tendsto" | "set", "type")
                        | ("interval", "closure")
                        | ("list", "order")
                        | ("share", "src" | "href")
                        | ("declare", "type" | "scope" | "nargs" | "occurrence")
                        | ("annotation" | "annotation-xml", "name" | "cd")
                        | ("mglyph", "alt" | "height" | "width" | "valign")
                        | ("menclose", "notation")
                ) || name == "mglyph" && key == "src" && value.starts_with('#')
                    || presentation(name)
                        && matches!(
                            key,
                            "mathvariant"
                                | "mathsize"
                                | "accent"
                                | "accentunder"
                                | "stretchy"
                                | "separator"
                                | "fence"
                                | "scriptlevel"
                                | "movablelimits"
                                | "largeop"
                                | "symmetric"
                                | "open"
                                | "close"
                                | "separators"
                                | "columnalign"
                                | "linethickness"
                                | "form"
                                | "width"
                                | "displaystyle"
                        )
                    || key.starts_with("data-")
            }
        };
        if !allowed || matches!(key, "definitionURL" | "cdbase") && !dictionary_url(value) {
            return Err(Fault::unsupported(crate::tr().xml_attribute(short(key))));
        }
    }
    if name == "mglyph" && n.attribute("alt").is_none_or(|t| t.trim().is_empty())
        || n.attribute("order")
            .is_some_and(|v| !matches!(v, "numeric" | "lexicographic"))
        || name == "tendsto"
            && n.attribute("type").is_some_and(|v| {
                !matches!(
                    v,
                    "above" | "below" | "two-sided" | "both-sides" | "both_sides"
                )
            })
        || n.attribute("nargs")
            .is_some_and(|x| x.parse::<usize>().is_err())
    {
        return Err(invalid());
    }
    Ok(())
}

/// Check the entire document, even annotations not selected for display.
/// A shared subtree need only be visited once. Avoid recursive descent
/// through long chains of otherwise shallow sibling references.
fn validate_sharing<'a, 'b>(root: Xml<'a, 'b>, ids: &BTreeMap<&'a str, Xml<'a, 'b>>) -> Res<()> {
    let mut active = HashSet::new();
    let mut complete = HashSet::new();
    let mut stack = vec![(root, false)];
    while let Some((n, leaving)) = stack.pop() {
        if leaving {
            active.remove(&n.id());
            complete.insert(n.id());
            continue;
        }
        if complete.contains(&n.id()) {
            continue;
        }
        if !active.insert(n.id()) {
            return Err(Fault::format(crate::tr().xml_share()));
        }
        stack.push((n, true));
        if tag(n) == "share" {
            let target = *ids
                .get(reference(n)?)
                .ok_or_else(|| Fault::format(crate::tr().xml_share()))?;
            if !is_content(target) {
                return Err(Fault::format(crate::tr().xml_share()));
            }
            stack.push((target, false));
        } else {
            stack.extend(
                n.children()
                    .filter(Node::is_element)
                    .map(|child| (child, false)),
            );
        }
    }
    Ok(())
}

pub(super) fn validate<'a, 'b>(doc: &'a Document<'b>) -> Res<BTreeMap<&'a str, Xml<'a, 'b>>> {
    let root = doc.root_element();
    let ns = root.tag_name().namespace();
    if ns.is_some_and(|s| s != NAMESPACE) {
        return Err(Fault::unsupported(crate::tr().xml_root()));
    }
    let mut ids = BTreeMap::new();
    let mut shared = false;
    for n in doc.descendants() {
        if n.is_pi() {
            return Err(Fault::unsupported(crate::tr().xml_pi()));
        }
        if !n.is_element() {
            continue;
        }
        if n.ancestors()
            .filter(Node::is_element)
            .nth(limits::XML_DEPTH)
            .is_some()
        {
            return Err(Fault::limit("xml_depth"));
        }
        if n.tag_name().namespace() != ns {
            return Err(Fault::unsupported(crate::tr().xml_foreign()));
        }
        let name = tag(n);
        if !allowed_child(n) {
            return Err(Fault::unsupported(crate::tr().xml_element(short(name))));
        }
        check_attr(n)?;
        if let Some(key) = n
            .attribute("id")
            .or_else(|| n.attribute(("http://www.w3.org/XML/1998/namespace", "id")))
            && (key.is_empty() || key.contains(char::is_whitespace) || ids.insert(key, n).is_some())
        {
            return Err(Fault::format(crate::tr().xml_share()));
        }
        let items = elements(n);
        if !matches!(
            name,
            "cn" | "ci"
                | "csymbol"
                | "cs"
                | "cbytes"
                | "annotation"
                | "mn"
                | "mi"
                | "mo"
                | "ms"
                | "mtext"
        ) && !raw(n).trim().is_empty()
        {
            return Err(invalid());
        }
        match name {
            "semantics" => {
                let Some((first, rest)) = items.split_first() else {
                    return Err(invalid());
                };
                if matches!(tag(*first), "annotation" | "annotation-xml")
                    || !rest
                        .iter()
                        .all(|x| matches!(tag(*x), "annotation" | "annotation-xml"))
                {
                    return Err(invalid());
                }
            }
            "annotation-xml" => {
                if items.is_empty() {
                    return Err(invalid());
                }
            }
            "share" if items.is_empty() => shared = true,
            "bvar" => {
                if items
                    .iter()
                    .filter(|x| matches!(tag(**x), "ci" | "semantics"))
                    .count()
                    != 1
                    || items.iter().filter(|x| tag(**x) == "degree").count() > 1
                    || items
                        .iter()
                        .any(|x| !matches!(tag(*x), "degree" | "ci" | "semantics"))
                {
                    return Err(invalid());
                }
            }
            "degree"
            | "logbase"
            | "momentabout"
            | "uplimit"
            | "lowlimit"
            | "condition"
            | "domainofapplication"
            | "otherwise"
            | "fn"
                if items.len() == 1 => {}
            "piece" | "interval" if items.len() == 2 => {}
            "declare" | "apply" | "reln" if !items.is_empty() => {}
            "bind" | "lambda" if !items.is_empty() => {}
            "cerror" if items.first().is_some_and(|x| tag(*x) == "csymbol") => {}
            "ci" | "csymbol"
                if items.is_empty()
                    && raw(n).trim().is_empty()
                    && (name == "ci" || n.attribute("definitionURL").is_none_or(str::is_empty)) =>
            {
                return Err(invalid());
            }
            "cn" | "ci" | "csymbol"
                if items
                    .iter()
                    .all(|x| presentation(tag(*x)) || tag(*x) == "sep") => {}
            "mglyph" if !items.is_empty() => return Err(invalid()),
            "cs" | "cbytes" | "annotation" | "sep" if items.is_empty() => {}
            "math" | "set" | "list" | "matrix" | "matrixrow" | "piecewise" | "vector" => {}
            _ if presentation(name) => {}
            _ if items.is_empty() && dictionary::operator(name) => {}
            _ => return Err(invalid()),
        }
    }
    if shared {
        validate_sharing(root, &ids)?;
    }
    Ok(ids)
}
