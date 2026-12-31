//! Lexical precision lives here. No path from text goes through a binary float.
use crate::{
    Locale, Mode,
    engine::{Fault, Res},
    limits,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Number {
    pub sign: &'static str,
    pub whole: String,
    pub sep: Option<char>,
    pub fraction: String,
}

pub(crate) fn unpad(s: &str) -> &str {
    let n = s.trim_start_matches('0');
    if n.is_empty() { "0" } else { n }
}

pub(crate) fn unsigned(s: &str) -> Res<&str> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Fault::format(crate::tr().expected_digits()));
    }
    if s.len() > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    Ok(s)
}

pub(crate) fn split_sign(s: &str) -> (&'static str, &str) {
    if let Some(t) = s.strip_prefix('-') {
        ("-", t)
    } else if let Some(t) = s.strip_prefix('+') {
        ("+", t)
    } else {
        ("", s)
    }
}

pub(crate) fn superscript(c: char) -> Option<char> {
    let i = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻".chars().position(|k| c == k)?;
    Some(b"0123456789+-"[i] as char)
}

impl Number {
    pub fn parse(s: &str, locale: Locale, mode: Mode, integer: bool) -> Res<Self> {
        let (sign, s) = split_sign(s);
        let sep = s
            .chars()
            .find(|&c| c == '.' || (c == ',' && locale.pack().numbers.comma.is_some()));
        if integer && sep.is_some() {
            return Err(Fault::format(crate::tr().expected_integer()));
        }
        let (whole, tail) = if let Some(c) = sep {
            let (whole, tail) = s
                .split_once(c)
                .ok_or_else(|| Fault::format(crate::tr().separator_missing()))?;
            (whole, unsigned(tail)?)
        } else {
            (s, "")
        };
        let group = whole.chars().find(|c| !c.is_ascii_digit());
        let whole = if let Some(g) = group {
            if !(matches!(g, ' ' | '\u{a0}' | '\u{202f}')
                || (g == ',' && locale.pack().numbers.comma.is_none()))
            {
                return Err(Fault::format(crate::tr().group_separator()));
            }
            let mut digits = String::new();
            for (i, p) in whole.split(g).enumerate() {
                if !(1..=3).contains(&p.len())
                    || (i > 0 && p.len() != 3)
                    || !p.bytes().all(|b| b.is_ascii_digit())
                {
                    return Err(Fault::format(crate::tr().group_size()));
                }
                digits.push_str(p);
            }
            digits
        } else {
            unsigned(whole)?.to_owned()
        };
        if whole.len() + tail.len() > limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
        let mut n = Self {
            sign,
            whole,
            sep,
            fraction: tail.into(),
        };
        n.apply(mode);
        Ok(n)
    }

    pub fn apply(&mut self, mode: Mode) {
        if mode == Mode::Value {
            self.whole = unpad(&self.whole).to_owned();
            self.fraction
                .truncate(self.fraction.trim_end_matches('0').len());
            if self.fraction.is_empty() {
                self.sep = None;
            }
            if self.sign == "+" || self.is_zero() {
                self.sign = "";
            }
        }
    }

    pub fn is_zero(&self) -> bool {
        self.whole
            .bytes()
            .chain(self.fraction.bytes())
            .all(|b| b == b'0')
    }
    pub fn canonical(&self) -> String {
        self.with_separator('.')
    }

    /// Formula leaves carry their own separator. A single formula may use
    /// different spellings of the same number in neighbouring operands.
    pub(crate) fn formula_literal(&self, mode: Mode) -> String {
        let sep = if mode == Mode::Source {
            self.sep.unwrap_or('.')
        } else {
            '.'
        };
        self.with_separator(sep)
    }

    fn with_separator(&self, sep: char) -> String {
        if self.fraction.is_empty() {
            format!("{}{}", self.sign, self.whole)
        } else {
            format!("{}{}{sep}{}", self.sign, self.whole, self.fraction)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(s: &str, l: Locale, m: Mode) -> Res<String> {
        Ok(Number::parse(s, l, m, false)?.canonical())
    }
    #[test]
    fn lexical_precision() {
        for (src, spelling, value) in [
            ("-000,00", "-000.00", "0"),
            ("+01,200", "+01.200", "1.2"),
            ("12\u{202f}345,0", "12345.0", "12345"),
            ("-00012.50", "-00012.50", "-12.5"),
        ] {
            assert_eq!(n(src, Locale::Ru, Mode::Source).unwrap(), spelling);
            assert_eq!(n(src, Locale::Ru, Mode::Value).unwrap(), value);
        }
        assert_eq!(n("1,234.50", Locale::En, Mode::Source).unwrap(), "1234.50");
        assert_eq!(n("1,234", Locale::Ru, Mode::Source).unwrap(), "1.234");
    }

    #[test]
    fn invalid_numbers() {
        for s in [
            "1 2",
            "",
            "-",
            "0.",
            "1,23.2",
            ".2",
            "1.2.3",
            "2e5",
            "--2",
            "1  000",
            "0000 000",
            "1,000 000",
            "一",
        ] {
            assert!(n(s, Locale::En, Mode::Source).is_err(), "{s}");
        }
        assert!(n(&"9".repeat(limits::DIGITS), Locale::Zh, Mode::Source).is_ok());
        assert!(n(&"9".repeat(limits::DIGITS + 1), Locale::Zh, Mode::Source).is_err());
    }
}
