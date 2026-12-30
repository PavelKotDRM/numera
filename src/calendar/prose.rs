//! Recognize bounded calendar fields in prose using the same validators as
//! the standalone modes. A label, version, scale or model can also contain
//! digits and punctuation, so partial matches must not consume its suffix.
use super::*;
use crate::text::{
    lex::{gap, letter},
    sentence_stop,
};

fn word_char(c: char) -> bool {
    letter(c) || c.is_ascii_digit() || c == '_'
}

fn end(rest: &str) -> bool {
    !rest.starts_with(word_char)
        && !rest
            .strip_prefix(['.', '/', ':', '：'])
            .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
}

fn previous(before: &str) -> String {
    let last = before
        .trim_end_matches(gap)
        .rsplit(|c: char| !letter(c))
        .next()
        .unwrap_or("");
    if last.len() <= 32 {
        last.to_lowercase()
    } else {
        String::new()
    }
}

fn date_case(before: &str) -> Case {
    match previous(before).as_str() {
        "к" | "ко" => Case::Dat,
        "перед" | "между" => Case::Ins,
        "" | "сегодня" | "вчера" | "завтра" | "дата" | "на" | "по" | "за" | "было" | "будет" => {
            Case::Nom
        }
        _ => Case::Gen,
    }
}

fn year_tail(rest: &str) -> &str {
    let suffix = rest.trim_start_matches(gap);
    if let Some(after) = suffix.strip_prefix("г.")
        && !after.starts_with(word_char)
    {
        return if sentence_stop(after) {
            &suffix["г".len()..]
        } else {
            after
        };
    }
    suffix
        .strip_prefix("года")
        .filter(|s| !s.starts_with(word_char))
        .unwrap_or(rest)
}

fn named_date(before: &str, s: &str, digits: usize) -> Option<(String, usize)> {
    let day = s[..digits].parse().ok()?;
    let tail = s[digits..].trim_start_matches(gap);
    let (m, name) = RU_MONTHS
        .iter()
        .enumerate()
        .find(|(_, m)| tail.starts_with(**m))?;
    let rest = &tail[name.len()..];
    if !end(rest) {
        return None;
    }
    let case = date_case(before);
    let y = rest.trim_start_matches(gap);
    if y.len() < rest.len()
        && let Some(number) = y.get(..4)
        && number.bytes().all(|c| c.is_ascii_digit())
        && end(&y[4..])
    {
        let d = Date::new(number.parse().ok()?, m as u32 + 1, day).ok()?;
        return Some((
            d.speak_in(Locale::Ru, case).ok()?,
            s.len() - year_tail(&y[4..]).len(),
        ));
    }
    // A yearless date may include 29 February. Use a leap year only for
    // validation and leave the year out of the generated reading.
    let d = Date::new(2000, m as u32 + 1, day).ok()?;
    Some((d.russian_day(case), s.len() - rest.len()))
}

fn suffix<'a>(tail: &'a str, choices: &[&str]) -> Option<&'a str> {
    let body = tail.trim_start_matches(gap);
    choices.iter().find_map(|name| {
        let word = body.get(..name.len())?;
        (word.eq_ignore_ascii_case(name) && !body[word.len()..].starts_with(letter))
            .then(|| &body[word.len()..])
    })
}

fn colon(job: &Job, before: &str, s: &str, digits: usize) -> Option<(String, usize)> {
    let label = before.trim_end_matches(|c| gap(c) || matches!(c, ':' | '：'));
    let last = previous(label);
    if matches!(last.as_str(), "счёт" | "счет" | "score") || label.ends_with("比分") {
        return None;
    }
    if matches!(
        last.as_str(),
        "масштаб"
            | "пропорция"
            | "отношение"
            | "соотношение"
            | "ratio"
            | "scale"
    ) || label.ends_with("比例")
        || s[digits..].starts_with('∶')
    {
        let (_, right) = s.split_once([':', '：', '∶'])?;
        let rest = right.trim_start_matches(|c: char| c.is_ascii_digit());
        if !end(rest) {
            return None;
        }
        let used = s.len() - rest.len();
        let reading = crate::numeric::ratio(job, &s[..used].replace(['：', '∶'], ":")).ok()?;
        return Some((reading.text, used));
    }
    if digits > 2 {
        return None;
    }
    let body = s.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, ':' | '：'));
    if s.len() - body.len() > 12 {
        return None;
    }
    let mut rest = suffix(body, &["AM", "PM", "A.M.", "P.M."]).unwrap_or(body);
    if let Some(zone) = suffix(rest, &["UTC", "Z"]) {
        rest = zone;
        if rest.starts_with(['+', '-']) {
            rest = rest.get(6..)?;
        }
    } else if rest.starts_with('+') {
        rest = rest.get(6..)?;
    }
    if !end(rest) {
        return None;
    }
    // A single digit followed by a pair may be a scale (1:10).
    if digits == 1
        && s.len() - rest.len() == 4
        && s.as_bytes()[2] != b'0'
        && !matches!(
            last.as_str(),
            "в" | "во"
                | "до"
                | "с"
                | "к"
                | "после"
                | "от"
                | "время"
                | "at"
                | "from"
                | "until"
                | "time"
                | "by"
        )
        && !before.ends_with(['在', '于', '从', '到'])
    {
        return None;
    }
    let case = match last.as_str() {
        "в" | "во" | "на" => Case::Acc,
        "до" | "от" | "с" | "со" | "после" | "около" => Case::Gen,
        "к" | "ко" => Case::Dat,
        _ => Case::Nom,
    };
    let used = s.len() - rest.len();
    let raw = &s[..used];
    let spoken = time::in_text(job.lang, raw, case).ok()?;
    let stop = usize::from(raw.ends_with('.') && sentence_stop(rest));
    Some((spoken, used - stop))
}

pub(crate) fn in_text(job: &Job, before: &str, s: &str) -> Option<(String, usize)> {
    if before.ends_with(word_char) || before.ends_with(['.', '/', '+', '-']) {
        return None;
    }
    let digits = s.bytes().take(5).take_while(u8::is_ascii_digit).count();
    let tail = &s[digits..];
    if tail.starts_with([':', '：', '∶']) {
        return colon(job, before, s, digits);
    }
    if job.lang == Locale::Ru && digits <= 2 && tail.starts_with(gap) {
        return named_date(before, s, digits);
    }
    let len = match tail.chars().next()? {
        '-' if digits == 4 => 10,
        '.' if digits == 2 => 10,
        '/' if digits <= 2 => {
            let second = &tail[1..];
            let n = second
                .bytes()
                .take(3)
                .take_while(u8::is_ascii_digit)
                .count();
            if n > 2 || !second[n..].starts_with('/') {
                return None;
            }
            digits + n + 6
        }
        '年' if digits == 4 => {
            s.char_indices().take(11).find(|(_, c)| *c == '日')?.0 + '日'.len_utf8()
        }
        _ => return None,
    };
    let rest = s.get(len..)?;
    if !s[..len].ends_with('日') && (!end(rest) || rest.starts_with('-')) {
        return None;
    }
    let d = Date::parse(job, &s[..len]).ok()?;
    let rest = if job.lang == Locale::Ru {
        year_tail(rest)
    } else {
        rest
    };
    Some((
        d.speak_in(job.lang, date_case(before)).ok()?,
        s.len() - rest.len(),
    ))
}
