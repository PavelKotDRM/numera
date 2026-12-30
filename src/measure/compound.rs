//! Build a unit reading without doing arithmetic on the quantity. Degree
//! markers bind to one factor. Parentheses keep a denominator product intact.
use super::lexicon::{Catalog, Unit};
use crate::{
    limits, number,
    words::{self, Case, Gender, Gram},
};

fn exponent(degree: i32) -> String {
    degree
        .to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            d => "⁰¹²³⁴⁵⁶⁷⁸⁹"
                .chars()
                .nth(d.to_digit(10).unwrap() as usize)
                .unwrap(),
        })
        .collect()
}

pub(super) fn power(base: &Unit, degree: i32) -> Option<Unit> {
    if degree == 1 {
        return Some(base.clone());
    }
    if degree == 0 || degree.unsigned_abs() > limits::EXPONENT {
        return None;
    }
    let mut unit = base.clone();
    unit.code.push_str(&exponent(degree));
    unit.length = false;
    if base.length && matches!(degree, 2 | 3) {
        let (stem, en, zh) = if degree == 2 {
            ("квадратн", "square", "平方")
        } else {
            ("кубическ", "cubic", "立方")
        };
        let endings = match base.gender {
            Gender::M => ["ый", "ых", "ых", "ого", "ый"],
            Gender::F => ["ая", "ые", "ых", "ой", "ую"],
            Gender::N => ["ое", "ых", "ых", "ого", "ое"],
        };
        let hard = degree == 2;
        for (term, ending) in unit.ru.iter_mut().zip(endings) {
            let suffix = if hard {
                ending.to_owned()
            } else {
                ending.replace('ы', "и")
            };
            term.insert_str(0, &format!("{stem}{suffix} "));
        }
        for term in &mut unit.en {
            term.insert_str(0, &format!("{en} "));
        }
        unit.zh.insert_str(0, zh);
    } else {
        let n = degree.unsigned_abs();
        let minus = degree < 0;
        let (ru, en) = match degree {
            2 => ("в квадрате".into(), "squared".into()),
            3 => ("в кубе".into(), "cubed".into()),
            _ => {
                let rank = words::ru::ordinal(
                    n as usize,
                    Gram {
                        gender: Gender::F,
                        case: Case::Prep,
                        ..Default::default()
                    },
                );
                (
                    format!("в {}{rank} степени", if minus { "минус " } else { "" }),
                    format!(
                        "to the {}{} power",
                        if minus { "negative " } else { "" },
                        words::ordinal(crate::Locale::En, n as u128, Gram::default()).ok()?
                    ),
                )
            }
        };
        for term in &mut unit.ru {
            term.push_str(&format!(" {ru}"));
        }
        for term in &mut unit.en {
            term.push_str(&format!(" {en}"));
        }
        unit.zh.insert_str(
            0,
            &format!(
                "{}{}次方",
                if minus { "负" } else { "" },
                words::zh::card(n as u128, false)
            ),
        );
    }
    Some(unit)
}

/// A count such as "тыс. руб." agrees with the multiplier, while the
/// following noun is in the genitive plural. English multipliers are invariant.
fn scale(mut a: Unit, b: Unit) -> Unit {
    a.code.push(' ');
    a.code.push_str(&b.code);
    for term in &mut a.ru {
        term.push(' ');
        term.push_str(&b.ru[2]);
    }
    for term in &mut a.en {
        term.push(' ');
        term.push_str(&b.en[1]);
    }
    a.zh.push_str(&b.zh);
    a
}

pub(super) fn multiplier(unit: &Unit) -> bool {
    matches!(
        unit.code.as_str(),
        "hundred"
            | "thousand"
            | "million"
            | "billion"
            | "trillion"
            | "quadrillion"
            | "quintillion"
            | "wan"
            | "yi"
    )
}

fn product(a: Unit, mut b: Unit) -> Unit {
    b.code.insert_str(0, &format!("{}·", a.code));
    let first = match a.code.as_str() {
        "t" => "тонно",
        "person" => "человеко",
        _ => &a.ru[0],
    };
    for term in &mut b.ru {
        term.insert_str(0, &format!("{first}-"));
    }
    for term in &mut b.en {
        term.insert_str(0, &format!("{}-", a.en[0]));
    }
    b.zh.insert_str(0, &a.zh);
    b.time = false;
    b.length = false;
    b
}

fn multiply(value: &mut Option<Unit>, term: Unit) {
    *value = Some(if let Some(prev) = value.take() {
        product(prev, term)
    } else {
        term
    });
}

fn quotient(mut a: Unit, b: Unit) -> Unit {
    if b.code.contains('·') {
        a.code.push_str(&format!("/({})", b.code));
    } else {
        a.code.push_str(&format!("/{}", b.code));
    }
    let ru = if b.time { "в" } else { "на" };
    for term in &mut a.ru {
        term.push_str(&format!(" {ru} {}", b.ru[4]));
    }
    for term in &mut a.en {
        term.push_str(&format!(" per {}", b.en[0]));
    }
    a.zh.push_str(&format!("每{}", b.zh));
    a.time = false;
    a.length = false;
    a
}

fn split_power(s: &str) -> Option<(&str, i32)> {
    if let Some((base, tail)) = s.split_once('^') {
        let tail = if let Some(tail) = tail.strip_prefix('{') {
            tail.strip_suffix('}')?
        } else {
            tail
        };
        return Some((base, tail.parse().ok()?));
    }
    let base = s.trim_end_matches(|c: char| number::superscript(c).is_some());
    if base != s {
        let tail: String = s[base.len()..]
            .chars()
            .filter_map(number::superscript)
            .collect();
        return Some((base, tail.parse().ok()?));
    }
    if let Some((base, tail)) = s.rsplit_once('-')
        && !tail.is_empty()
        && tail.bytes().all(|n| n.is_ascii_digit())
    {
        return Some((base, tail.parse::<i32>().ok()?.checked_neg()?));
    }
    if let Some(base) = s.strip_suffix('2') {
        return Some((base, 2));
    }
    if let Some(base) = s.strip_suffix('3') {
        return Some((base, 3));
    }
    None
}

fn strip_parens(s: &str) -> Option<&str> {
    if let Some(s) = s.strip_prefix('(') {
        Some(s.strip_suffix(')')?.trim())
    } else {
        Some(s)
    }
}
impl Catalog {
    fn factor(&self, s: &str) -> Option<Unit> {
        if let Some(unit) = self.named(s) {
            return Some(unit.clone());
        }
        let s = s.strip_suffix('.').unwrap_or(s);
        if let Some(unit) = self.named(s) {
            return Some(unit.clone());
        }
        for (marker, degree) in [
            ("кв.", 2),
            ("кв ", 2),
            ("куб.", 3),
            ("куб ", 3),
            ("sq.", 2),
            ("sq ", 2),
            ("cu.", 3),
            ("cu ", 3),
            ("平方", 2),
            ("立方", 3),
        ] {
            if let Some(root) = s.strip_prefix(marker) {
                let base = self.named(root.trim())?;
                return base.length.then(|| power(base, degree))?;
            }
        }
        let (root, degree) = split_power(s)?;
        power(self.named(root.trim())?, degree)
    }

    fn factors(&self, s: &str, spaces: bool, den: &mut Option<Unit>) -> Option<Option<Unit>> {
        let s = strip_parens(s.trim())?;
        if let Some(unit) = self.named(s) {
            return Some(Some(unit.clone()));
        }
        let mut value = None;
        let mut append = |item: &str| {
            if let Some((root, degree)) = split_power(item)
                && degree < 0
                && let Some(base) = self.named(root)
            {
                multiply(den, power(base, degree.checked_neg()?)?);
            } else {
                multiply(&mut value, self.factor(item)?);
            }
            Some(())
        };
        for term in s.split('·') {
            let term = term.trim();
            if term.is_empty() {
                return None;
            }
            if term.contains(' ')
                && self.named(term).is_none()
                && (split_power(term).is_some_and(|(root, _)| root.trim().contains(' '))
                    || self.factor(term).is_none())
            {
                if !spaces {
                    return None;
                }
                for item in term.split_whitespace() {
                    append(item)?;
                }
            } else {
                append(term)?;
            }
        }
        Some(value)
    }

    pub fn resolve(&self, raw: &str) -> Option<Unit> {
        self.parse(raw, true)
    }

    pub fn parse(&self, raw: &str, spaces: bool) -> Option<Unit> {
        if raw.len() > limits::FIELD_BYTES {
            return None;
        }
        if let Some(unit) = self.named(raw) {
            return Some(unit.clone());
        }
        let s = raw
            .replace(['×', '⋅', '∙', '•', '*', '⨯'], "·")
            .replace(['⁄', '∕', '／'], "/")
            .replace('−', "-")
            .replace(['\u{a0}', '\u{202f}'], " ");
        let s = s.trim();
        if let Some(unit) = self.named(s) {
            return Some(unit.clone());
        }
        if let Some((head, raw)) = s.split_once(' ')
            && let Some(prefix) = self.named(match head {
                "10²" | "10^2" => "hundred",
                "10³" | "10^3" => "thousand",
                "10⁶" | "10^6" => "million",
                "10⁹" | "10^9" => "billion",
                "10¹²" | "10^12" => "trillion",
                "10¹⁵" | "10^15" => "quadrillion",
                "10¹⁸" | "10^18" => "quintillion",
                _ => head,
            })
            && multiplier(prefix)
        {
            let unit = scale(prefix.clone(), self.compound(raw.trim(), spaces)?);
            return (unit.code.len() <= limits::FIELD_BYTES).then_some(unit);
        }
        self.compound(s, spaces)
    }

    fn compound(&self, s: &str, spaces: bool) -> Option<Unit> {
        let mut terms = s.split('/');
        let first = terms.next()?;
        let mut den = None;
        // A signed power identifies a scientific product even in running
        // text. A plain space between words does not establish such a product.
        let scientific = s.contains('⁻')
            || s.contains("^-")
            || s.contains("^{-")
            || s.as_bytes()
                .windows(2)
                .any(|p| p[0] == b'-' && p[1].is_ascii_digit());
        let mut num = if first.trim() == "1" {
            None
        } else {
            self.factors(first, spaces || scientific, &mut den)?
        };
        for term in terms {
            if let Some(b) = self.factors(term, spaces || scientific, &mut num)? {
                multiply(&mut den, b);
            }
        }
        let unit = match (num, den) {
            (Some(a), Some(b)) => quotient(a, b),
            (Some(a), None) => a,
            (None, Some(b)) if !b.code.contains('·') => {
                if let Some((root, n)) = split_power(&b.code)
                    && let Some(base) = self.named(root)
                {
                    power(base, n.checked_neg()?)?
                } else {
                    power(&b, -1)?
                }
            }
            (None, Some(b)) => {
                let mut inverse = power(&b, -1)?;
                inverse.code = format!("1/({})", b.code);
                inverse
            }
            (None, None) => return None,
        };
        if unit.code.len() > limits::FIELD_BYTES {
            return None;
        }
        // A composed alias may resolve to a conventional named unit.
        Some(self.named(&unit.code).cloned().unwrap_or(unit))
    }
}
