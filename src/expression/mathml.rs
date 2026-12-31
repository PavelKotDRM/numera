//! Parse Presentation and Content MathML as data. Each presentation element
//! produces a typed token. Its content can never become markup or a TeX command.
use super::{
    lex::{self, Token},
    *,
};
use roxmltree::{Document, Node, ParsingOptions};
pub(super) mod content;
mod entities;
pub(super) use content::decode;
pub(crate) use entities::expand as named_references;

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
                | "mtext"
                | "mi"
                | "mo"
                | "mfrac"
                | "msup"
                | "msub"
                | "msubsup"
                | "munder"
                | "mover"
                | "munderover"
                | "mtable"
                | "mtr"
                | "mtd"
                | "mfenced"
                | "mstyle"
                | "menclose"
                | "mspace"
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
                        | (
                            "mi",
                            "mathvariant",
                            "normal" | "italic" | "double-struck" | "bold" | "bold-italic"
                        )
                        | (
                            "mo",
                            "stretchy"
                                | "fence"
                                | "largeop"
                                | "movablelimits"
                                | "separator"
                                | "accent"
                                | "symmetric",
                            "true" | "false"
                        )
                        | ("mo", "form", "prefix" | "postfix" | "infix")
                        | ("mover" | "munderover", "accent", "true" | "false")
                        | ("munder" | "munderover", "accentunder", "true" | "false")
                        | ("mstyle", "displaystyle", "true" | "false")
                        | ("menclose", "notation", "box")
                        | ("mstyle", "scriptlevel", "0" | "1" | "2")
                        | ("mfrac", "linethickness", "0" | "0px" | "0pt" | "0em")
                        | ("mtable" | "mtd", "columnalign", "left" | "right" | "center")
                        | ("mfenced", "open", "(" | "[" | "{" | "|" | "‖" | "⟨" | "")
                        | ("mfenced", "close", ")" | "]" | "}" | "|" | "‖" | "⟩" | "")
                        | ("mfenced", "separators", "," | ";" | "" | " ")
                        | (
                            "mspace",
                            "width",
                            "thinmathspace"
                                | "mediummathspace"
                                | "thickmathspace"
                                | "0.167em"
                                | "0.1667em"
                                | "0.2222em"
                                | "0.2778em"
                                | "1em"
                                | "0.5em"
                        )
                        | ("annotation", "encoding", "application/x-tex" | "text/x-tex")
                )
            {
                return Err(Fault::unsupported(
                    crate::tr().xml_attribute(short(attr.name())),
                ));
            }
        }
        if matches!(name, "mn" | "mi" | "mo" | "annotation" | "mspace" | "mtext") {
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
    engine::normalize_formula(&raw)
}

fn op(text: &str) -> Res<Token> {
    symbols::token(text).ok_or_else(|| Fault::unsupported(crate::tr().xml_operator(short(text))))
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
        use Token::*;
        if children.is_empty() {
            return Err(Fault::format(crate::tr().xml_empty()));
        }
        if let [l, f, r] = children
            && is_fence(*l, "(")
            && is_fence(*r, ")")
            && f.tag_name().name() == "mfrac"
            && f.has_attribute("linethickness")
        {
            return self.element(*f, false);
        }
        if let [l, m, rest @ ..] = children
            && m.tag_name().name() == "mtable"
            && l.tag_name().name() == "mo"
            && rest.len() <= 1
        {
            let left = leaf(*l);
            let right = rest
                .first()
                .filter(|r| r.tag_name().name() == "mo")
                .map(|r| leaf(*r))
                .unwrap_or_default();
            if let Some((_, style)) = symbols::TABLES
                .iter()
                .find(|(_, s)| s.fences() == (left.as_str(), right.as_str()) && !left.is_empty())
                && (rest.is_empty() || !right.is_empty())
            {
                return self.table(*m, *style);
            }
        }
        let mut i = 0;
        while i < children.len() {
            let child = children[i];
            i += 1;
            if child.tag_name().name() == "mo" && leaf(child) == "\u{2061}" {
                let Some(&next) = children.get(i) else {
                    return Err(Fault::format(crate::tr().xml_apply_arg()));
                };
                if !matches!(
                    self.out.last(),
                    Some(Function(_) | Id(_) | Post(_) | EndBrace)
                ) {
                    return Err(Fault::unsupported(crate::tr().xml_apply_name()));
                }
                if next.tag_name().name() != "mo"
                    && next.tag_name().name() != "mfenced"
                    && !fenced(next, false)
                {
                    if matches!(self.out.last(), Some(Function(_))) {
                        self.argument(next)?;
                    } else {
                        self.push(Left)?;
                        self.element(next, false)?;
                        self.push(Right)?;
                    }
                    i += 1;
                } else if next.tag_name().name() == "mo" && leaf(next) != "(" {
                    return Err(Fault::format(crate::tr().function_arg()));
                }
                continue;
            }
            if child.tag_name().name() == "mrow"
                && !fenced(child, false)
                && (matches!(
                    self.out.last(),
                    Some(Prefix(_) | Quant(_) | Large(_) | Colon)
                ) || (i >= 2
                    && (is_large(children[i - 2])
                        || children[i - 2].tag_name().name() == "msup"
                            && children[i - 2]
                                .children()
                                .find(Node::is_element)
                                .is_some_and(|n| leaf(n) == "∇")))
                    || self.out.ends_with(&[Prefix("∇"), Op("·")])
                    || self.out.ends_with(&[Prefix("∇"), Op("×")])
                    || self.out.ends_with(&[Quant("∃"), Post("!")]))
            {
                self.argument(child)?;
                continue;
            }
            self.element(child, children.len() > 1)?;
        }
        Ok(())
    }

    fn table(&mut self, node: Node<'_, '_>, style: MatrixStyle) -> Res<()> {
        self.push(Token::Begin(style))?;
        for (i, row) in node.children().filter(Node::is_element).enumerate() {
            if row.tag_name().name() != "mtr" {
                return Err(Fault::format(crate::tr().matrix_shape()));
            }
            if i != 0 {
                self.push(Token::Line)?;
            }
            for (j, cell) in row.children().filter(Node::is_element).enumerate() {
                if cell.tag_name().name() != "mtd" {
                    return Err(Fault::format(crate::tr().matrix_shape()));
                }
                if j != 0 {
                    self.push(Token::Align)?;
                }
                let cs = cell.children().filter(Node::is_element).collect::<Vec<_>>();
                self.row(&cs)?;
            }
        }
        self.push(Token::Finish(style))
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
            "math" | "mstyle" => self.row(&children),
            "menclose" if node.attribute("notation") == Some("box") => {
                self.push(Function("boxed".into()))?;
                self.push(Brace)?;
                self.row(&children)?;
                self.push(EndBrace)
            }
            "mspace" => Ok(()),
            "mtext" => self.push(Text(
                node.children()
                    .filter(Node::is_text)
                    .filter_map(|n| n.text())
                    .collect(),
            )),
            "mtable" => self.table(
                node,
                if node.attribute("columnalign") == Some("right") {
                    MatrixStyle::Aligned
                } else {
                    MatrixStyle::Plain
                },
            ),
            "mfenced" => {
                let l = node.attribute("open").unwrap_or("(");
                let r = node.attribute("close").unwrap_or(")");
                if let [m] = children.as_slice()
                    && m.tag_name().name() == "mtable"
                    && let Some((_, style)) =
                        symbols::TABLES.iter().find(|(_, s)| s.fences() == (l, r))
                {
                    return self.table(*m, *style);
                }
                if !l.is_empty() {
                    self.push(op(l)?)?;
                }
                let sep = node.attribute("separators").unwrap_or(",").trim();
                for (i, c) in children.into_iter().enumerate() {
                    if i != 0 && !sep.is_empty() {
                        self.push(op(sep)?)?;
                    }
                    self.element(c, false)?;
                }
                if !r.is_empty() {
                    self.push(op(r)?)?;
                }
                Ok(())
            }
            "mrow" => {
                if let [only] = children.as_slice() {
                    // A transparent wrapper must pass its binding context through.
                    return self.element(*only, nested);
                }
                // A structural group inside an operation binds its contents.
                // Top-level and argument rows have already been delimited.
                let group = nested
                    && children.len() > 1
                    && !fenced(node, true)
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
                if self.job.kind == Kind::Expression
                    && let Some(n) = digits.strip_suffix('°')
                {
                    self.push(lex::literal(self.job, n)?)?;
                    return self.push(Post("°"));
                }
                if let Some((i, c)) = digits.char_indices().next_back()
                    && vulgar_fraction(c).is_some()
                    && matches!(
                        self.job.kind,
                        Kind::Expression | Kind::Fraction | Kind::MixedFraction
                    )
                {
                    if i > 0 {
                        self.push(lex::literal(self.job, &digits[..i])?)?;
                    }
                    lex::compact(&mut self.out, c, self.job.kind)?;
                    return Ok(());
                }
                self.push(lex::literal(self.job, digits)?)
            }
            "mi" => {
                let s = leaf(node);
                if self.job.kind == Kind::Expression {
                    if node.attribute("mathvariant") == Some("double-struck") {
                        let domain = symbols::blackboard(&s)
                            .ok_or_else(|| Fault::unsupported(crate::tr().unknown_symbol()))?;
                        return self.push(Symbol(domain.into()));
                    }
                    if matches!(node.attribute("mathvariant"), Some("bold" | "bold-italic")) {
                        self.push(Prefix("vec"))?;
                        self.push(Brace)?;
                        self.push(lex::name(self.job, &s)?)?;
                        return self.push(EndBrace);
                    }
                }
                if self.job.kind == Kind::Expression
                    && let Some(t @ (Symbol(_) | Differential | Prefix(_) | Large(_))) =
                        symbols::token(&s)
                {
                    self.push(t)
                } else {
                    self.push(lex::name(self.job, &s)?)
                }
            }
            "mo" => {
                let s = leaf(node);
                if self.job.kind == Kind::Expression && matches!(s.as_str(), "∛" | "∜") {
                    lex::compact(&mut self.out, s.chars().next().unwrap(), self.job.kind)?;
                    return Ok(());
                }
                let t = match s.as_str() {
                    "d" => Id("d".into()),
                    "×" | "·" | "⋅" if self.job.kind != Kind::Expression => Op("*"),
                    "⁄" if self.job.kind != Kind::Expression => Op("/"),
                    _ => op(&s)?,
                };
                self.push(t)
            }
            "mfrac" => {
                let (a, b) = pair()?;
                self.push(if node.has_attribute("linethickness") {
                    Binomial
                } else {
                    Fraction
                })?;
                self.argument(a)?;
                self.argument(b)
            }
            "msup" | "msub" | "msubsup" | "munder" | "mover" | "munderover" => {
                let both = matches!(name, "msubsup" | "munderover");
                if children.len() != if both { 3 } else { 2 } {
                    return Err(Fault::format(crate::tr().operands()));
                }
                let base = children[0];
                if name == "mover"
                    && children[1].tag_name().name() == "mo"
                    && matches!(leaf(children[1]).as_str(), "→" | "⃗" | "⇀")
                {
                    self.push(Prefix("vec"))?;
                    return self.argument(base);
                }
                let tag = base.tag_name().name();
                if tag == "mo"
                    && !is_large(base)
                    && !matches!(leaf(base).as_str(), "∂" | "ⅆ" | "d" | "∇")
                    && !matches!(symbols::token(&leaf(base)), Some(Symbol(_)))
                {
                    return Err(Fault::format(crate::tr().xml_base()));
                }
                // A prime, degree or direction is a postfix mark. It can
                // follow an entire raised expression without a spoken group.
                let accent = if self.job.kind == Kind::Expression
                    && name == "msup"
                    && children[1].tag_name().name() == "mo"
                {
                    match leaf(children[1]).as_str() {
                        "°" | "∘" => Some("°"),
                        "+" | "⁺" => Some("⁺"),
                        "-" | "−" | "⁻" => Some("⁻"),
                        symbol => match symbols::token(symbol) {
                            Some(Post(mark @ ("′" | "″" | "‴" | "⁗"))) => Some(mark),
                            _ => None,
                        },
                    }
                } else {
                    None
                };
                // A base occupies a single slot even if an exporter puts
                // signed literals or nested powers behind transparent rows.
                let wrap = self.job.kind == Kind::Expression
                    && (matches!(tag, "mrow" | "semantics")
                        || tag == "msup" && accent.is_none()
                        || (tag == "mn" && leaf(base).starts_with(['-', '+'])));
                if wrap {
                    self.push(Row)?;
                }
                self.element(base, false)?;
                if wrap {
                    self.push(EndRow)?;
                }
                if let Some(mark) = accent {
                    return self.push(Post(mark));
                }
                if both || matches!(name, "msub" | "munder") {
                    self.push(Sub)?;
                    self.argument(children[1])?;
                }
                if both || matches!(name, "msup" | "mover") {
                    if name == "msup" && is_fence(children[1], "∘") {
                        return self.push(Post("°"));
                    }
                    self.push(Op("^"))?;
                    self.argument(*children.last().unwrap())?;
                }
                Ok(())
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

fn is_fence(n: Node<'_, '_>, symbol: &str) -> bool {
    n.tag_name().name() == "mo" && leaf(n) == symbol
}

fn is_large(n: Node<'_, '_>) -> bool {
    match n.tag_name().name() {
        "mo" | "mi" => matches!(symbols::token(&leaf(n)), Some(Token::Large(_))),
        "munder" | "mover" | "msub" | "msup" | "munderover" | "msubsup" => {
            n.children().find(Node::is_element).is_some_and(is_large)
        }
        _ => false,
    }
}

// A pair of visible parentheses already creates an AST group. Don't group
// twice, but don't flatten a row like (a)+(b) when it is a power base.
// An explicit set, vector or interval already scopes its row and must not
// consume another parser level. Only parentheses delimit a function call.
fn fenced(node: Node<'_, '_>, collections: bool) -> bool {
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
                "{" | "[" | "⟨" | "⦃" if collections => level += 1,
                "}" | "]" | "⟩" | "⦄" if collections => level -= 1,
                _ => {}
            }
        }
        if level < 0 || (level == 0 && children.peek().is_some()) {
            return false;
        }
    }
    level == 0 && node.children().filter(Node::is_element).count() > 1
}

fn document(source: &str) -> Res<Document<'_>> {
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
    Ok(doc)
}

pub(super) fn tokens(job: &Job, source: &str) -> Res<Vec<Token>> {
    let doc = document(source)?;
    let root = doc.root_element();
    validate(&doc)?;
    let mut reader = Reader {
        job,
        out: Vec::new(),
    };
    reader.element(root, false)?;
    reader.out.push(Token::End);
    Ok(reader.out)
}
