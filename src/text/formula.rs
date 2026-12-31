//! Recognize a bounded formula span without consuming the surrounding
//! sentence's punctuation. Leave ordinary identifiers, dates and units to
//! their existing readers. The mathematical parser validates the span.
use super::*;
use crate::expression::subscript_char;

// Consume one script only. The expression parser validates the contents
// of a braced script. Keep the end of a word or file name out of the span.
pub(super) fn script_len(s: &str, decimal_comma: bool) -> Option<usize> {
    let tail = if s.starts_with(subscript_char) {
        s.trim_start_matches(subscript_char)
    } else {
        let body = s.strip_prefix(['_', '^'])?.trim_start_matches(gap);
        let body = body.strip_prefix(['+', '-', '−']).unwrap_or(body);
        if body.starts_with('{') {
            let mut level = 0;
            let mut end = None;
            for (at, c) in body.char_indices() {
                if at >= limits::FORMULA_BYTES || matches!(c, '\r' | '\n') {
                    return None;
                }
                match c {
                    '{' => level += 1,
                    '}' => {
                        level -= 1;
                        if level == 0 {
                            end = Some(at + 1);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            &body[end?..]
        } else if body.starts_with(|c: char| c.is_ascii_digit()) {
            let digits = |c: char| c.is_ascii_digit();
            let after = body.trim_start_matches(digits);
            let fraction = after.strip_prefix('.').or_else(|| {
                if decimal_comma {
                    after
                        .strip_prefix(',')
                        .or_else(|| after.strip_prefix("{,}"))
                } else {
                    None
                }
            });
            match fraction {
                Some(part) if part.starts_with(digits) => part.trim_start_matches(digits),
                _ => after,
            }
        } else {
            let c = body.chars().next()?;
            if !c.is_ascii_alphabetic() && !greek(c) {
                return None;
            }
            &body[c.len_utf8()..]
        }
    };
    if tail.starts_with(|c: char| letter(c) || c.is_ascii_digit() || matches!(c, '_' | '@' | '\\'))
        || tail
            .strip_prefix('.')
            .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()))
    {
        return None;
    }
    let len = s.len() - tail.len();
    (len <= limits::FORMULA_BYTES).then_some(len)
}

// A dash, slash or exponent alone could be a date, a model or a unit.
// Prefer math when there is a relation, an unambiguous addition, or a
// common variable such as x in x². The full parser checks precedence.
fn unmarked(s: &str, decimal_comma: bool) -> Option<&str> {
    let mut arithmetic = false;
    let mut relation = false;
    let mut end = 0;
    let mut depth = 0;
    let mut operand = false;
    let mut letters = false;
    let mut indexed = false;
    for (at, c) in s.char_indices() {
        if at >= limits::FORMULA_BYTES {
            return None;
        }
        if at < end {
            continue;
        }
        let next = &s[at + c.len_utf8()..];
        match engine::normalize_char(c) {
            '0'..='9' if !letters => {
                if operand && at != end {
                    break;
                }
                operand = true;
            }
            '.' | ','
                if operand
                    && !letters
                    && at == end
                    && next.starts_with(|n: char| n.is_ascii_digit()) => {}
            v if v.is_ascii_alphabetic() || greek(v) => {
                if operand || next.starts_with(|n: char| letter(n) || n.is_ascii_digit()) {
                    if at == end {
                        return None;
                    }
                    break;
                }
                letters = true;
                operand = true;
            }
            '(' if !operand || indexed && at == end => {
                depth += 1;
                operand = false;
                letters = false;
            }
            ',' | ';' if depth > 0 && operand => {
                operand = false;
                letters = false;
            }
            ')' if depth > 0 => depth -= 1,
            v if operand && (letters || arithmetic) && (c == '_' || subscript_char(v)) => {
                end = at + script_len(&s[at..], decimal_comma)?;
                indexed = true;
                continue;
            }
            '^' if operand && next.starts_with('{') => {
                end = at + script_len(&s[at..], decimal_comma)?;
                arithmetic = true;
                continue;
            }
            '²' | '³' => arithmetic = true,
            op @ ('+' | '-' | '*' | '/' | '×' | '÷' | '·' | '^' | '±' | '∓' | '=' | '≠' | '≈'
            | '<' | '>' | '≤' | '≥') => {
                if matches!(op, '=' | '≠' | '≈' | '<' | '>' | '≤' | '≥') {
                    relation = true;
                } else {
                    arithmetic |= operand;
                }
                letters = false;
                operand = false;
            }
            v if gap(v) => continue,
            _ => break,
        }
        end = at + c.len_utf8();
    }
    let value = &s[..end];
    let expression = arithmetic
        && !value.contains(|v: char| v.is_ascii_uppercase())
        && (value.contains(['x', 'y', 'z', '+', '±', '∓', '−'])
            || value.contains("--")
            || value.contains(greek));
    ((relation || expression || indexed) && operand && depth == 0).then_some(value)
}

fn span<'a>(before: &str, s: &'a str, decimal_comma: bool) -> Option<(&'a str, usize)> {
    for (open, close) in [(r"\(", r"\)"), (r"\[", r"\]"), ("$$", "$$"), ("$", "$")] {
        if let Some(tail) = s.strip_prefix(open) {
            let (body, after) = tail.split_once(close)?;
            // Avoid reading the two currency markers in "$5 and $10" as
            // the start and end of an inline formula.
            if body.len() > limits::FORMULA_BYTES
                || body.trim().is_empty()
                || body.contains(['\r', '\n'])
                || before.ends_with('\\')
                || open == "$"
                    && (after.starts_with(|c: char| c.is_ascii_digit())
                        || body.starts_with(char::is_whitespace)
                        || body.ends_with(char::is_whitespace))
            {
                return None;
            }
            return Some((body, s.len() - after.len()));
        }
    }
    if before.ends_with(|c: char| {
        !c.is_whitespace()
            && !matches!(c, '(' | '[' | '«' | '“' | ':' | '：' | '㐀'..='鿿' | '豈'..='﫿')
    }) {
        return None;
    }
    let value = unmarked(s, decimal_comma)?;
    Some((value, value.len()))
}

pub(super) fn starts(s: &str) -> bool {
    // Sentence boundary detection precedes locale-specific conversion.
    span("", s, true).is_some()
}

pub(super) fn read(job: &Job, before: &str, s: &str) -> Option<(String, usize)> {
    let decimal_comma = job.lang == Locale::Ru;
    let (source, used) = span(before, s, decimal_comma)?;
    // Let the quantity reader keep the number and its unit together.
    // In a sum such as 3+4=7 кг the last word must be «килограммов».
    if source.len() == used
        && source.ends_with(|c: char| digit(c).is_some())
        && !source.ends_with(subscript_char)
        && !source
            .rfind('_')
            .is_some_and(|i| script_len(&source[i..], decimal_comma) == Some(source.len() - i))
        && unit_after(job, &s[used..]).ok()?.is_some()
    {
        let (lhs, rhs) = source.rsplit_once('=')?;
        let left = unmarked(lhs.trim(), decimal_comma)?;
        let tail = &s[used - rhs.trim_start().len()..];
        // A measured variable takes the accusative after «составляет».
        // Keep the customary reading of an arithmetic equality unchanged.
        let equals = if job.lang == Locale::Ru && starts_equation(source) {
            "составляет"
        } else {
            job.lang.pack().math.equals
        };
        let (right, len) = read_numeric(job, tail, equals).ok()??;
        if len <= rhs.trim_start().len() {
            return None;
        }
        let words = crate::expression::inline_reading(job, left).ok()?;
        let label = job.lang.join(&[&words, equals, &right]);
        return Some((label, s.len() - tail.len() + len));
    }
    let words = crate::expression::inline_reading(job, source).ok()?;
    Some((words, used))
}
