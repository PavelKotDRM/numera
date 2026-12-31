//! Content MathML 3, including the Strict vocabulary. The XML tree is
//! validated before lowering to the same Expr used by the other front ends.
//! Source semantics (CDs, types, sharing and annotations) are retained on
//! direct Content export. No URL, byte string or annotation is executed.
//! <https://www.w3.org/TR/MathML3/chapter4.html>
use super::*;
use std::collections::{BTreeMap, HashSet};

mod apply;
mod bind;
mod check;
mod dictionary;
mod numbers;
mod write;
pub(in crate::expression) use write::{as_typed, export, typed};

type Xml<'a, 'b> = Node<'a, 'b>;
// Use an ordinary styling class to retain spelling while the numeric
// token itself stays a locale-independent Content MathML real.
const DECIMAL_COMMA: &str = "numera-decimal-comma";
// A class records a choice of spelling, never an expression or a function
// name. The ordinary MathML element and its children remain authoritative.
const NAMED_CALL: &str = "numera-call";
const EXPLICIT_APPLY: &str = "numera-apply";
const OPERATOR_REF: &str = "numera-operator";
const BUILDER: &str = "numera-builder";
const DEFAULT_DEGREE: &str = "numera-default-degree";
const DEFAULT_ABOUT: &str = "numera-default-about";

fn marked(n: Xml<'_, '_>, class: &str) -> bool {
    n.attribute("class")
        .is_some_and(|s| s.split_ascii_whitespace().any(|v| v == class))
}

// Only these native operators have a named spelling as well as an
// abbreviated tree. Keep the arity check shared by the reader and writer.
fn named_call(op: &str, arity: usize) -> Option<&str> {
    match (op, arity) {
        ("selector", 2..) => Some(op),
        (
            "transpose" | "grad" | "divergence" | "curl" | "laplacian" | "determinant"
            | "factorial" | "not",
            1,
        ) => Some(op),
        ("int", 1) => Some("integralOver"),
        ("diff", 1) => Some("derivativeOf"),
        (_, 1..) if dictionary::infix(op).is_some() && dictionary::infix_arity(op, arity) => {
            Some(op)
        }
        _ => None,
    }
}

fn tag<'a, 'b>(n: Xml<'a, 'b>) -> &'b str {
    n.tag_name().name()
}
fn elements<'a, 'b>(n: Xml<'a, 'b>) -> Vec<Xml<'a, 'b>> {
    n.children().filter(Node::is_element).collect()
}
fn one<'a, 'b>(n: Xml<'a, 'b>) -> Res<Xml<'a, 'b>> {
    match elements(n).as_slice() {
        [x] => Ok(*x),
        _ => Err(invalid()),
    }
}
fn raw(n: Xml<'_, '_>) -> String {
    n.children()
        .filter(Node::is_text)
        .filter_map(|c| c.text())
        .collect()
}
fn token_text<'a, 'b>(n: Xml<'a, 'b>) -> Option<&'a str> {
    if n.is_text() {
        n.text()
    } else if n.is_element() && tag(n) == "mglyph" {
        n.attribute("alt")
    } else {
        None
    }
}
fn invalid() -> Fault {
    Fault::format(crate::tr().operands())
}

fn id(s: impl Into<String>) -> Expr {
    Expr::Identifier { name: s.into() }
}
fn num(s: impl ToString) -> Expr {
    Expr::Number {
        literal: s.to_string(),
    }
}
fn string(s: impl Into<String>) -> Expr {
    Expr::Text { text: s.into() }
}
fn symbol(s: &str) -> Expr {
    Expr::Symbol { symbol: s.into() }
}
fn group(e: Expr) -> Expr {
    Expr::Group { arg: Box::new(e) }
}
fn call(s: &str, args: Vec<Expr>) -> Expr {
    Expr::Apply {
        function: Box::new(id(s)),
        args,
    }
}
fn collection(kind: CollectionKind, items: Vec<Expr>) -> Expr {
    Expr::Collection { kind, items }
}
fn binary(op: &str, a: Expr, b: Expr) -> Expr {
    Expr::Binary {
        op: op.into(),
        left: Box::new(a),
        right: Box::new(b),
    }
}
fn unary(op: &str, a: Expr) -> Expr {
    Expr::Unary {
        op: op.into(),
        arg: Box::new(a),
    }
}
fn post(op: &str, a: Expr) -> Expr {
    Expr::Postfix {
        op: op.into(),
        arg: Box::new(a),
    }
}

fn matches_name(e: &Expr, s: &str) -> bool {
    matches!(e,Expr::Identifier{name} if name==s)
}
fn application<'a>(e: &'a Expr, s: &str) -> Option<&'a [Expr]> {
    match e {
        Expr::Apply { function, args } if matches_name(function, s) => Some(args),
        _ => None,
    }
}

struct Decoder<'j, 'a, 'b> {
    job: &'j mut Job,
    ids: BTreeMap<&'a str, Xml<'a, 'b>>,
    active: HashSet<roxmltree::NodeId>,
    count: usize,
    bytes: usize,
}

fn measure(e: &Expr, depth: usize, nodes: &mut usize) -> Res<()> {
    *nodes += 1;
    if *nodes > limits::NODES {
        return Err(Fault::limit("nodes"));
    }
    if depth > limits::DEPTH {
        return Err(Fault::limit("depth"));
    }
    let mut result = Ok(());
    e.children(|child| {
        if result.is_ok() {
            result = measure(child, depth + 1, nodes)
        }
    });
    result
}

fn semantic_node<'a, 'b>(root: Xml<'a, 'b>) -> Option<Xml<'a, 'b>> {
    let first = if tag(root) == "math" {
        root.children().find(Node::is_element)
    } else {
        Some(root)
    };
    first.filter(|n| check::is_content(*n))
}

pub(in crate::expression) fn detect(source: &str) -> bool {
    named_references(source).is_ok_and(|xml| {
        document(&xml).is_ok_and(|doc| semantic_node(doc.root_element()).is_some())
    })
}

pub(in crate::expression) fn decode(job: &mut Job, source: &str) -> Res<Option<(Expr, String)>> {
    let doc = document(source)?;
    let root = doc.root_element();
    let Some(node) = semantic_node(root) else {
        return if job.syntax == Syntax::ContentMathml {
            Err(invalid())
        } else {
            Ok(None)
        };
    };
    if node != root {
        one(root)?;
    }
    let ids = check::validate(&doc)?;
    let mut decoder = Decoder {
        job,
        ids,
        active: HashSet::new(),
        count: 0,
        bytes: 0,
    };
    let expr = decoder.read(node)?;
    measure(&expr, 1, &mut 0)?;
    decoder
        .job
        .budget
        .reserve(decoder.count * 1024 + decoder.bytes * 64)?;
    let xml = if tag(root) == "math" {
        source[root.range()].to_owned()
    } else {
        format!(
            r#"<math xmlns="{NAMESPACE}">{}</math>"#,
            &source[root.range()]
        )
    };
    Ok(Some((expr, xml)))
}

impl<'a, 'b> Decoder<'_, 'a, 'b> {
    fn read_many(&mut self, items: &[Xml<'a, 'b>]) -> Res<Vec<Expr>> {
        items.iter().map(|&x| self.read(x)).collect()
    }
    fn read(&mut self, n: Xml<'a, 'b>) -> Res<Expr> {
        self.job.budget.check()?;
        self.count += 1;
        if self.count > limits::XML_NODES as usize {
            return Err(Fault::limit("xml_nodes"));
        }
        if self.active.len() >= limits::DEPTH {
            return Err(Fault::limit("depth"));
        }
        if !self.active.insert(n.id()) {
            return Err(Fault::format(crate::tr().xml_share()));
        }
        self.bytes += n
            .children()
            .filter(Node::is_text)
            .filter_map(|c| c.text())
            .map(str::len)
            .sum::<usize>();
        if self.bytes > limits::INPUT_BYTES {
            return Err(Fault::limit("input_bytes"));
        }
        let result = self.element(n);
        self.active.remove(&n.id());
        let expr = result?;
        // Check before the parent may replicate a qualifier or shared node.
        measure(&expr, 1, &mut 0)?;
        Ok(expr)
    }
    fn presentation(&mut self, items: &[Xml<'a, 'b>]) -> Res<Expr> {
        let mut reader = Reader {
            job: self.job,
            out: vec![],
        };
        reader.row(items)?;
        reader.out.push(Token::End);
        parser::parse_tokens(self.job, reader.out)
    }
    // A Content token can mix ordinary text, glyphs and Presentation
    // children. Preserve their order. A glyph contributes its alt text only.
    fn token(&mut self, n: Xml<'a, 'b>, items: &[Xml<'a, 'b>]) -> Res<Expr> {
        if items.iter().all(|&x| tag(x) == "mglyph") {
            let text: String = n.children().filter_map(token_text).collect();
            return Ok(string(text.trim()));
        }
        if raw(n).trim().is_empty() && items.iter().all(|&x| tag(x) != "mglyph") {
            return self.presentation(items);
        }
        let mut parts = vec![];
        let mut text = String::new();
        for child in n.children() {
            if let Some(t) = token_text(child) {
                text.push_str(t);
            } else if child.is_element() {
                if !text.trim().is_empty() {
                    parts.push(string(text.trim()));
                }
                text.clear();
                parts.push(self.presentation(&[child])?);
            }
        }
        if !text.trim().is_empty() {
            parts.push(string(text.trim()));
        }
        Ok(call("identifier", parts))
    }
    fn element(&mut self, n: Xml<'a, 'b>) -> Res<Expr> {
        let items = elements(n);
        let name = tag(n);
        match name {
            "semantics" => {
                let first = check::primary(n).ok_or_else(invalid)?;
                let value = self.read(first)?;
                match n.attribute("class") {
                    Some("numera-group") => Ok(group(value)),
                    Some("numera-boxed") => Ok(call("boxed", vec![value])),
                    _ => Ok(value),
                }
            }
            "share" => {
                let key = check::reference(n)?;
                let target = *self
                    .ids
                    .get(key)
                    .ok_or_else(|| Fault::format(crate::tr().xml_share()))?;
                self.read(target)
            }
            "sep"
            | "bvar"
            | "piece"
            | "otherwise"
            | "condition"
            | "domainofapplication"
            | "degree"
            | "logbase"
            | "lowlimit"
            | "uplimit"
            | "momentabout" => Err(invalid()),
            "ci" => {
                let token = self.token(n, &items)?;
                let Expr::Text { text } = token else {
                    return Ok(token);
                };
                let s = engine::normalize_formula(&text);
                if s.is_empty() {
                    return Err(invalid());
                }
                if identifier::validate(&s).is_err() || lex::reserved(&s) {
                    if self.job.kind == Kind::Identifier && identifier::validate(&s).is_ok() {
                        return Ok(id(s));
                    }
                    return Ok(call("identifier", vec![string(s)]));
                }
                Ok(id(s))
            }
            "cn" => self.number(n),
            "cs" => Ok(string(raw(n))),
            "cbytes" => Ok(call("bytes", vec![string(check::bytes(n)?)])),
            "cerror" => Ok(call("cerror", self.read_many(&items)?)),
            "apply" | "bind" | "reln" => self.apply(n, &items),
            "fn" => self.read(one(n)?),
            "declare" => Ok(call("declare", self.read_many(&items)?)),
            "lambda" if marked(n, BUILDER) && !items.iter().any(|&v| bind::qualifier(tag(v))) => {
                Ok(call("restrictedLambda", self.read_many(&items)?))
            }
            "lambda" => self.binding("lambda", &items),
            "piecewise" => self.piecewise(&items),
            "interval" => {
                if items.len() != 2 {
                    return Err(invalid());
                }
                let args = self.read_many(&items)?;
                Ok(match n.attribute("closure").unwrap_or("closed") {
                    "closed" => collection(CollectionKind::Interval, args),
                    "open" => call("openInterval", args),
                    "open-closed" => call("openClosed", args),
                    "closed-open" => call("closedOpen", args),
                    _ => return Err(invalid()),
                })
            }
            "vector" | "list" | "set" | "matrix" | "matrixrow" => {
                if marked(n, BUILDER)
                    || items.iter().any(|&v| {
                        matches!(
                            tag(v),
                            "bvar" | "condition" | "domainofapplication" | "lowlimit" | "uplimit"
                        )
                    })
                {
                    return self.binding(name, &items);
                }
                if name == "matrix" && !items.is_empty() {
                    if items.iter().any(|&v| {
                        tag(v) != "matrixrow"
                            || elements(v).iter().any(|&c| bind::qualifier(tag(c)))
                    }) {
                        return Ok(call("matrixOf", self.read_many(&items)?));
                    }
                    let mut rows = vec![];
                    for &row in &items {
                        let cells = elements(row);
                        if rows
                            .first()
                            .is_some_and(|r: &Vec<_>| r.len() != cells.len())
                        {
                            return Err(Fault::format(crate::tr().matrix_shape()));
                        }
                        rows.push(self.read_many(&cells)?);
                    }
                    if rows[0].is_empty() {
                        return Ok(call("matrixOf", vec![id("emptyRow"); rows.len()]));
                    }
                    let style = n
                        .attribute("class")
                        .and_then(|s| s.strip_prefix("numera-"))
                        .and_then(MatrixStyle::from_name)
                        .unwrap_or(MatrixStyle::Plain);
                    return Ok(Expr::Matrix { style, rows });
                }
                let args = self.read_many(&items)?;
                Ok(match name {
                    "set" if args.is_empty() && n.attribute("type") == Some("multiset") => {
                        id("emptyMultiset")
                    }
                    "set" if n.attribute("type") == Some("multiset") => call("multiset", args),
                    "set" => collection(CollectionKind::Set, args),
                    "vector" if !args.is_empty() => collection(CollectionKind::Vector, args),
                    "list" if args.len() >= 2 && n.attribute("class") == Some("numera-tuple") => {
                        collection(CollectionKind::Tuple, args)
                    }
                    "list" if args.is_empty() => id("emptyList"),
                    "list" if n.attribute("order") == Some("numeric") => call("numericList", args),
                    "list" if n.attribute("order") == Some("lexicographic") => {
                        call("lexicographicList", args)
                    }
                    "list" => call("list", args),
                    "matrixrow" if args.is_empty() => id("emptyRow"),
                    "matrixrow" => call("matrixRow", args),
                    "vector" => id("emptyVector"),
                    _ => id("emptyMatrix"),
                })
            }
            "csymbol" if dictionary::resolve(n).is_none() => {
                let mut args = vec![string(n.attribute("cd").unwrap_or_default())];
                args.push(self.token(n, &items)?);
                if let Some(url) = n.attribute("definitionURL") {
                    args.push(string(url))
                }
                if let Some(base) = n.ancestors().find_map(|v| v.attribute("cdbase")) {
                    if args.len() == 2 {
                        args.push(string(""))
                    }
                    args.push(string(base))
                }
                Ok(call("csymbol", args))
            }
            _ => {
                let op = dictionary::resolve(n).ok_or_else(invalid)?;
                if marked(n, OPERATOR_REF) && dictionary::operator(op) {
                    return Ok(call("operator", vec![string(op)]));
                }
                if let Some(s) = dictionary::constant(op) {
                    return Ok(match s {
                        "π" | "e" | "eulergamma" | "NaN" => id(s),
                        _ => symbol(s),
                    });
                }
                if let Some(s) = dictionary::infix(op) {
                    return Ok(symbol(s));
                }
                if lex::function(op) {
                    return Ok(symbol(op));
                }
                Ok(match op {
                    "root" => symbol("√"),
                    "factorial" => symbol("!"),
                    "not" => symbol("¬"),
                    "int" => large("∫"),
                    "sum" => large("∑"),
                    "product" => large("∏"),
                    "limit" => large("lim"),
                    "nil" => id("emptyList"),
                    "grad" => symbol("∇"),
                    "divergence" => symbol("∇·"),
                    "curl" => symbol("∇×"),
                    "laplacian" => symbol("∇²"),
                    "forall" => symbol("∀"),
                    "exists" => symbol("∃"),
                    _ => call("operator", vec![string(op)]),
                })
            }
        }
    }

    fn piecewise(&mut self, items: &[Xml<'a, 'b>]) -> Res<Expr> {
        let mut rows = vec![];
        let mut otherwise = None;
        for &piece in items {
            let pair = elements(piece);
            match (tag(piece), pair.as_slice()) {
                ("piece", [a, b]) => rows.push(vec![self.read(*a)?, self.read(*b)?]),
                ("otherwise", [a]) if otherwise.is_none() => otherwise = Some(self.read(*a)?),
                _ => return Err(invalid()),
            }
        }
        if let Some(e) = otherwise {
            rows.push(vec![e, symbol("⊤")])
        }
        if rows.is_empty() {
            return Ok(id("emptyPiecewise"));
        }
        Ok(Expr::Matrix {
            style: MatrixStyle::System,
            rows,
        })
    }
}
fn large(op: &str) -> Expr {
    Expr::Large {
        op: op.into(),
        lower: None,
        upper: None,
        body: None,
        differentials: vec![],
    }
}
