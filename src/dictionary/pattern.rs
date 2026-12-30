//! Fixed model syntax with up to nine numbered fields. A field consumes
//! one Greek symbol or a numeric group. No regex, backtracking or evaluation.
use super::*;
use crate::{
    identifier,
    marking::number_group,
    text::lex::{connector as separator, digit, greek, letter},
};

fn fields(text: &str) -> Option<(Vec<&str>, Vec<usize>)> {
    let mut parts = Vec::new();
    let mut slots = Vec::new();
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once('{') {
        if head.contains('}') {
            return None;
        }
        let [n @ b'1'..=b'9', b'}', ..] = tail.as_bytes() else {
            return None;
        };
        parts.push(head);
        slots.push(usize::from(n - b'1'));
        rest = &tail[2..];
    }
    if rest.contains('}') {
        return None;
    }
    parts.push(rest);
    Some((parts, slots))
}

pub(super) fn validate(entry: &DictionaryEntry, path: &str) -> Result<(), Error> {
    let err = |field: &str| {
        let field = format!("{path}.{field}");
        Error::new(ErrorCode::InvalidContext, tr().dict_bad_pattern(&field)).at(&field)
    };
    let (parts, slots) = fields(&entry.key).ok_or_else(|| err("key"))?;
    if slots.is_empty()
        || !slots.iter().copied().eq(0..slots.len())
        || !parts[0].starts_with(|c| letter(c) || digit(c).is_some())
        || !parts.iter().any(|s| s.contains(letter))
        || parts.iter().any(|s| {
            !s.chars()
                .all(|c| letter(c) || digit(c).is_some() || separator(c))
        })
        || parts
            .iter()
            .skip(1)
            .any(|s| s.starts_with(|c| digit(c).is_some()))
        || parts.last().unwrap().ends_with(separator)
    {
        return Err(err("key"));
    }
    for (name, reading) in [("ru", &entry.ru), ("en", &entry.en), ("zh", &entry.zh)] {
        let (_, mut output) = fields(reading).ok_or_else(|| err(name))?;
        output.sort_unstable();
        if output != slots {
            return Err(err(name));
        }
    }
    Ok(())
}

pub(super) struct Pattern {
    pub(super) specificity: usize,
    entry: DictionaryEntry,
    parts: Vec<String>,
}

impl Pattern {
    pub(super) fn new(key: &str, entry: &DictionaryEntry) -> Self {
        let (prefixes, _) = fields(key).expect("validated pattern");
        let parts: Vec<String> = prefixes.into_iter().map(str::to_owned).collect();
        Self {
            specificity: parts.iter().map(|s| s.chars().count()).sum(),
            entry: entry.clone(),
            parts,
        }
    }

    pub(super) fn capture<'a>(&self, s: &'a str) -> Option<Vec<&'a str>> {
        let mut tail = s.strip_prefix(&self.parts[0])?;
        let mut values = Vec::new();
        for suffix in &self.parts[1..] {
            let first = tail.chars().next()?;
            let len = if greek(first) {
                first.len_utf8()
            } else {
                let whole = tail.bytes().take_while(u8::is_ascii_digit).count();
                if whole == 0 {
                    return None;
                }
                let rest = &tail[whole..];
                if !suffix.starts_with(['.', ','])
                    && let Some(part) = rest.strip_prefix(['.', ','])
                    && part.starts_with(|c: char| c.is_ascii_digit())
                {
                    whole + 1 + part.bytes().take_while(u8::is_ascii_digit).count()
                } else {
                    whole
                }
            };
            values.push(&tail[..len]);
            tail = tail[len..].strip_prefix(suffix)?;
        }
        tail.is_empty().then_some(values)
    }

    pub(super) fn read(
        &self,
        job: &engine::Job,
        captures: Vec<&str>,
        digits: bool,
    ) -> engine::Res<String> {
        let (text, order) = fields(job.dictionary_reading(&self.entry)).expect("validated reading");
        let mut result = String::from(text[0]);
        for (i, &n) in order.iter().enumerate() {
            let field = captures[n];
            if let Some(name) = identifier::letter_name(job.lang, field.chars().next().unwrap()) {
                result.push_str(name);
            } else {
                result.push_str(&number_group(job.lang, field, digits)?);
            }
            result.push_str(text[i + 1]);
        }
        Ok(result)
    }
}
