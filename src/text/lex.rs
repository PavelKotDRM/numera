//! Word boundaries and character classes for prose. Keep mixed words
//! intact instead of treating embedded digits as standalone numbers.
use crate::{Locale, engine, identifier, number};

pub(crate) fn digit(c: char) -> Option<char> {
    let c = engine::normalize_char(c);
    match c {
        '0'..='9' => Some(c),
        '₀'..='₉' => Some((b'0' + (c as u32 - '₀' as u32) as u8) as char),
        _ => number::superscript(c).filter(char::is_ascii_digit),
    }
}

pub(crate) fn greek(c: char) -> bool {
    matches!(c, 'Ͱ'..='Ͽ' | 'µ' | '∆' | 'Ω' | '\u{1d6a8}'..='\u{1d7c9}')
        && identifier::letter_name(Locale::En, engine::normalize_char(c)).is_some()
}

pub(crate) fn letter(c: char) -> bool {
    c.is_ascii_alphabetic() || greek(c) || matches!(c, 'À'..='ʯ' | 'Ѐ'..='ԯ') && c.is_alphabetic()
}

pub(crate) fn gap(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{202f}')
}

pub(crate) fn connector(c: char) -> bool {
    matches!(
        c,
        '-' | '_'
            | '‐'
            | '‑'
            | '‒'
            | '–'
            | '—'
            | '−'
            | '－'
            | '﹣'
            | '/'
            | '⁄'
            | '×'
            | '.'
            | ','
    )
}

pub(crate) fn word_len(s: &str) -> usize {
    let mut chars = s.char_indices().peekable();
    let mut end = 0;
    let mut numeric = false;
    while let Some((at, c)) = chars.next() {
        let d = digit(c).is_some();
        if letter(c) || d {
            end = at + c.len_utf8();
            numeric = d;
        } else if end == 0
            || !connector(c)
            || end != at
            // A dot before a digit can be internal to an alphanumeric
            // word (v.2). A comma needs a digit on each side.
            || (matches!(c, '.' | ',')
                && !((numeric || c == '.') && chars.peek().and_then(|&(_, v)| digit(v)).is_some()))
        {
            break;
        }
    }
    end
}
