//! Locale-specific grammars and shared digit/sign handling.
pub(crate) mod en;
pub(crate) mod ru;
pub(crate) mod zh;

use crate::{
    Family, Locale,
    engine::{Fault, Res},
    number::{unpad, unsigned},
};
pub(crate) use ru::{Case, Gender, Gram};

pub fn normalize(lang: Locale, s: &str) -> String {
    (lang.pack().numbers.normalize)(s)
}

/// Change only the initial of a generated phrase. The rest can contain
/// proper names, abbreviations or case-sensitive technical notation.
pub(crate) fn capitalize_at(s: &mut String, at: usize) {
    if let Some(first) = s[at..].chars().next().filter(|c| c.is_lowercase()) {
        s.replace_range(at..at + first.len_utf8(), &first.to_uppercase().to_string());
    }
}

pub fn sign(lang: Locale, symbol: &str) -> &'static str {
    let n = &lang.pack().numbers;
    match symbol {
        "-" => n.negative,
        "+" => n.positive,
        _ => "",
    }
}

pub fn split_sign(lang: Locale, s: &str) -> (&'static str, &str) {
    for sym in ["-", "+"] {
        if let Some(tail) = s.strip_prefix(sign(lang, sym))
            && let Some(body) = tail.strip_prefix(lang.pack().numbers.space)
        {
            return (sym, body.trim_start());
        }
    }
    ("", s)
}

pub fn digits_table(lang: Locale) -> &'static [&'static str; 10] {
    &lang.pack().numbers.digits
}

pub fn digits(lang: Locale, s: &str, phone: bool) -> Res<String> {
    let n = &lang.pack().numbers;
    let list = unsigned(s)?
        .bytes()
        .map(|b| {
            if phone
                && b == b'1'
                && let Some(one) = n.phone_one
            {
                one
            } else {
                n.digits[usize::from(b - b'0')]
            }
        })
        .collect::<Vec<_>>();
    Ok(lang.join(&list))
}

pub fn parse_digits(lang: Locale, s: &str, phone: bool) -> Res<String> {
    let n = &lang.pack().numbers;
    let mut res = String::new();
    let mut rest = s;
    let bad = || Fault::format(crate::tr().digit_name());
    while !rest.is_empty() {
        let (digit, tail) = n
            .digits
            .iter()
            .enumerate()
            .chain(n.phone_one.filter(|_| phone).iter().map(|one| (1, one)))
            .filter(|(_, name)| !name.is_empty())
            .filter_map(|(i, name)| rest.strip_prefix(*name).map(|tail| (i, tail)))
            .filter(|(_, tail)| tail.is_empty() || tail.starts_with(n.space))
            .min_by_key(|(_, tail)| tail.len())
            .ok_or_else(bad)?;
        if res.len() == crate::limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
        res.push((b'0' + digit as u8) as char);
        if tail.is_empty() {
            break;
        }
        rest = tail.strip_prefix(n.space).ok_or_else(bad)?;
        if rest.is_empty() {
            return Err(bad());
        }
    }
    unsigned(&res)?;
    Ok(res)
}

pub fn small(lang: Locale, n: u32) -> String {
    small_gram(lang, n, Gram::default())
}

pub fn small_gram(lang: Locale, n: u32, g: Gram) -> String {
    cardinal(lang, u128::from(n), g)
}

fn cardinal(lang: Locale, n: u128, g: Gram) -> String {
    (lang.pack().numbers.cardinal)(n, g)
}

pub fn magnitude(lang: Locale, s: &str) -> Res<u128> {
    let d = unpad(unsigned(s)?);
    if d.len() > crate::limits::word_digits(lang) {
        return Err(Fault::limit("word_digits"));
    }
    d.parse()
        .map_err(|_| Fault::format(crate::tr().integer_part()))
}

pub fn card(lang: Locale, s: &str, g: Gram) -> Res<String> {
    let n = magnitude(lang, s)?;
    let prefix = s.len() - unpad(s).len();
    let text = cardinal(lang, n, g);
    if prefix == 0 {
        return Ok(text);
    }
    Ok(lang.join(&[digits(lang, &s[..prefix], false)?, text]))
}

pub fn plain(lang: Locale, s: &str) -> Res<String> {
    card(lang, s, Gram::default())
}

pub fn parse_card(lang: Locale, s: &str, g: Option<Gram>) -> Res<String> {
    let mut text = s;
    let mut zeros = 0;
    let zero = format!("{}{}", digits_table(lang)[0], lang.pack().numbers.space);
    while let Some(tail) = text
        .strip_prefix(&zero)
        .filter(|tail| tail.len() < text.len())
    {
        if tail.is_empty() {
            break;
        }
        zeros += 1;
        text = tail;
    }
    let val = (lang.pack().numbers.parse)(text, g)
        .ok_or_else(|| Fault::format(crate::tr().unknown_cardinal()))?;
    let result = format!("{}{val}", "0".repeat(zeros));
    unsigned(&result)?;
    Ok(result)
}

pub fn parse_small(lang: Locale, s: &str) -> Res<u32> {
    parse_card(lang, s, None)?
        .parse()
        .map_err(|_| Fault::format(crate::tr().integer_range()))
}

pub fn ordinal(lang: Locale, n: u128, g: Gram) -> Res<String> {
    Ok(match lang.regional()?.family {
        Family::Russian if n > crate::limits::RU_ORDINAL => return Err(Fault::limit("ordinal")),
        Family::Russian => ru::ordinal(n as usize, g),
        Family::American => en::ordinal(n),
        Family::Chinese => format!("第{}", zh::card(n, false)),
    })
}

pub fn mixed(lang: Locale, n: u128, g: Gram, legacy: bool) -> Res<String> {
    Ok(match lang.regional()?.family {
        Family::Russian => format!("{n}-{}", ru::suffix(&ordinal(lang, n, g)?, legacy)),
        Family::American => format!("{n}{}", en::suffix(n)),
        Family::Chinese => format!("第{n}"),
    })
}

pub fn parse_ordinal(lang: Locale, s: &str, g: Option<Gram>) -> Res<u128> {
    let val = match lang.regional()?.family {
        Family::Russian => ru::parse_ordinal(s, g).map(|v| v as u128),
        Family::American => en::parse(s, true),
        Family::Chinese => s
            .strip_prefix('第')
            .filter(|s| !s.contains('两'))
            .and_then(zh::parse),
    };
    val.ok_or_else(|| Fault::format(crate::tr().unknown_ordinal()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_boundaries() {
        for l in Locale::ALL.iter().copied() {
            for i in 0..crate::limits::word_digits(l) as u32 {
                let k = 10u128.pow(i);
                for n in [k - 1, k, k + 1, 9 * k] {
                    let s = plain(l, &n.to_string()).unwrap();
                    assert_eq!(
                        parse_card(l, &normalize(l, &s), None).unwrap(),
                        n.to_string(),
                        "{l}: {s}"
                    );
                }
            }
        }
    }
    #[test]
    fn ordinal_forms() {
        for lang in Locale::ALL.iter().copied() {
            if lang.pack().regional.is_none() {
                continue;
            }
            for n in [
                0, 1, 2, 3, 4, 5, 8, 9, 10, 12, 15, 20, 21, 30, 31, 40, 80, 100, 101, 111, 200,
                300, 900, 1000, 1234, 2000, 2024, 20000, 999999,
            ] {
                let s = ordinal(lang, n, Gram::default()).unwrap();
                assert_eq!(
                    parse_ordinal(lang, &normalize(lang, &s), None).unwrap(),
                    n,
                    "{s}"
                );
            }
        }
    }
    #[test]
    fn russian_cases() {
        for g in ru::grammars() {
            for n in [
                0, 1, 2, 3, 4, 8, 20, 21, 35, 94, 105, 399, 719, 1012, 92023, 2020456,
            ] {
                let s = ru::card(n, g);
                assert_eq!(
                    ru::parse(&normalize(Locale::Ru, &s), Some(g)),
                    Some(n),
                    "{s}"
                );
            }
        }
    }
}
