use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Token {
    Number(String),
    Id(String),
    Function(String),
    Op(&'static str),
    Left,
    Right,
    SizedLeft,
    SizedRight,
    Brace,
    EndBrace,
    Row,
    EndRow,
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
        "times" | "cdot" => Op("*"),
        "div" => Op("/"),
        "le" | "leq" => Op("<="),
        "ge" | "geq" => Op(">="),
        "ne" | "neq" => Op("!="),
        "approx" => Op("≈"),
        "sin" | "cos" | "tan" | "log" | "ln" | "abs" => Function(word.into()),
        "operatorname" | "mathrm" | "mathit" => {
            let (body, rest) = tail
                .trim_start()
                .strip_prefix('{')
                .and_then(|s| s.split_once('}'))
                .ok_or_else(|| Fault::format(crate::tr().braces_required()))?;
            *tail = rest;
            if word == "operatorname" {
                if !function(body) {
                    return Err(Fault::unsupported(crate::tr().unknown_latex_function()));
                }
                Function(body.into())
            } else {
                // Font commands have no semantic effect. In particular,
                // function names must survive a round trip through <mi>.
                name(job, &body.replace(r"\_", "_"))?
            }
        }
        "left" | "right" => {
            let c = if word == "left" { '(' } else { ')' };
            *tail = tail
                .trim_start()
                .strip_prefix(c)
                .ok_or_else(|| Fault::format(crate::tr().latex_parenthesis()))?;
            if c == '(' { SizedLeft } else { SizedRight }
        }
        _ => {
            if let Some(c) = identifier::greek(word) {
                Id(c.to_string())
            } else {
                return Err(Fault::unsupported(crate::tr().unknown_latex_command(word)));
            }
        }
    })
}

pub(super) fn reserved(name: &str) -> bool {
    matches!(name, "root" | "sqrt") || function(name)
}

pub(super) fn function(name: &str) -> bool {
    matches!(name, "sin" | "cos" | "tan" | "log" | "ln" | "abs")
}

pub(super) fn name(job: &Job, name: &str) -> Res<Token> {
    identifier::validate(name)?;
    if job.kind == Kind::Expression {
        match name {
            "root" => return Ok(Token::Root),
            "sqrt" => return Ok(Token::SquareRoot),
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
    let mut value = n.canonical();
    if n.sep == Some(',') && mode == Mode::Source {
        value = value.replace('.', ",");
    }
    Ok(Token::Number(value))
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

pub(super) fn tokens(job: &Job, mut text: &str) -> Res<Vec<Token>> {
    use Token::*;
    if job.syntax == Syntax::Mathml {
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
            '(' => Left,
            ')' => Right,
            '{' if latex => Brace,
            '}' if latex => EndBrace,
            '[' if latex => Bracket,
            ']' if latex => EndBracket,
            ',' => Comma,
            ':' if job.kind == Kind::Ratio => Colon,
            '%' if job.kind == Kind::Percent => Percent,
            '+' => Op("+"),
            '-' => Op("-"),
            '*' | '×' | '·' | '⋅' => Op("*"),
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
            c if number::superscript(c).is_some() => {
                let mut exponent = String::new();
                let mut consumed = 0;
                for c in s.chars() {
                    let Some(ascii) = number::superscript(c) else {
                        break;
                    };
                    exponent.push(ascii);
                    consumed += c.len_utf8();
                }
                text = &s[consumed..];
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
                if !sign.is_empty() {
                    out.push(Op(sign));
                }
                Number(n.whole)
            }
            '\\' if latex => {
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
                if matches!(name, "quad" | "qquad") {
                    continue;
                }
                command(job, name, &mut text)?
            }
            '0'..='9' => {
                let mut len = s.bytes().take_while(u8::is_ascii_digit).count();
                let sep = s.as_bytes().get(len).copied();
                // In root(3,27) the comma terminates the integer degree, including in ru-RU.
                let degree = out.ends_with(&[Root, Left]);
                if sep == Some(b'.')
                    || (sep == Some(b',') && job.lang.pack().numbers.comma.is_some() && !degree)
                {
                    len += 1;
                    len += s[len..].bytes().take_while(u8::is_ascii_digit).count();
                }
                text = &s[len..];
                literal(job, &s[..len])?
            }
            'a'..='z' | 'A'..='Z' => {
                let len = s
                    .bytes()
                    .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
                    .count();
                let (id, tail) = s.split_at(len);
                text = tail;
                name(job, id)?
            }
            _ => {
                let sym = c.to_string();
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
