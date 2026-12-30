//! Text in a formula is data, including when it contains a backslash.
use super::*;

/// Normalize mathematical spelling outside inert strings only. A quoted
/// minus sign, superscript, full-width digit or styled letter is data.
pub(crate) fn normalize_math(s: &str) -> String {
    let mut rest = s.trim();
    if !rest.contains('"') && !rest.contains(r"\text") {
        return engine::normalize_formula(rest);
    }
    let mut result = String::with_capacity(rest.len());
    while let Some(c) = rest.chars().next() {
        let after = if c == '"' {
            quoted(rest).ok().map(|(_, tail)| tail)
        } else if let Some(mut tail) = rest.strip_prefix(r"\text") {
            from_tex(&mut tail).ok().map(|_| tail)
        } else {
            None
        };
        if let Some(tail) = after {
            result.push_str(&rest[..rest.len() - tail.len()]);
            rest = tail;
        } else {
            result.push(engine::normalize_char(c));
            rest = &rest[c.len_utf8()..];
        }
    }
    result
}

pub(super) fn quote(s: &str) -> String {
    serde_json::to_string(s).expect("string")
}

pub(super) fn quoted(s: &str) -> Res<(String, &str)> {
    let mut iter = serde_json::Deserializer::from_str(s).into_iter::<String>();
    let text = iter.next().and_then(Result::ok).ok_or_else(invalid)?;
    if text.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        return Err(invalid());
    }
    Ok((text, &s[iter.byte_offset()..]))
}
pub(super) fn xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\r', "&#13;")
}
const SPECIALS: &[(char, &str)] = &[
    ('\\', r"\textbackslash{}"),
    ('^', r"\textasciicircum{}"),
    ('~', r"\textasciitilde{}"),
    ('{', r"\{"),
    ('}', r"\}"),
    ('&', r"\&"),
    ('%', r"\%"),
    ('#', r"\#"),
    ('_', r"\_"),
    ('$', r"\$"),
];
pub(super) fn tex(s: &str) -> String {
    let mut result = String::from(r"\text{");
    for c in s.chars() {
        if let Some((_, escape)) = SPECIALS.iter().find(|x| x.0 == c) {
            result.push_str(escape)
        } else {
            result.push(c)
        }
    }
    result.push('}');
    result
}
fn invalid() -> Fault {
    Fault::format(crate::tr().xml_text_only())
}
pub(super) fn from_tex(tail: &mut &str) -> Res<String> {
    let mut result = String::new();
    let mut s = tail.trim_start().strip_prefix('{').ok_or_else(invalid)?;
    while let Some(c) = s.chars().next() {
        match c {
            '}' => {
                *tail = &s[1..];
                return Ok(result);
            }
            '{' => return Err(invalid()),
            '\\' => {
                let Some(&(c, seq)) = SPECIALS.iter().find(|(_, seq)| s.starts_with(seq)) else {
                    return Err(invalid());
                };
                result.push(c);
                s = &s[seq.len()..]
            }
            _ => {
                result.push(c);
                s = &s[c.len_utf8()..]
            }
        }
    }
    Err(invalid())
}
