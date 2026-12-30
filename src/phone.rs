//! Telephone numbers are sequences of fields. Readings never change the
//! country prefix, replace a trunk prefix, or drop a leading zero.
use crate::{
    Form, Locale,
    engine::{self, Answer, Fault, Job, Res},
    limits, tr, words,
};

mod prose;
mod reverse;
pub(crate) use prose::in_text;

#[derive(Default)]
struct Phone {
    plus: bool,
    digits: String,
    groups: Vec<usize>,
    extension: String,
}

fn gap(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\r' | '\n' | '\u{2028}' | '\u{2029}')
}

fn dash(c: char) -> bool {
    matches!(c, '-' | '‐' | '‑' | '‒' | '–' | '—' | '−' | '－' | '﹣')
}

fn digit(c: char) -> bool {
    engine::normalize_char(c).is_ascii_digit()
}

fn extension_start(s: &str) -> Option<&str> {
    let s = s.trim_start_matches(gap);
    let s = s
        .strip_prefix([',', '，', ';', '；'])
        .unwrap_or(s)
        .trim_start_matches(gap);
    for marker in [
        "добавочный",
        "доб.",
        "доб",
        "extension",
        "ext.",
        "ext",
        "x",
        "#",
        "分机号",
        "分机",
        "转",
    ] {
        if let Some(prefix) = s.get(..marker.len())
            && prefix.to_lowercase() == marker
        {
            let tail = s[marker.len()..].trim_start_matches(gap);
            return Some(
                tail.strip_prefix([':', '：', '='])
                    .unwrap_or(tail)
                    .trim_start_matches(gap),
            );
        }
    }
    None
}

fn take_digits<'a>(s: &'a str, out: &mut String) -> Res<&'a str> {
    let rest = s.trim_start_matches(digit);
    if s.len() == rest.len() {
        return Err(bad());
    }
    out.extend(
        s[..s.len() - rest.len()]
            .chars()
            .map(engine::normalize_char),
    );
    if out.len() > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    Ok(rest)
}

fn bad() -> Fault {
    Fault::format(tr().invalid_phone())
}

impl Phone {
    fn scan(source: &str, in_text: bool) -> Res<(Self, &str)> {
        let mut rest = source;
        let mut p = Self::default();
        if let Some(next) = rest.strip_prefix(['+', '＋']) {
            p.plus = true;
            rest = next.trim_start_matches(gap);
        }
        let mut parenthesized = false;
        loop {
            let close = match rest.chars().next() {
                Some('(') => Some(')'),
                Some('（') => Some('）'),
                _ => None,
            };
            if let Some(close) = close {
                if parenthesized || p.groups.len() > 1 || (p.plus && p.groups.is_empty()) {
                    return Err(bad());
                }
                rest = rest[close.len_utf8()..].trim_start_matches(gap);
            }
            let start = p.digits.len();
            rest = take_digits(rest, &mut p.digits)?;
            p.groups.push(p.digits.len() - start);
            if let Some(close) = close {
                parenthesized = true;
                rest = rest
                    .trim_start_matches(gap)
                    .strip_prefix(close)
                    .ok_or_else(bad)?;
            }
            let next = rest.trim_start_matches(gap);
            let separated = next.strip_prefix(|c| dash(c) || c == '.');
            let following = separated.map_or(next, |s| s.trim_start_matches(gap));
            if !following.starts_with(digit) && !following.starts_with(['(', '（']) {
                if close.is_some() {
                    return Err(bad());
                }
                break;
            }
            // Don't absorb a separate quantity or another sentence.
            if in_text && p.stop_before(rest, next, following) {
                break;
            }
            rest = following;
        }
        if let Some(ext) = extension_start(rest).filter(|s| s.starts_with(digit)) {
            rest = take_digits(ext, &mut p.extension)?;
        }
        if p.digits.len() + p.extension.len() > limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
        Ok((p, rest))
    }

    fn value(&self) -> String {
        let mut s = if self.plus {
            format!("+{}", self.digits)
        } else {
            self.digits.clone()
        };
        if !self.extension.is_empty() {
            s.push_str(";ext=");
            s.push_str(&self.extension);
        }
        s
    }

    fn speak(&self, l: Locale, digits: bool) -> Res<String> {
        let grouped = l == Locale::Ru && !digits;
        let sign = if !self.plus {
            ""
        } else if l == Locale::Zh {
            "加"
        } else {
            words::sign(l, "+")
        };
        let main = if grouped {
            self.russian_groups()?
        } else {
            words::digits(l, &self.digits, true)?
        };
        let mut result = l.join(&[sign, &main]);
        if !self.extension.is_empty() {
            let extra = if grouped {
                local_groups(&self.extension)?.join(", ")
            } else {
                words::digits(l, &self.extension, true)?
            };
            result.push_str(match l {
                Locale::Ru => ", добавочный ",
                Locale::Zh => "转",
                _ => ", extension ",
            });
            result.push_str(&extra);
        }
        Ok(result)
    }

    fn russian_groups(&self) -> Res<String> {
        let s = self.digits.as_str();
        // Keep explicit two- and three-digit groups, including foreign
        // area codes. For a solid or partly formatted national number the
        // conventional Russian grouping is [8 / +7] ABC XXX XX XX.
        let national = s.len() == 11
            && (s.starts_with('7')
                || (!self.plus && s.starts_with('8'))
                || (self.plus && s.starts_with('1')));
        let sizes: &[usize] = if self.groups.iter().all(|n| *n <= 3) {
            &self.groups
        } else if national && !matches!(self.groups.as_slice(), [1, 2 | 4 | 5, ..]) {
            &[1, 3, 3, 2, 2]
        } else if !self.plus
            && s.len() == 10
            && self.groups.first().is_some_and(|&n| n == 3 || n >= 7)
        {
            &[3, 3, 2, 2]
        } else if self.plus && self.groups.len() == 1 {
            // No reliable boundary for an unfamiliar international prefix.
            return words::digits(Locale::Ru, s, true);
        } else {
            &self.groups
        };
        let mut parts = Vec::new();
        let mut i = 0;
        for &n in sizes {
            parts.extend(local_groups(&s[i..i + n])?);
            i += n;
        }
        Ok(parts.join(", "))
    }
}

fn local_groups(s: &str) -> Res<Vec<String>> {
    if s.len() <= 3 {
        return Ok(vec![words::plain(Locale::Ru, s)?]);
    }
    // A seven-digit subscriber number starts with a triple. Shorter
    // numbers are split in pairs from the right, with an initial singleton.
    let first = if s.len() == 7 { 3 } else { 2 - s.len() % 2 };
    let mut groups = vec![words::plain(Locale::Ru, &s[..first])?];
    for start in (first..s.len()).step_by(2) {
        groups.push(words::plain(Locale::Ru, &s[start..start + 2])?);
    }
    Ok(groups)
}

pub(crate) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let digits = job.form == Form::Digits;
    if job.reverse {
        let mut a = Answer::value(reverse::parse(l, source, digits)?.value());
        a.rule("code.phone");
        return Ok(a);
    }
    let source = if source
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("tel:"))
    {
        source[4..].trim_start()
    } else {
        source
    };
    if source.starts_with('-') {
        return Err(Fault::format(tr().negative_code()));
    }
    let (p, rest) = Phone::scan(source, false)?;
    if !rest.is_empty() {
        return Err(bad());
    }
    let mut a = Answer::new(p.value(), p.speak(l, digits)?);
    a.rule("code.phone");
    if !digits {
        match l {
            Locale::Ru => a.alt(tr().form_digits(), p.speak(l, true)?),
            Locale::En => a.alt(tr().phone_oh(), a.text.replace("zero", "oh")),
            Locale::Zh => a.alt(tr().phone_yi(), a.text.replace('幺', "一")),
            #[cfg(test)]
            _ => {}
        }
    }
    Ok(a)
}
