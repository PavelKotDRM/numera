//! Parse a closed subset of Presentation MathML as data. Each lexical element
//! produces a typed token. Its content can never become markup or a TeX command.
use super::{
    lex::{self, Token},
    *,
};
use roxmltree::{Document, Node, ParsingOptions};

pub(super) const NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

fn validate(doc: &Document<'_>) -> Res<()> {
    let root = doc.root_element();
    let namespace = root.tag_name().namespace();
    if root.tag_name().name() != "math" || namespace.is_some_and(|ns| ns != NAMESPACE) {
        return Err(Fault::unsupported(crate::tr().xml_root()));
    }
    for node in doc.descendants() {
        if node.is_pi() {
            return Err(Fault::unsupported(crate::tr().xml_pi()));
        }
        if !node.is_element() {
            continue;
        }
        if node
            .ancestors()
            .filter(Node::is_element)
            .nth(limits::XML_DEPTH)
            .is_some()
        {
            return Err(Fault::limit("xml_depth"));
        }
        let tag = node.tag_name();
        if tag.namespace() != namespace {
            return Err(Fault::unsupported(crate::tr().xml_foreign()));
        }
        let name = tag.name();
        if !matches!(
            name,
            "math"
                | "mrow"
                | "mn"
                | "mi"
                | "mo"
                | "mfrac"
                | "msup"
                | "mroot"
                | "msqrt"
                | "semantics"
                | "annotation"
        ) || (name == "math" && node != root)
        {
            return Err(Fault::unsupported(crate::tr().xml_element(short(name))));
        }
        for attr in node.attributes() {
            if attr.namespace().is_some()
                || !matches!(
                    (name, attr.name(), attr.value()),
                    ("math", "display", "block" | "inline")
                        | ("mi", "mathvariant", "normal" | "italic")
                        | ("mo", "stretchy" | "fence", "true" | "false")
                        | ("annotation", "encoding", "application/x-tex" | "text/x-tex")
                )
            {
                return Err(Fault::unsupported(
                    crate::tr().xml_attribute(short(attr.name())),
                ));
            }
        }
        if matches!(name, "mn" | "mi" | "mo" | "annotation") {
            if node.children().any(|c| c.is_element()) {
                return Err(Fault::format(crate::tr().xml_text_only()));
            }
        } else if node
            .children()
            .any(|c| c.is_text() && !c.text().unwrap_or("").trim().is_empty())
        {
            return Err(Fault::format(crate::tr().xml_token_types()));
        }
    }
    Ok(())
}

fn short(s: &str) -> String {
    s.chars().take(48).collect()
}

fn leaf(node: Node<'_, '_>) -> String {
    let raw = node
        .children()
        .filter(Node::is_text)
        .filter_map(|c| c.text())
        .collect::<String>();
    engine::normalize_input(&raw)
}

fn op(text: &str) -> Res<Token> {
    use Token::*;
    Ok(match text {
        "+" => Op("+"),
        "-" => Op("-"),
        "*" | "×" | "·" | "⋅" | "\u{2062}" => Op("*"),
        "/" | "÷" | "∕" => Op("/"),
        "^" => Op("^"),
        "=" => Op("="),
        "!=" | "≠" => Op("!="),
        "≈" => Op("≈"),
        "<" => Op("<"),
        ">" => Op(">"),
        "<=" | "≤" => Op("<="),
        ">=" | "≥" => Op(">="),
        "(" => Left,
        ")" => Right,
        ":" => Colon,
        "%" => Percent,
        _ => {
            return Err(Fault::unsupported(crate::tr().xml_operator(short(text))));
        }
    })
}

struct Reader<'a> {
    job: &'a Job,
    out: Vec<Token>,
}

impl Reader<'_> {
    fn push(&mut self, token: Token) -> Res<()> {
        if self.out.len() >= limits::TOKENS {
            return Err(Fault::limit("tokens"));
        }
        self.out.push(token);
        Ok(())
    }

    fn row(&mut self, children: &[Node<'_, '_>]) -> Res<()> {
        if children.is_empty() {
            return Err(Fault::format(crate::tr().xml_empty()));
        }
        let mut i = 0;
        while i < children.len() {
            let child = children[i];
            i += 1;
            if child.tag_name().name() == "mo" && leaf(child) == "\u{2061}" {
                let Some(&next) = children.get(i) else {
                    return Err(Fault::format(crate::tr().xml_apply_arg()));
                };
                if !matches!(self.out.last(), Some(Token::Function(_))) {
                    return Err(Fault::unsupported(crate::tr().xml_apply_name()));
                }
                if next.tag_name().name() != "mo" && !fenced(next) {
                    self.argument(next)?;
                    i += 1;
                } else if next.tag_name().name() == "mo" && leaf(next) != "(" {
                    return Err(Fault::format(crate::tr().function_arg()));
                }
                continue;
            }
            self.element(child, children.len() > 1)?;
        }
        Ok(())
    }

    fn argument(&mut self, child: Node<'_, '_>) -> Res<()> {
        self.push(Token::Brace)?;
        self.element(child, false)?;
        self.push(Token::EndBrace)
    }

    fn element(&mut self, node: Node<'_, '_>, nested: bool) -> Res<()> {
        use Token::*;
        let name = node.tag_name().name();
        let children = node.children().filter(Node::is_element).collect::<Vec<_>>();
        let pair = || match children.as_slice() {
            [a, b] => Ok((*a, *b)),
            _ => Err(Fault::format(crate::tr().xml_pair(name))),
        };
        match name {
            "math" => self.row(&children),
            "mrow" => {
                if let [only] = children.as_slice() {
                    // A transparent wrapper must pass its binding context through.
                    return self.element(*only, nested);
                }
                // A structural group inside an operation binds its contents.
                // Top-level and argument rows have already been delimited.
                let group = nested
                    && children.len() > 1
                    && !fenced(node)
                    && self.job.kind == Kind::Expression;
                if group {
                    self.push(Row)?;
                }
                self.row(&children)?;
                if group {
                    self.push(EndRow)?;
                }
                Ok(())
            }
            "mn" => {
                let text = leaf(node);
                let (sign, digits) = number::split_sign(&text);
                if !sign.is_empty() {
                    self.push(Op(sign))?;
                }
                self.push(lex::literal(self.job, digits)?)
            }
            "mi" => self.push(lex::name(self.job, &leaf(node))?),
            "mo" => self.push(op(&leaf(node))?),
            "mfrac" => {
                let (a, b) = pair()?;
                self.push(Fraction)?;
                self.argument(a)?;
                self.argument(b)
            }
            "msup" => {
                let (base, exponent) = pair()?;
                let tag = base.tag_name().name();
                if tag == "mo" {
                    return Err(Fault::format(crate::tr().xml_base()));
                }
                // A base occupies a single slot even if an exporter puts
                // signed literals or nested powers behind transparent rows.
                let wrap = self.job.kind == Kind::Expression
                    && (matches!(tag, "msup" | "mrow" | "semantics")
                        || (tag == "mn" && leaf(base).starts_with(['-', '+'])));
                if wrap {
                    self.push(Row)?;
                }
                self.element(base, false)?;
                if wrap {
                    self.push(EndRow)?;
                }
                self.push(Op("^"))?;
                self.argument(exponent)
            }
            "msqrt" => {
                self.push(SquareRoot)?;
                self.push(Brace)?;
                self.row(&children)?;
                self.push(EndBrace)
            }
            "mroot" => {
                let (radicand, degree) = pair()?;
                self.push(SquareRoot)?;
                self.push(Bracket)?;
                self.element(degree, false)?;
                self.push(EndBracket)?;
                self.argument(radicand)
            }
            "semantics" => {
                // Exporters sometimes append the original TeX. Only the visible
                // presentation child is read. Annotations are inert, never re-parsed.
                let Some((first, rest)) = children.split_first() else {
                    return Err(Fault::format(crate::tr().xml_semantics()));
                };
                if rest
                    .iter()
                    .any(|c| c.tag_name().name() != "annotation" || !c.has_attribute("encoding"))
                {
                    return Err(Fault::unsupported(crate::tr().xml_annotation()));
                }
                self.element(*first, nested)
            }
            _ => Err(Fault::unsupported(crate::tr().xml_position())),
        }
    }
}

// A pair of visible parentheses already creates an AST group. Don't group
// twice, but don't flatten a row like (a)+(b) when it is a power base.
fn fenced(node: Node<'_, '_>) -> bool {
    if node.tag_name().name() != "mrow" {
        return false;
    }
    let mut level = 0i32;
    let mut children = node.children().filter(Node::is_element).peekable();
    while let Some(c) = children.next() {
        if c.tag_name().name() == "mo" {
            match leaf(c).as_str() {
                "(" => level += 1,
                ")" => level -= 1,
                _ => {}
            }
        }
        if level < 0 || (level == 0 && children.peek().is_some()) {
            return false;
        }
    }
    level == 0 && node.children().filter(Node::is_element).count() > 1
}

pub(super) fn tokens(job: &Job, source: &str) -> Res<Vec<Token>> {
    let opts = ParsingOptions {
        allow_dtd: false,
        nodes_limit: limits::XML_NODES,
        entity_resolver: None,
    };
    let doc = Document::parse_with_options(source, opts).map_err(|error| match error {
        roxmltree::Error::NodesLimitReached => Fault::limit("xml_nodes"),
        roxmltree::Error::DtdDetected => Fault::unsupported(crate::tr().xml_dtd()),
        _ => {
            let pos = error.pos();
            Fault::format(crate::tr().xml_invalid(pos.row, pos.col))
        }
    })?;
    validate(&doc)?;
    let mut reader = Reader {
        job,
        out: Vec::new(),
    };
    reader.element(doc.root_element(), false)?;
    reader.out.push(Token::End);
    Ok(reader.out)
}
