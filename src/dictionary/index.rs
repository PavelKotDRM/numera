//! Bound lookahead by the longest key with the same initial character.
//! Match against the original text so a replacement is never reparsed.
use super::*;
use std::collections::{BTreeMap, HashMap};

pub(super) fn normalize(c: char) -> char {
    match engine::normalize_char(c) {
        '‐' | '‑' | '‒' | '–' | '—' | '﹣' => '-',
        '⁄' => '/',
        '\u{a0}' | '\u{202f}' => ' ',
        c => c,
    }
}

pub(super) fn normalized(s: &str) -> String {
    s.chars().map(normalize).collect()
}

fn marking_char(c: char) -> char {
    crate::text::lex::digit(c).unwrap_or_else(|| normalize(c))
}

pub(super) fn entry_key(e: &DictionaryEntry) -> String {
    if matches!(e.kind, EntryKind::Pattern | EntryKind::Marking) {
        e.key.chars().map(marking_char).collect()
    } else {
        normalized(&e.key)
    }
}

fn word(c: char) -> bool {
    (c.is_alphanumeric() || c == '_' || matches!(c, '\u{0300}'..='\u{036f}'))
        && !matches!(c,'㐀'..='鿿' | '豈'..='﫿' | '\u{20000}'..='\u{323af}')
}

// Factory entries must never shadow ordinary abbreviations or units.
#[derive(Default)]
pub(super) struct Index {
    prose: Table,
    factory: Table,
    units: BTreeMap<String, Unit>,
    patterns: HashMap<char, Vec<super::pattern::Pattern>>,
}

#[derive(Default)]
struct Table {
    entries: HashMap<String, DictionaryEntry>,
    longest: HashMap<char, usize>,
}

impl Index {
    pub(super) fn new<'a>(active: impl Iterator<Item = &'a DictionaryEntry>) -> Self {
        let mut index = Self::default();
        let mut seen_patterns = HashSet::new();
        for entry in active {
            let key = entry_key(entry);
            let first = key.chars().next().expect("nonempty dictionary key");
            if entry.kind == EntryKind::Pattern {
                if seen_patterns.insert(key.clone()) {
                    index
                        .patterns
                        .entry(first)
                        .or_default()
                        .push(super::pattern::Pattern::new(&key, entry));
                }
                continue;
            }
            let table = if entry.kind == EntryKind::Marking {
                &mut index.factory
            } else {
                &mut index.prose
            };
            if table.entries.contains_key(&key) {
                continue;
            }
            let m = table.longest.entry(first).or_default();
            *m = (*m).max(key.len());
            if entry.kind == EntryKind::Unit {
                index.units.insert(key.clone(), entry.unit());
            }
            table.entries.insert(key, entry.clone());
        }
        for list in index.patterns.values_mut() {
            list.sort_by_key(|p| std::cmp::Reverse(p.specificity));
        }
        index
    }
}

impl Table {
    fn longest_match(
        &self,
        s: &str,
        canonical: fn(char) -> char,
        accept: impl Fn(&DictionaryEntry, char, &str) -> bool,
    ) -> Option<(&DictionaryEntry, usize)> {
        let &max = self.longest.get(&canonical(s.chars().next()?))?;
        let mut key = String::with_capacity(max);
        let mut best = None;
        for (i, c) in s.char_indices() {
            if matches!(c, '\r' | '\n') {
                break;
            }
            key.push(canonical(c));
            if key.len() > max {
                break;
            }
            let end = i + c.len_utf8();
            if let Some(entry) = self.entries.get(&key)
                && accept(entry, c, &s[end..])
            {
                best = Some((entry, end));
            }
            if key.len() == max {
                break;
            }
        }
        best
    }
}

impl DictionarySet {
    pub(crate) fn model(
        &self,
        job: &engine::Job,
        source: &str,
        digits: bool,
    ) -> engine::Res<Option<String>> {
        let Some(index) = self.0.as_ref() else {
            return Ok(None);
        };
        let Some(first) = source.chars().next().map(marking_char) else {
            return Ok(None);
        };
        let patterns = index.patterns.get(&first);
        let spaced =
            index.factory.longest.contains_key(&first) && source.contains(crate::text::lex::gap);
        if patterns.is_none() && !spaced {
            return Ok(None);
        }
        // Ignore printed gaps between fields, but never combine two
        // separate numeric groups into one different model number.
        let mut s = String::with_capacity(source.len());
        let mut space = false;
        for c in source.chars().map(marking_char) {
            if c == ' ' {
                space = true;
                continue;
            }
            if space && c.is_ascii_digit() && s.as_bytes().last().is_some_and(u8::is_ascii_digit) {
                return Ok(None);
            }
            s.push(c);
            space = false;
        }
        if spaced && let Some(entry) = index.factory.entries.get(&s) {
            return Ok(Some(job.dictionary_reading(entry).to_owned()));
        }
        for pattern in patterns.into_iter().flatten() {
            if let Some(fields) = pattern.capture(&s) {
                return pattern.read(job, fields, digits).map(Some);
            }
        }
        Ok(None)
    }

    pub(crate) fn exact(&self, s: &str) -> Option<&DictionaryEntry> {
        if s.len() > limits::FIELD_BYTES * 4 {
            return None;
        }
        let index = self.0.as_ref()?;
        let key: String = s.chars().map(marking_char).collect();
        index
            .factory
            .entries
            .get(&key)
            .or_else(|| index.prose.entries.get(&normalized(s)))
    }

    /// An exact marking may include spaces or punctuation outside the
    /// standard word grammar. Never take a prefix of a longer model.
    pub(crate) fn full_marking(&self, s: &str, span: usize) -> Option<(&DictionaryEntry, usize)> {
        let index = self.0.as_ref()?;
        let (entry, used) = index
            .factory
            .longest_match(s, marking_char, |_, last, rest| {
                s.len() - rest.len() >= span && (!word(last) || !rest.starts_with(word))
            })?;
        Some((entry, stop(s, used)))
    }

    /// The caller handles punctuation between fields. Never split one
    /// uninterrupted run of letters or consume only half a numeric index.
    pub(crate) fn marking(&self, s: &str) -> Option<(&DictionaryEntry, usize)> {
        self.0
            .as_ref()?
            .factory
            .longest_match(s, marking_char, |_, last, rest| {
                rest.chars().next().is_none_or(|next| {
                    !(last.is_alphabetic()
                        && next.is_alphabetic()
                        && crate::identifier::letter_name(Locale::En, normalize(next)).is_none())
                        && !(last.is_numeric() && next.is_numeric())
                })
            })
    }

    pub(crate) fn prose(&self, before: &str, s: &str) -> Option<(&DictionaryEntry, usize)> {
        let index = self.0.as_ref()?;
        if before.ends_with(word) && s.starts_with(word) {
            return None;
        }
        let (entry, used) = index.prose.longest_match(s, normalize, |e, c, rest| {
            if word(c) && rest.starts_with(word) {
                return false;
            }
            // Don't erase part of a longer technical designation.
            !(e.key.contains(char::is_numeric)
                && rest
                    .strip_prefix(|v| normalize(v) == '-')
                    .is_some_and(|t| t.starts_with(word)))
        })?;
        Some((entry, stop(s, used)))
    }

    pub(crate) fn unit(&self, s: &str) -> Option<&Unit> {
        self.0.as_ref()?.units.get(&normalized(s))
    }

    pub(crate) fn units(&self) -> impl Iterator<Item = &Unit> {
        self.0.iter().flat_map(|i| i.units.values())
    }

    pub(crate) fn unit_in_text(&self, tail: &str) -> Option<(&Unit, usize)> {
        let index = self.0.as_ref()?;
        if index.units.is_empty() {
            return None;
        }
        let s = tail.trim_start_matches([' ', '\u{a0}', '\u{202f}', '\t']);
        let (e, used) = index.prose.longest_match(s, normalize, |e, c, rest| {
            e.kind == EntryKind::Unit && (!word(c) || !rest.starts_with(word))
        })?;
        Some((self.unit(&e.key)?, tail.len() - s.len() + stop(s, used)))
    }
}

// A final period may also be the only sentence delimiter.
fn stop(s: &str, end: usize) -> usize {
    if end > 1 && s[..end].ends_with('.') && crate::text::sentence_stop(&s[end..]) {
        return end - 1;
    }
    end
}
