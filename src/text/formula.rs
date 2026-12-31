//! Recognize a bounded formula span without consuming the surrounding
//! sentence's punctuation. Leave ordinary identifiers, dates and units to
//! their existing readers. The mathematical parser validates the span.
use super::*;

// A dash, slash or exponent alone could be a date, a model or a unit.
// Prefer math when there is a relation, an unambiguous addition, or a
// common variable such as x in x². The full parser checks precedence.
fn unmarked(s: &str) -> Option<&str> {
    let mut arithmetic = false;
    let mut relation = false;
    let mut end = 0;
    let mut depth = 0;
    let mut operand = false;
    let mut letters = false;
    for (at, c) in s.char_indices() {
        if at >= limits::FORMULA_BYTES {
            return None;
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
            '(' if !operand => depth += 1,
            ')' if depth > 0 => depth -= 1,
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
    ((relation || expression) && operand && depth == 0).then_some(value)
}

fn span<'a>(before: &str, s: &'a str) -> Option<(&'a str, usize)> {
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
    if before
        .ends_with(|c: char| !c.is_whitespace() && !matches!(c, '(' | '[' | '«' | '“' | ':' | '：'))
    {
        return None;
    }
    let value = unmarked(s)?;
    Some((value, value.len()))
}

pub(super) fn starts(s: &str) -> bool {
    span("", s).is_some()
}

pub(super) fn read(job: &Job, before: &str, s: &str) -> Option<(String, usize)> {
    let (source, used) = span(before, s)?;
    // Let the quantity reader keep the number and its unit together.
    // In a sum such as 3+4=7 кг the last word must be «килограммов».
    if source.len() == used
        && source.ends_with(|c: char| digit(c).is_some())
        && unit_after(job, &s[used..]).ok()?.is_some()
    {
        let (lhs, rhs) = source.rsplit_once('=')?;
        let left = unmarked(lhs.trim())?;
        let tail = &s[used - rhs.trim_start().len()..];
        let (right, len) = read_numeric(job, tail, "").ok()??;
        if len <= rhs.trim_start().len() {
            return None;
        }
        let words = crate::expression::inline_reading(job, left).ok()?;
        let label = job
            .lang
            .join(&[&words, job.lang.pack().math.equals, &right]);
        return Some((label, s.len() - tail.len() + len));
    }
    let words = crate::expression::inline_reading(job, source).ok()?;
    Some((words, used))
}
