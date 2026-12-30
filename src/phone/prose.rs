//! Only explicit telephone labels or recognizable phone formatting may
//! override normal numbers, measurements and punctuation in running text.
use super::*;

fn labelled(before: &str) -> bool {
    let before = before.trim_end_matches(|c| gap(c) || matches!(c, ':' | '：' | '.' | '№'));
    if before.ends_with("电话")
        || before.ends_with("手机")
        || before.ends_with("传真")
        || before.ends_with("电话号码")
        || before.ends_with("手机号")
        || before.ends_with("手机号码")
        || before.ends_with("热线")
        || before.ends_with("拨打")
    {
        return true;
    }
    let last = |c: char| !c.is_alphabetic();
    let label = before.rsplit(last).next().unwrap_or("");
    if label.eq_ignore_ascii_case("number") {
        let previous = before[..before.len() - label.len()].trim_end_matches(gap);
        return previous.rsplit(last).next().is_some_and(|s| {
            ["phone", "mobile", "telephone", "cell", "fax"]
                .iter()
                .any(|name| s.eq_ignore_ascii_case(name))
        });
    }
    label.len() <= 24
        && matches!(
            label.to_lowercase().as_str(),
            "тел"
                | "телефон"
                | "телефону"
                | "телефона"
                | "телефоны"
                | "звоните"
                | "позвоните"
                | "моб"
                | "факс"
                | "tel"
                | "telephone"
                | "phone"
                | "mobile"
                | "cell"
                | "fax"
                | "call"
        )
}

impl Phone {
    /// A sentence stop or a space after a complete number must not pull the
    /// next measurement into the subscriber's number.
    pub(super) fn stop_before(&self, rest: &str, next: &str, following: &str) -> bool {
        if next.strip_prefix('.').is_some_and(|s| s.starts_with(gap)) {
            return true;
        }
        let count = self.digits.len();
        if count >= 15 {
            return true;
        }
        if rest.len() == next.len() {
            return false;
        }
        let d = &self.digits;
        let complete = match (self.plus, d.as_bytes()[0]) {
            (true, b'1' | b'7') | (false, b'7' | b'8') => count == 11,
            (true, b'8') if d.starts_with("86") => count == 13,
            (false, b'1') if count == 11 => true,
            (false, _) => count == 10,
            _ => false,
        };
        complete
            || matches!(self.groups.as_slice(), [3, 3, 4] | [3, 4, 4] | [4, 4, 4])
            || (count >= 6 && following.starts_with(['(', '（']))
            || (!self.plus
                && matches!(self.groups.as_slice(), [3, 2, 2] | [2, 2, 2])
                && next.len() == following.len())
    }

    fn formatted(&self, l: Locale, token: &str) -> bool {
        let n = self.digits.len();
        let area = token.contains(['(', '（']);
        if self.plus {
            // "+1 234 567 890 kg" uses thousands separators. There is
            // insufficient evidence to interpret those as phone groups.
            let thousands = self.groups.iter().skip(1).all(|&size| size == 3);
            let separated_prefix = match self.groups.as_slice() {
                [1, 10] => self.digits.starts_with(['1', '7']),
                [2, 11] => self.digits.starts_with("86"),
                _ => false,
            };
            return (8..=15).contains(&n)
                && (area
                    || separated_prefix
                    || self.groups.len() >= 3 && (token.contains(dash) || !thousands));
        }
        if area && (9..=12).contains(&n) {
            return true;
        }
        let groups = self.groups.as_slice();
        if l == Locale::En
            && (matches!(groups, [3, 3, 4])
                || matches!(groups, [1, 3, 3, 4]) && self.digits.starts_with('1'))
        {
            // NANP area and exchange codes use NXX, with N in 2..=9.
            let local = &self.digits.as_bytes()[n - 10..];
            return local[0] >= b'2' && local[3] >= b'2';
        }
        if l == Locale::Zh {
            if self.digits.starts_with('1') && matches!(groups, [3, 4, 4]) {
                return true;
            }
            if self.digits.starts_with('0')
                && matches!(groups, [3 | 4, 4, 4] | [4, 3, 4] | [3 | 4, 7 | 8])
            {
                return true;
            }
        }
        self.digits.starts_with(['7', '8'])
            && n == 11
            && matches!(self.groups.as_slice(), [1, 3, 3, 2, 2] | [1, 3, 3, 4])
    }
}

pub(crate) fn in_text(l: Locale, before: &str, s: &str) -> Res<Option<(String, usize)>> {
    let first = s.chars().next().expect("nonempty token");
    if !matches!(first, '+' | '＋' | '(' | '（') && !digit(first) {
        return Ok(None);
    }
    let label = labelled(before);
    if !label {
        let first = engine::normalize_char(first);
        let plausible = matches!(first, '+' | '(' | '（' | '7' | '8')
            || (l == Locale::En && matches!(first, '1'..='9'))
            || (l == Locale::Zh && matches!(first, '0' | '1'));
        if !plausible
            || before.ends_with(|c: char| {
                c.is_alphanumeric() || matches!(c, '.' | '_' | '+' | '＋') || dash(c)
            })
        {
            return Ok(None);
        }
        // Refuse long unbroken numbers before doing any field scanning.
        if s.chars().take_while(|&c| digit(c)).take(16).count() > 15 {
            return Ok(None);
        }
    }
    let Ok((phone, rest)) = Phone::scan(s, true) else {
        return Ok(None);
    };
    let used = s.len() - rest.len();
    if !(2..=15).contains(&phone.digits.len())
        || (!label && !phone.formatted(l, &s[..used]))
        || rest
            .strip_prefix([':', '：'])
            .is_some_and(|s| s.starts_with(digit))
        || rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || dash(c))
    {
        return Ok(None);
    }
    Ok(Some((phone.speak(l, false)?, used)))
}
