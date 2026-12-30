//! Model numbers preserve printed letter runs. Separators between fields
//! carry no arithmetic sign, and leading zeros are meaningful.
//! Only Kind::Marking enters this parser.
use crate::{
    EntryKind, Form, Kind, Locale,
    engine::{self, Answer, Fault, Job, Res},
    identifier, limits, measure,
    number::{self, Number},
    numeric::decimal,
    text::{
        self,
        lex::{connector as separator, digit, gap, greek, letter, word_len},
    },
    words,
};

fn dash(c: char) -> bool {
    matches!(
        c,
        '-' | '_' | '‐' | '‑' | '‒' | '–' | '—' | '−' | '－' | '﹣'
    )
}

// A dot may precede a field (Mk.14, A1.B2). Leave sentence punctuation
// and abbreviations to the text reader unless another index follows.
fn token_len(s: &str) -> usize {
    let mut end = word_len(s);
    while end != 0 && s[end..].starts_with('.') {
        let start = end + 1;
        let field = &s[start..start + word_len(&s[start..])];
        if !field.chars().any(|c| digit(c).is_some()) {
            break;
        }
        end = start + field.len();
    }
    end
}

fn standard(prefix: &str) -> bool {
    matches!(prefix, "ГОСТ" | "ТУ" | "ОСТ" | "ISO" | "DIN" | "IEC" | "GB")
}

// The final index may be printed separately from its label. An angle
// equation or a quantity on the same line starts a new item instead.
fn separate_index<'a>(job: &Job, tail: &'a str) -> Option<&'a str> {
    let start = tail.trim_start_matches(gap);
    let (index, after) = start.split_at(token_len(start));
    if index.starts_with(|c| digit(c).is_some()) && !index.contains(letter) {
        return (measure::in_text(job.lang, after).is_none()
            && job.dictionaries.unit_in_text(after).is_none())
        .then_some(after);
    }
    (index.starts_with(greek) && index.chars().count() == 1 && !text::starts_equation(start))
        .then_some(after)
}

// Recognize an uppercase designation with fields separated in print.
// Remember the last complete field, never an intervening dash or gap.
// A following unit still belongs to a quantity, e.g. ДЛИНА 10–12 мм.
fn spaced_marking<'a>(job: &Job, s: &'a str, prefix: &str) -> Option<&'a str> {
    let numeric = |c| digit(c).is_some();
    let designator = prefix.split(|c| numeric(c) || dash(c)).next()?;
    if !(1..=12).contains(&designator.chars().count())
        || !designator.chars().all(|c| c.is_uppercase() || greek(c))
    {
        return None;
    }
    let indices = &prefix[designator.len()..];
    let mut rest = &s[prefix.len()..];
    if let Some(i) = indices.find(letter) {
        if indices[..i].chars().any(numeric) && indices[i..].chars().all(char::is_uppercase) {
            let after = separate_index(job, rest)?;
            return Some(&s[..s.len() - after.len()]);
        }
        return None;
    }
    let has_unit = |tail: &str| {
        measure::in_text(job.lang, tail).is_some() || job.dictionaries.unit_in_text(tail).is_some()
    };
    let mut has_number = !indices.is_empty();
    let mut separated = indices.contains(dash);
    let mut candidate = None;
    for position in 0..6 {
        let start = rest.trim_start_matches(gap);
        let explicit = start.starts_with(dash);
        if let Some(after_dash) = start.strip_prefix(dash) {
            rest = after_dash.trim_start_matches(gap);
        } else if start.len() != rest.len() {
            rest = start;
        } else {
            break;
        }
        let field = &rest[..token_len(rest)];
        if field.is_empty()
            || (has_number
                && !explicit
                && field.starts_with(numeric)
                && (separated || field.contains(letter)))
        {
            break;
        }
        let tail = &rest[field.len()..];
        if position == 0 && standard(prefix) && field.chars().all(char::is_uppercase) {
            // ГОСТ Р, DIN EN, ISO IEC
            rest = tail;
            continue;
        }
        separated |= explicit || field.contains(dash);
        if let Some(i) = field.find(letter) {
            let suffix = &field[i..];
            if !(has_number || i > 0) || !suffix.starts_with(|c: char| c.is_uppercase() || greek(c))
            {
                break;
            }
            // An uppercase heading may be followed by one or several
            // measurements. The slash in 220В/50Гц separates quantities.
            if ((!separated && i > 0) || suffix.contains(['/', '⁄'])) && has_unit(&rest[i..]) {
                break;
            }
            if suffix.chars().any(numeric)
                || (suffix.ends_with(greek) && (i > 0 || suffix.chars().count() > 1))
            {
                return Some(&s[..s.len() - tail.len()]);
            }
            if let Some(after) = separate_index(job, tail) {
                return Some(&s[..s.len() - after.len()]);
            }
            break;
        }
        if standard(prefix) || (separated && !has_unit(tail)) {
            candidate = Some(&s[..s.len() - tail.len()]);
        }
        has_number = true;
        rest = tail;
    }
    candidate
}

pub(crate) fn number_group(l: Locale, s: &str, digits: bool) -> Res<String> {
    if s.bytes().filter(u8::is_ascii_digit).count() > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    if let Some((whole, fraction)) = s.split_once(['.', ',']) {
        let n = Number {
            whole: number::unsigned(whole)?.into(),
            sign: "",
            sep: s[whole.len()..].chars().next(),
            fraction: number::unsigned(fraction)?.into(),
        };
        return decimal::speak(l, &n, digits, Default::default());
    }
    if digits || number::unpad(s).len() > limits::word_digits(l) {
        words::digits(l, s, false)
    } else {
        words::plain(l, s)
    }
}

fn read(job: &Job, source: &str, digits: bool) -> Res<String> {
    let l = job.lang;
    let invalid = || Fault::format(crate::tr().invalid_marking());
    // Multiple dots and standard numbers denote separate fields.
    // Keep an ordinary decimal point in specifications like TX-1.25M.
    let prefix = source
        .split(|c| gap(c) || dash(c) || digit(c).is_some())
        .next()
        .unwrap_or("");
    let dotted = source.matches('.').nth(1).is_some() || standard(prefix);
    let mut chars = source.char_indices().peekable();
    let mut parts = Vec::new();
    let mut next_field = true;
    let mut expanded = 0;
    while let Some((at, c)) = chars.next() {
        if let Some((entry, used)) = job.dictionaries.marking(&source[at..]) {
            let label = job.dictionary_reading(entry);
            expanded += label.len();
            if expanded > limits::RESPONSE_BYTES {
                return Err(Fault::limit("response_bytes"));
            }
            parts.push(label.to_owned());
            while chars.next_if(|&(i, _)| i < at + used).is_some() {}
        } else if let Some(first) = digit(c) {
            let mut s = first.to_string();
            let mut point = false;
            while let Some(&(_, next)) = chars.peek() {
                if let Some(d) = digit(next) {
                    s.push(d);
                } else if !point
                    && (next == ',' || next == '.' && !dotted)
                    && chars.clone().nth(1).and_then(|(_, v)| digit(v)).is_some()
                {
                    point = true;
                    s.push(next);
                } else {
                    break;
                }
                chars.next();
            }
            parts.push(number_group(l, &s, digits)?);
        } else if greek(c) {
            let name = identifier::letter_name(l, engine::normalize_char(c)).ok_or_else(invalid)?;
            parts.push(name.into());
        } else if letter(c) {
            let mut group = c.to_string();
            while let Some((_, next)) = chars.next_if(|&(_, v)| letter(v) && !greek(v)) {
                group.push(next);
            }
            parts.push(group);
        } else if gap(c) {
            continue;
        } else if !next_field && separator(c) {
            if matches!(c, '/' | '⁄' | '×') {
                let slash = c != '×';
                parts.push(
                    match (l, slash) {
                        (Locale::Ru, true) => "дробь",
                        (Locale::Ru, false) => "на",
                        (Locale::Zh, true) => "斜杠",
                        (Locale::Zh, false) => "乘",
                        (_, true) => "slash",
                        (_, false) => "by",
                    }
                    .into(),
                );
            }
            next_field = true;
            continue;
        } else {
            return Err(invalid());
        }
        next_field = false;
    }
    if next_field {
        return Err(invalid());
    }
    // A space is a field boundary even in Chinese. 十四十二 would sound
    // like one malformed number instead of the two groups 14 and 12.
    Ok(parts.join(" "))
}

// Keep adjacent measurements, scientific quantities and dimensions on the
// ordinary reader. A digit-leading model can start with a unit alias (3М).
fn quantity(job: &Job, source: &str, word: &str) -> Res<bool> {
    let Some((_, end)) = measure::number_prefix(job.lang, source, Kind::Text)? else {
        return Ok(false);
    };
    if end >= word.len() {
        return Ok(true);
    }
    let suffix = &source[end..];
    if text::dimension(job.lang, suffix).is_some() {
        return Ok(true);
    }
    if let Some((_, used, _)) = text::unit_after(job, suffix)? {
        return Ok(end + used >= word.len()
            || suffix[used..].starts_with(['/', '×'])
            || suffix[used..].starts_with(dash));
    }
    Ok(false)
}

fn fields(job: &Job, s: &str) -> Res<Option<(String, usize)>> {
    let len = token_len(s);
    let compact = &s[..len];
    let word = spaced_marking(job, s, compact).unwrap_or(compact);
    if let Some((entry, used)) = job.dictionaries.full_marking(s, word.len()) {
        return Ok(Some((job.dictionary_reading(entry).to_owned(), used)));
    }
    if word.is_empty() {
        return Ok(None);
    }
    if word.contains(char::is_numeric)
        && let Some(entry) = job.dictionaries.exact(word)
        && entry.kind == EntryKind::Term
    {
        return Ok(Some((job.dictionary_reading(entry).to_owned(), word.len())));
    }
    let digits = job.form == Form::Digits;
    if let Some(phrase) = job.dictionaries.model(job, word, digits)? {
        return Ok(Some((phrase, word.len())));
    }
    if !word.contains(letter) || !word.chars().any(|c| digit(c).is_some()) {
        return Ok(None);
    }
    // Superscripts are also part of a printed unit, e.g. cm² in a legend.
    if word.chars().any(|c| number::superscript(c).is_some())
        && measure::standalone(job.lang, word).is_some()
    {
        return Ok(None);
    }
    if word.starts_with(|c| digit(c).is_some()) && quantity(job, s, word)? {
        return Ok(None);
    }
    Ok(Some((read(job, word, digits)?, word.len())))
}

pub(crate) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let mut reader = text::Reader::new(job, source);
    let whole = source.trim();
    if let Some(e) = job.dictionaries.exact(whole)
        && e.kind != EntryKind::Unit
    {
        reader.emit(
            &source.replacen(whole, job.dictionary_reading(e), 1),
            source.len(),
            false,
        )?;
    } else if whole.starts_with(|c| digit(c).is_some())
        && whole.ends_with(|c| digit(c).is_some())
        && whole
            .chars()
            .all(|c| digit(c).is_some() || separator(c) || gap(c))
    {
        let rendered = read(job, whole, job.form == Form::Digits)?;
        reader.emit(&source.replacen(whole, &rendered, 1), source.len(), false)?;
    }
    while !reader.rest.is_empty() {
        if let Some((phrase, used)) = fields(job, reader.rest)? {
            reader.emit(&phrase, used, false)?;
        } else {
            reader.step()?;
        }
    }
    Ok(reader.finish("marking.fields"))
}
