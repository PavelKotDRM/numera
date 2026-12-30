//! Scan a literal quantity without using floating point. Exponents attached
//! to measurement symbols are handled separately by the unit grammar.
use super::{Fault, Locale, Mode, Number, Res, limits};
use crate::{engine, number};

/// Scan only the numeric prefix. In particular neither the 2 in m2 nor the
/// 3 in m^3 may become a second number in running text.
pub(crate) fn number_prefix(l: Locale, s: &str, kind: crate::Kind) -> Res<Option<(Number, usize)>> {
    let mut chars = s.char_indices().peekable();
    let mut raw = String::new();
    if let Some((_, c)) = chars.next_if(|&(_, c)| matches!(engine::normalize_char(c), '+' | '-')) {
        raw.push(engine::normalize_char(c));
    }
    let mut group = None;
    let mut count = 0;
    let mut point = false;
    let mut end = 0;
    let comma = l.pack().numbers.comma.is_some();
    while let Some((i, c)) = chars.next() {
        let v = engine::normalize_char(c);
        if v.is_ascii_digit() {
            count += 1;
            raw.push(v);
            end = i + c.len_utf8();
        } else if !point {
            let space = matches!(v, ' ' | '\u{a0}' | '\u{202f}');
            let separator = if space { ' ' } else { v };
            if !space && !matches!(v, '.' | ',') {
                break;
            }
            let following = chars
                .clone()
                .take(4)
                .take_while(|&(_, d)| engine::normalize_char(d).is_ascii_digit())
                .count();
            // The input of a measurement may be foreign to the reading
            // language. Preserve unambiguous decimal commas even in English.
            if (space || !comma && v == ',')
                && (1..=3).contains(&count)
                && group.is_none_or(|g| g == separator && count == 3)
                && following == 3
            {
                count = 0;
                group = Some(separator);
            } else if !space && following > 0 && group != Some(separator) {
                if count == 0 {
                    raw.push('0');
                }
                raw.push(if comma { v } else { '.' });
                point = true;
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if end == 0 {
        return Ok(None);
    }
    let mut n = Number::parse(&raw, l, Mode::Source, false)?;
    end += scale_number(&mut n, &s[end..], (kind == crate::Kind::Text).then_some(l))?;
    Ok(Some((n, end)))
}

fn read_exponent(s: &str, decimal: bool) -> Res<Option<(i32, usize)>> {
    let (begin, superscripts) = if decimal {
        (0, false)
    } else if s.starts_with('^') {
        (1, false)
    } else {
        (0, true)
    };
    let braced = !decimal && !superscripts && s[begin..].starts_with('{');
    let start = begin + usize::from(braced);
    let mut end = start;
    let mut digits = String::new();
    for (offset, c) in s[start..].char_indices() {
        let c1 = if superscripts {
            number::superscript(c)
        } else {
            Some(engine::normalize_char(c))
        };
        match c1 {
            Some(v @ ('+' | '-')) if offset == 0 => digits.push(v),
            Some(v @ '0'..='9') => digits.push(v),
            _ => break,
        }
        end = start + offset + c.len_utf8();
        if digits.trim_start_matches(['+', '-']).len() > limits::EXPONENT_DIGITS {
            return Err(Fault::limit("exponent"));
        }
    }
    if braced {
        if !s[end..].starts_with('}') {
            return Ok(None);
        }
        end += 1;
    }
    Ok(digits.parse().ok().map(|n| (n, end)))
}

// Move the point on the original digit string. A plain dimension like
// "2 × 10 mm" has no exponent. An E notation in prose requires a unit.
fn scale_number(n: &mut Number, tail: &str, prose: Option<Locale>) -> Res<usize> {
    let power = n.whole == "10"
        && n.fraction.is_empty()
        && tail.starts_with(|c| c == '^' || number::superscript(c).is_some());
    let decimal = tail.starts_with(['e', 'E']);
    let rest = if power {
        tail
    } else if decimal {
        let exponent = &tail[1..];
        if let Some(l) = prose {
            let suffix = exponent
                .strip_prefix(['+', '-', '−'])
                .unwrap_or(exponent)
                .trim_start_matches(|c| engine::normalize_char(c).is_ascii_digit());
            if suffix.len() == exponent.len() || super::in_text(l, suffix).is_none() {
                return Ok(0);
            }
        }
        exponent
    } else if let Some(after) = tail
        .trim_start_matches([' ', '\u{a0}', '\u{202f}'])
        .strip_prefix(['×', '·', '⋅', '*'])
        .and_then(|s| s.trim_start_matches(' ').strip_prefix("10"))
    {
        after
    } else {
        return Ok(0);
    };
    let Some((exponent, used)) = read_exponent(rest, decimal)? else {
        return Ok(0);
    };
    if power {
        n.whole = "1".into();
    }
    let point = n.whole.len() as i32 + exponent;
    let mut digits = std::mem::take(&mut n.whole);
    digits.push_str(&n.fraction);
    let size = digits.len().max(point.max(0) as usize) + (1 - point).max(0) as usize;
    if size > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    if point <= 0 {
        n.whole = "0".into();
        n.fraction = format!("{}{digits}", "0".repeat((-point) as usize));
    } else {
        let point = point as usize;
        if point > digits.len() {
            digits.push_str(&"0".repeat(point - digits.len()));
        }
        n.fraction = digits.split_off(point);
        n.whole = number::unpad(&digits).to_owned();
    }
    n.sep = (!n.fraction.is_empty()).then_some('.');
    Ok(tail.len() - rest.len() + used)
}
