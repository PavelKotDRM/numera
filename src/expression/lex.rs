use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Token {
    Text(String),
    Number(String),
    Id(String),
    Function(String),
    Op(&'static str),
    Symbol(String),
    Sub,
    Post(&'static str),
    Prefix(&'static str),
    Quant(&'static str),
    Large(&'static str),
    Differential,
    Differentiate(bool, Vec<String>),
    Binomial,
    SetOpen,
    SetClose,
    Angle,
    EndAngle,
    Bar,
    Norm,
    Fence(&'static str),
    EndFence(&'static str),
    Begin(MatrixStyle),
    BeginText(MatrixStyle),
    Finish(MatrixStyle),
    Align,
    Line,
    Semi,
    Left,
    Right,
    SizedLeft,
    SizedRight,
    Brace,
    EndBrace,
    Row,
    EndRow,
    MathOrd,
    Bracket,
    EndBracket,
    Comma,
    Percent,
    Colon,
    Fraction,
    SquareRoot,
    Root,
    End,
}

fn next_char(text: &str) -> Option<char> {
    text.chars().next()
}

fn command(job: &Job, word: &str, tail: &mut &str) -> Res<Token> {
    use Token::*;
    Ok(match word {
        "frac" | "dfrac" | "tfrac" => Fraction,
        "sqrt" => SquareRoot,
        "mathord" if job.kind == Kind::Expression => {
            if let Some(after) = tail.trim_start().strip_prefix("{!!}") {
                *tail = after;
                Post("!!")
            } else {
                MathOrd
            }
        }
        "boxed" | "fbox" if job.kind == Kind::Expression => named_operator("boxed", tail),
        "text" if job.kind == Kind::Expression => Text(super::literal::from_tex(tail)?),
        "times" | "cdot" if job.kind != Kind::Expression => Op("*"),
        "binom" | "dbinom" | "tbinom" => Binomial,
        "vec" | "overrightarrow" | "mathbf" | "boldsymbol" => Prefix("vec"),
        "mathbb" => {
            let body = letter_or_group(tail)?;
            Symbol(
                symbols::blackboard(body)
                    .ok_or_else(|| Fault::unsupported(crate::tr().unknown_symbol()))?
                    .into(),
            )
        }
        "begin" | "end" => {
            let name = braced(tail)?;
            let style = match name {
                "array" => {
                    if word == "begin" {
                        let columns = braced(tail)?;
                        if columns.is_empty()
                            || !columns.chars().all(|c| matches!(c, 'l' | 'c' | 'r' | '|'))
                        {
                            return Err(Fault::format(crate::tr().operands()));
                        }
                    }
                    MatrixStyle::Plain
                }
                "gathered" | "split" => MatrixStyle::Aligned,
                _ => MatrixStyle::from_name(name)
                    .ok_or_else(|| Fault::unsupported(crate::tr().unknown_latex_command(name)))?,
            };
            if word == "begin" {
                Begin(style)
            } else {
                Finish(style)
            }
        }
        "div" => Op("/"),
        "le" | "leq" => Op("<="),
        "ge" | "geq" => Op(">="),
        "ne" | "neq" => Op("!="),
        "approx" => Op("≈"),
        w if function(w) => Function(word.into()),
        "operatorname" | "mathrm" | "mathit" | "mathsf" | "mathcal" | "mathtt" | "mathfrak"
        | "mathscr" | "textrm" | "mbox" => {
            // A math alphabet can wrap the whole indexed expression. Let
            // the parser handle the group, including nested braces. An
            // escaped underscore still belongs to the identifier.
            if job.kind == Kind::Expression
                && !matches!(word, "operatorname" | "textrm" | "mbox")
                && let Some(group) = tail.trim_start().strip_prefix('{')
                && let Some((body, _)) = group.split_once('}')
                && body.contains('_')
                && !body.contains(r"\_")
            {
                return Ok(MathOrd);
            }
            let body = if word == "operatorname" {
                if let Some(after) = tail.strip_prefix('*') {
                    *tail = after
                }
                braced(tail)?
            } else {
                letter_or_group(tail)?
            };
            if job.kind == Kind::Expression && word == "mathrm" && body == "i" {
                return Ok(Symbol("ⅈ".into()));
            }
            if word == "operatorname" {
                let label = operator_label(body);
                let body = label.as_str();
                if body == "lim" {
                    return Ok(Large("lim"));
                }
                if !function(body) {
                    identifier::validate(body)?;
                    if macros::blocked(&format!("\\{body}")) || reserved(body) {
                        return Err(Fault::unsupported(crate::tr().unknown_latex_function()));
                    }
                    return Ok(named_operator(body, tail));
                }
                Function(body.into())
            } else {
                // Font commands have no semantic effect. In particular,
                // function names must survive a round trip through <mi>.
                name(job, &body.replace(r"\_", "_"))?
            }
        }
        "Re" => named_operator("real", tail),
        "Im" => named_operator("imaginary", tail),
        "overline" | "bar" => named_operator("conjugate", tail),
        w if content_function(w) => named_operator(w, tail),
        "left" | "right" => {
            let c = if word == "left" { '(' } else { ')' };
            *tail = tail.trim_start();
            if !tail.starts_with(c) {
                for (raw, token) in [
                    (r"\{", SetOpen),
                    (r"\}", SetClose),
                    ("[", Bracket),
                    ("]", EndBracket),
                    (r"\langle", Angle),
                    (r"\rangle", EndAngle),
                    (r"\lceil", Fence("ceiling")),
                    (r"\rceil", EndFence("ceiling")),
                    (r"\lfloor", Fence("floor")),
                    (r"\rfloor", EndFence("floor")),
                    (r"\lvert", Bar),
                    (r"\rvert", Bar),
                    (r"\vert", Bar),
                    (r"\lVert", Norm),
                    (r"\rVert", Norm),
                    (r"\Vert", Norm),
                    (r"\lbrace", SetOpen),
                    (r"\rbrace", SetClose),
                    (r"\|", Norm),
                    ("|", Bar),
                    (".", SetClose),
                ] {
                    if let Some(after) = tail.strip_prefix(raw) {
                        *tail = after;
                        return Ok(token);
                    }
                }
                return Err(Fault::format(crate::tr().latex_parenthesis()));
            }
            *tail = &tail[1..];
            if c == '(' { SizedLeft } else { SizedRight }
        }
        _ => {
            if let Some(token) = symbols::command(word) {
                token
            } else if let Some(c) = identifier::greek(word) {
                Id(c.to_string())
            } else {
                return Err(Fault::unsupported(crate::tr().unknown_latex_command(word)));
            }
        }
    })
}

// A declared operator may use typographic spacing, e.g. arg\,max.
pub(super) fn operator_label(s: &str) -> String {
    let mut label = s.replace(r"\_", "_");
    for space in [r"\,", r"\!", r"\:", r"\;", r"\ ", r"\quad ", r"\qquad "] {
        label = label.replace(space, "");
    }
    label.retain(|c| !c.is_whitespace() && c != '~');
    label
}

fn named_operator(s: &str, tail: &str) -> Token {
    let rest = tail.trim_start();
    if rest.is_empty()
        || rest.starts_with(['(', '^', ')', ',', ';', '}'])
        || rest.starts_with(r"\left")
    {
        Token::Id(s.into())
    } else {
        Token::Function(s.into())
    }
}

pub(super) fn content_function(s: &str) -> bool {
    matches!(
        s,
        "min"
            | "max"
            | "gcd"
            | "lcm"
            | "arg"
            | "floor"
            | "ceiling"
            | "card"
            | "mean"
            | "median"
            | "mode"
            | "variance"
            | "sdev"
            | "sech"
            | "csch"
            | "coth"
            | "arccosh"
            | "arccot"
            | "arccoth"
            | "arccsc"
            | "arccsch"
            | "arcsec"
            | "arcsech"
            | "arcsinh"
            | "arctanh"
    )
}

fn letter_or_group<'a>(tail: &mut &'a str) -> Res<&'a str> {
    let s = tail.trim_start();
    if s.starts_with(|c: char| c.is_ascii_alphabetic()) {
        *tail = &s[1..];
        Ok(&s[..1])
    } else {
        braced(tail)
    }
}

fn braced<'a>(tail: &mut &'a str) -> Res<&'a str> {
    let (body, rest) = tail
        .trim_start()
        .strip_prefix('{')
        .and_then(|s| s.split_once('}'))
        .ok_or_else(|| Fault::format(crate::tr().braces_required()))?;
    *tail = rest;
    Ok(body)
}

pub(super) fn script_start(name: &str) -> Option<usize> {
    let (head, rest) = name.split_once('_')?;
    (head.len() == 1
        || rest.bytes().all(|c| c.is_ascii_digit())
        || matches!(head, "lim" | "log" | "sin" | "cos" | "tan"))
    .then_some(head.len())
}

pub(super) fn reserved(name: &str) -> bool {
    matches!(name, "root" | "sqrt" | "lim" | "binom" | "frac" | "vec") || function(name)
}

pub(super) fn function(name: &str) -> bool {
    matches!(
        name,
        "sin"
            | "cos"
            | "tan"
            | "log"
            | "ln"
            | "abs"
            | "exp"
            | "det"
            | "sinh"
            | "cosh"
            | "tanh"
            | "arcsin"
            | "arccos"
            | "arctan"
            | "cot"
            | "sec"
            | "csc"
            | "norm"
            | "tr"
    )
}

pub(super) fn name(job: &Job, name: &str) -> Res<Token> {
    identifier::validate(name)?;
    if job.kind == Kind::Expression {
        match name {
            "root" => return Ok(Token::Root),
            "sqrt" => return Ok(Token::SquareRoot),
            "lim" => return Ok(Token::Large("lim")),
            "binom" => return Ok(Token::Binomial),
            "frac" => return Ok(Token::Fraction),
            "vec" => return Ok(Token::Prefix("vec")),
            _ if function(name) => return Ok(Token::Function(name.into())),
            _ => {}
        }
    }
    Ok(Token::Id(name.into()))
}

pub(super) fn literal(job: &Job, text: &str) -> Res<Token> {
    // Let numeric classes enforce their lexical rules before value-mode rounding.
    let mode = if job.kind == Kind::Expression {
        job.mode
    } else {
        Mode::Source
    };
    let n = crate::number::Number::parse(text, job.lang, mode, false)?;
    if !n.sign.is_empty() {
        return Err(Fault::format(crate::tr().sign_separate()));
    }
    Ok(Token::Number(n.formula_literal(mode)))
}

fn delimiters(text: &str) -> Res<&str> {
    for (open, close) in [("$$", "$$"), ("$", "$"), (r"\(", r"\)"), (r"\[", r"\]")] {
        if let Some(body) = text.strip_prefix(open) {
            return body
                .strip_suffix(close)
                .ok_or_else(|| Fault::format(crate::tr().latex_unclosed()));
        }
    }
    Ok(text)
}

/// Expand one compact Unicode symbol with exactly the same scope as a
/// structured fraction or root. A preceding integer makes a mixed number.
pub(super) fn compact(out: &mut Vec<Token>, c: char, kind: Kind) -> Res<bool> {
    use Token::*;
    if matches!(c, '∛' | '∜') {
        let degree = if c == '∛' { "3" } else { "4" };
        out.extend([SquareRoot, Bracket, Number(degree.into()), EndBracket]);
    } else if let Some((n, d)) = vulgar_fraction(c) {
        let mixed = kind == Kind::Expression
            && matches!(out.last(), Some(Number(x)) if x.bytes().all(|b| b.is_ascii_digit()));
        if mixed {
            out.insert(out.len() - 1, Left);
            out.push(Op("+"));
        }
        out.extend([
            Fraction,
            Brace,
            Number(n.to_string()),
            EndBrace,
            Brace,
            Number(d.to_string()),
            EndBrace,
        ]);
        if mixed {
            out.push(Right);
        }
    } else {
        return Ok(false);
    }
    if out.len() > limits::TOKENS {
        return Err(Fault::limit("tokens"));
    }
    Ok(true)
}

pub(super) fn tokens(job: &Job, source: &str) -> Res<Vec<Token>> {
    let expanded;
    let text = if job.syntax == Syntax::Latex && macros::needed(job, source) {
        expanded = macros::expand(job, source)?;
        expanded.as_str()
    } else {
        source
    };
    tokenize(job, text)
}

fn tokenize(job: &Job, mut text: &str) -> Res<Vec<Token>> {
    use Token::*;
    if job.syntax.xml() {
        return super::mathml::tokens(job, text);
    }
    let latex = job.syntax == Syntax::Latex;
    if latex {
        text = delimiters(text)?;
    }
    let mut out = Vec::new();
    while let Some(c) = next_char(text) {
        let s = text;
        text = &text[c.len_utf8()..];
        if c.is_whitespace() {
            continue;
        }
        if out.len() >= limits::TOKENS {
            return Err(Fault::limit("tokens"));
        }
        let token = match c {
            '`' if !latex && job.kind == Kind::Expression => {
                let (name, rest) = text
                    .split_once('`')
                    .ok_or_else(|| Fault::format(crate::tr().operands()))?;
                identifier::validate(name)?;
                if script_start(name).is_none() {
                    return Err(Fault::format(crate::tr().operands()));
                }
                text = rest;
                Id(name.to_owned())
            }
            '"' if job.kind == Kind::Expression => {
                let (literal, rest) = super::literal::quoted(s)?;
                text = rest;
                Text(literal)
            }
            '(' => Left,
            ')' => Right,
            '{' if latex || job.kind == Kind::Expression => Brace,
            '}' if latex || job.kind == Kind::Expression => EndBrace,
            '[' => Bracket,
            ']' => EndBracket,
            ',' => Comma,
            ':' if matches!(job.kind, Kind::Ratio | Kind::Expression) => Colon,
            '%' if job.kind == Kind::Percent => Percent,
            '+' => Op("+"),
            '-' if text.starts_with('>') => {
                text = &text[1..];
                Op("→")
            }
            '-' => Op("-"),
            '×' | '·' | '⋅' if job.kind != Kind::Expression => Op("*"),
            '*' => Op("*"),
            '/' | '÷' => Op("/"),
            '^' => Op("^"),
            '=' => Op("="),
            '≤' => Op("<="),
            '≥' => Op(">="),
            '≠' => Op("!="),
            '≈' => Op("≈"),
            '!' | '<' | '>' if text.starts_with('=') => {
                text = &text[1..];
                Op(match c {
                    '!' => "!=",
                    '<' => "<=",
                    _ => ">=",
                })
            }
            '<' => Op("<"),
            '>' => Op(">"),
            '√' => SquareRoot,
            '&' if latex => Align,
            '⁽' if job.kind == Kind::Expression => {
                let (raw, rest) = text
                    .split_once('⁾')
                    .ok_or_else(|| Fault::format(crate::tr().operands()))?;
                let digits = raw
                    .chars()
                    .map(number::superscript)
                    .collect::<Option<String>>()
                    .ok_or_else(|| Fault::format(crate::tr().integer_exponent()))?;
                out.extend([Op("^"), Brace, Left, literal(job, &digits)?, Right]);
                text = rest;
                EndBrace
            }
            c if job.kind == Kind::Expression && symbols::SUPERSCRIPTS.contains(c) => {
                let plain = symbols::translate(c, symbols::SUPERSCRIPTS, symbols::UPPER_PLAIN)
                    .ok_or_else(|| Fault::unsupported(crate::tr().unknown_symbol()))?;
                out.extend([Op("^"), Brace, Id(plain.to_string())]);
                EndBrace
            }
            c if symbols::SUBSCRIPTS.contains(c) && job.kind == Kind::Expression => {
                let mut lower = String::new();
                let mut bytes = 0;
                for d in s.chars() {
                    let Some(ascii) = symbols::translate(d, symbols::SUBSCRIPTS, symbols::PLAIN)
                    else {
                        break;
                    };
                    lower.push(ascii);
                    bytes += d.len_utf8();
                }
                text = &s[bytes..];
                out.extend([Sub, Brace]);
                let mut sub = tokens(job, &lower)?;
                sub.pop();
                if out.len() + sub.len() >= limits::TOKENS {
                    return Err(Fault::limit("tokens"));
                }
                out.extend(sub);
                EndBrace
            }
            c if number::superscript(c).is_some() => {
                let mut exponent = String::new();
                let mut consumed = 0;
                let directional = out.iter().any(|t| t == &Op("→"));
                for c in s.chars() {
                    let Some(ascii) = number::superscript(c) else {
                        break;
                    };
                    if directional && !exponent.is_empty() && matches!(ascii, '+' | '-') {
                        // The side mark in x → y²⁺ follows the power.
                        break;
                    }
                    exponent.push(ascii);
                    consumed += c.len_utf8();
                }
                text = &s[consumed..];
                if matches!(exponent.as_str(), "+" | "-") && directional {
                    out.push(if exponent == "+" {
                        Post("⁺")
                    } else {
                        Post("⁻")
                    });
                    continue;
                }
                let (sign, digits) = number::split_sign(&exponent);
                let n = crate::number::Number::parse(
                    number::unsigned(digits)?,
                    job.lang,
                    job.mode,
                    true,
                )?;
                if text.trim_start().starts_with('^') {
                    return Err(Fault::format(crate::tr().integer_exponent()));
                }
                if out.len() + 2 + usize::from(!sign.is_empty()) > limits::TOKENS {
                    return Err(Fault::limit("tokens"));
                }
                out.push(Op("^"));
                if job.kind == Kind::Expression {
                    out.push(Brace);
                }
                if !sign.is_empty() {
                    out.push(Op(sign));
                }
                if job.kind == Kind::Expression {
                    out.push(Number(n.whole));
                    EndBrace
                } else {
                    Number(n.whole)
                }
            }
            '\\' if latex => {
                if let Some(first @ ('\\' | '{' | '}' | '|')) = next_char(text) {
                    text = &text[1..];
                    out.push(match first {
                        '\\' => Line,
                        '{' => SetOpen,
                        '}' => SetClose,
                        _ => Norm,
                    });
                    continue;
                }
                if let Some(rest) = text.strip_prefix([' ', ',', ':', ';', '!']) {
                    text = rest;
                    continue;
                }
                if let Some(rest) = text.strip_prefix('%') {
                    text = rest;
                    out.push(Percent);
                    continue;
                }
                let len = text.bytes().take_while(u8::is_ascii_alphabetic).count();
                let (name, rest) = text.split_at(len);
                text = rest;
                // A raised circle denotes degrees. A baseline \circ is a
                // different operator and must not silently change its meaning.
                if name == "circ" && (out.ends_with(&[Op("^")]) || out.ends_with(&[Op("^"), Brace]))
                {
                    out.push(Post("°"));
                    continue;
                }
                if name == "mathop" && text.trim_start().starts_with("{}") {
                    text = &text.trim_start()[2..];
                    continue;
                }
                if matches!(
                    name,
                    "quad"
                        | "qquad"
                        | "limits"
                        | "nolimits"
                        | "displaystyle"
                        | "textstyle"
                        | "thinspace"
                        | "big"
                        | "Big"
                        | "bigg"
                        | "Bigg"
                        | "bigl"
                        | "Bigl"
                        | "biggl"
                        | "Biggl"
                        | "bigr"
                        | "Bigr"
                        | "biggr"
                        | "Biggr"
                        | "scriptstyle"
                        | "scriptscriptstyle"
                        | "medspace"
                        | "thickspace"
                ) {
                    continue;
                }
                command(job, name, &mut text)?
            }
            '0'..='9' => {
                let mut len = s.bytes().take_while(u8::is_ascii_digit).count();
                // In lists a bare comma can separate arguments. The TeX
                // decimal spelling 1{,}20 is explicit in both linear formats.
                if job.kind == Kind::Expression
                    && job.lang.pack().numbers.comma.is_some()
                    && let Some(fraction) = s[len..].strip_prefix("{,}")
                    && fraction.as_bytes().first().is_some_and(u8::is_ascii_digit)
                {
                    let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
                    let value = format!("{},{}", &s[..len], &fraction[..digits]);
                    text = &fraction[digits..];
                    out.push(literal(job, &value)?);
                    continue;
                }
                let sep = s.as_bytes().get(len).copied();
                if sep == Some(b'.')
                    || (sep == Some(b',')
                        && job.lang.pack().numbers.comma.is_some()
                        && s.as_bytes().get(len + 1).is_some_and(u8::is_ascii_digit)
                        && !in_list(&out, &s[len + 1..]))
                {
                    len += 1;
                    len += s[len..].bytes().take_while(u8::is_ascii_digit).count();
                }
                text = &s[len..];
                literal(job, &s[..len])?
            }
            'a'..='z' | 'A'..='Z' => {
                let mut len = s
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                if job.kind == Kind::Expression {
                    if let Some(start) = script_start(&s[..len]) {
                        len = start;
                    } else if s[..len].ends_with('_') && s[len..].starts_with('{') {
                        // A final explicit _{…} also works after a name with
                        // an internal underscore, such as foo_bar_{n+1}.
                        len -= 1;
                    }
                    if s[len..].starts_with('(')
                        && let Some(style) = MatrixStyle::from_name(&s[..len])
                    {
                        text = &s[len + 1..];
                        out.push(BeginText(style));
                        continue;
                    }
                }
                let (id, tail) = s.split_at(len);
                text = tail;
                name(job, id)?
            }
            _ => {
                if job.kind == Kind::Expression && compact(&mut out, c, job.kind)? {
                    continue;
                }
                let sym = c.to_string();
                if job.kind == Kind::Expression
                    && let Some(token) = symbols::token(&sym)
                {
                    out.push(token);
                    continue;
                }
                identifier::validate(&sym)
                    .map_err(|_| Fault::unsupported(crate::tr().unsupported_symbol(c)))?;
                Id(sym)
            }
        };
        out.push(token);
    }
    out.push(End);
    Ok(out)
}

// Only an explicit marker in this list can disambiguate decimal commas.
// Ignore separators inside quoted atoms, child groups and later expressions.
fn has_separator(mut rest: &str, marker: char) -> bool {
    let mut depth = 0usize;
    while let Some(c) = rest.chars().next() {
        if depth == 0 && rest.starts_with(r"\end{") {
            return false;
        }
        if c == '"' {
            let Ok((_, tail)) = literal::quoted(rest) else {
                return false;
            };
            rest = tail;
            continue;
        }
        match c {
            '(' | '[' | '{' | '⟨' | '⦃' => depth += 1,
            ')' | ']' | '}' | '⟩' | '⦄' if depth == 0 => return false,
            ')' | ']' | '}' | '⟩' | '⦄' => depth -= 1,
            _ if depth == 0 && c == marker => return true,
            _ => {}
        }
        rest = &rest[c.len_utf8()..];
    }
    false
}

// Commas between adjacent digits remain decimal marks outside list notation.
fn in_list(out: &[Token], after_comma: &str) -> bool {
    use Token::*;
    let mut depth = 0;
    let mut comma = false;
    let mut semi = false;
    let mut align = false;
    for (i, t) in out.iter().enumerate().rev() {
        match t {
            Right | SizedRight | EndBracket | SetClose | EndAngle | Finish(_) | EndBrace => {
                depth += 1
            }
            Left | SizedLeft | Bracket | SetOpen | Angle | Begin(_) | BeginText(_) | Brace
                if depth > 0 =>
            {
                depth -= 1
            }
            Comma if depth == 0 => comma = true,
            Semi if depth == 0 => semi = true,
            Align if depth == 0 => align = true,
            // [1,2;3,4] is the existing two-by-two matrix spelling.
            Bracket => return i == 0 || !matches!(out[i - 1], SquareRoot),
            Begin(_) => return !(align || has_separator(after_comma, '&')),
            BeginText(_) => return true,
            SetOpen | Angle => return !(semi || has_separator(after_comma, ';')),
            // Bare braces in a collection inherit the outer list context:
            // {1,{2,3}} has a nested set. TeX argument braces (as in
            // \frac{1,20}{3}) instead shield a decimal from an outer list.
            Brace if i > 0 && matches!(out[i - 1], Brace | SetOpen | Comma | Semi) => {
                if semi || has_separator(after_comma, ';') {
                    return false;
                }
            }
            Brace => {
                return (i == 0
                    || matches!(out[i - 1], Sub | Op("×" | "*"))
                    || matches!(out[i - 1], Op(op) if symbols::set_operator(op)))
                    && !(semi || has_separator(after_comma, ';'));
            }
            Left | SizedLeft => {
                if i > 0 && out[i - 1] == Root {
                    // root(3,27) has two arguments. A semicolon frees a
                    // comma in the degree, as in root(1,20;3,5).
                    return !(semi || comma || has_separator(after_comma, ';'));
                }
                return (i > 0
                    && matches!(
                        out[i - 1],
                        Binomial | Fraction | Id(_) | Post(_) | Op("∈" | "∉")
                    )
                    || after_comma.split_once(')').is_some_and(|(_, tail)| {
                        let tail = tail.trim_start();
                        tail.starts_with(['∈', '∉'])
                            || tail.starts_with(r"\in")
                            || tail.starts_with(r"\notin")
                    }))
                    && !(semi || has_separator(after_comma, ';'));
            }
            _ => {}
        }
    }
    false
}
