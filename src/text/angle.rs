//! Only consume the equals sign once both the designator and the
//! angular quantity have been recognized. Ordinary prose keeps its layout.
use super::*;
use measure::angle::{inflected, is_angle, relation};

fn spaces(c: char) -> bool {
    gap(c) || c == '\t'
}

fn variable(s: &str) -> Option<(char, &str)> {
    if let Some(tail) = s.strip_prefix('\\') {
        let cmd = tail.split(|c: char| !c.is_ascii_alphabetic()).next()?;
        return Some((identifier::greek(cmd)?, &tail[cmd.len()..]));
    }
    let c = s.chars().next()?;
    Some((engine::normalize_char(c), &s[c.len_utf8()..]))
}

fn degree_unit(l: Locale, suffix: &str) -> Option<(measure::Unit, usize)> {
    let source = suffix.trim_start_matches(spaces);
    // Double prime plus a full stop is also a spelling of inches. In a
    // degree/minute/second angle the stop belongs to the sentence.
    for (marker, code) in [("″", "″"), ("''", "″"), ("\"", "″"), ("′", "′"), ("'", "′")]
    {
        if let Some(rest) = source.strip_prefix(marker) {
            return Some((measure::in_text(l, code)?.0, suffix.len() - rest.len()));
        }
    }
    for marker in [r"^{\circ}", r"^\circ", r"\degree", "^{°}", "^°"] {
        if let Some(rest) = source.strip_prefix(marker)
            && !rest.starts_with(char::is_alphabetic)
        {
            return Some((measure::in_text(l, "°")?.0, suffix.len() - rest.len()));
        }
    }
    measure::in_text(l, suffix).filter(|(u, _)| is_angle(u))
}

pub(super) struct Head<'a> {
    variable: char,
    indexed: Option<&'a str>,
    relation: &'static str,
    rest: &'a str,
}

pub(super) fn head(s: &str) -> Option<Head<'_>> {
    let (c, tail) = variable(s)?;
    if !greek(c) && !c.is_ascii_alphabetic() {
        return None;
    }
    let mut start = tail.trim_start_matches(spaces);
    let indexed = if start.starts_with('_') || start.starts_with(crate::expression::subscript_char)
    {
        let len = formula::script_len(start, true)?;
        start = &start[len..];
        let name = &s[..s.len() - start.len()];
        start = start.trim_start_matches(spaces);
        Some(name)
    } else {
        None
    };
    [
        ("=", "="),
        ("＝", "="),
        ("≈", "≈"),
        ("≠", "!="),
        ("!=", "!="),
    ]
    .iter()
    .find_map(|&(sign, op)| {
        start.strip_prefix(sign).map(|t| Head {
            variable: c,
            indexed,
            relation: op,
            rest: t.trim_start_matches(spaces),
        })
    })
}

pub(super) fn read(job: &Job, before: &str, s: &str) -> Res<Option<(String, usize, bool)>> {
    let Some(Head {
        variable: c,
        indexed,
        relation: op,
        rest,
    }) = head(s)
    else {
        return Ok(None);
    };
    let l = job.lang;
    let Some((mut n, size)) = measure::number_prefix(l, rest, crate::Kind::Text)? else {
        return Ok(None);
    };
    let Some((mut unit, used)) = degree_unit(l, &rest[size..]) else {
        return Ok(None);
    };
    let label = if let Some(name) = indexed {
        let Ok(label) = crate::expression::inline_reading(job, name) else {
            return Ok(None);
        };
        label
    } else {
        identifier::letter_name(l, c).map_or_else(|| c.to_string(), str::to_owned)
    };
    let masculine = l == Locale::Ru
        && before
            .split_whitespace()
            .next_back()
            .is_some_and(|word| word.to_lowercase() == "угол");
    let mut result = l.join(&[&label, &relation(l, op, c, masculine)]);
    let mut tail = &rest[size + used..];
    loop {
        n.apply(job.mode);
        let quantity = if l == Locale::Ru {
            inflected(&n, &unit)?
        } else {
            unit.speak(l, &n)?
        };
        result.push_str(l.pack().numbers.space);
        result.push_str(&quantity);
        if !matches!(unit.code.as_str(), "°" | "′") {
            break;
        }
        let next = tail.trim_start_matches(spaces);
        if !next.starts_with(|c| engine::normalize_char(c).is_ascii_digit()) {
            break;
        }
        let Some((value, end)) = measure::number_prefix(l, next, crate::Kind::Text)? else {
            break;
        };
        let Some((part, size)) = degree_unit(l, &next[end..]) else {
            break;
        };
        if !matches!(
            (unit.code.as_str(), part.code.as_str()),
            ("°", "′" | "″") | ("′", "″")
        ) {
            break;
        }
        n = value;
        unit = part;
        tail = &next[end + size..];
    }
    Ok(Some((result, s.len() - tail.len(), indexed.is_some())))
}
