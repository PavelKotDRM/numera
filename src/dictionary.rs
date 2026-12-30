//! User-supplied readings are data. They are never evaluated as formulas,
//! regular expressions, filenames or further dictionary lookups.
use crate::{
    Error, ErrorCode, Locale, Outcome, Request, engine, limits, measure::Unit, tr, words::Gender,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Read, sync::Arc};

mod index;
mod pattern;
use index::Index;

/// A term matches an entire word, phrase or model. A marking can also
/// match fields of model numbers. A unit can agree with a numeric prefix.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    #[default]
    Term,
    Marking,
    Pattern,
    Unit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnitGender {
    #[default]
    Masculine,
    Feminine,
    Neuter,
}

/// Optional count forms. Missing forms use the base reading, except that
/// the decimal form first falls back to the form used with two.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct UnitForms {
    pub gender: UnitGender,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[schemars(length(max = 512))]
    pub ru_few: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[schemars(length(max = 512))]
    pub ru_many: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[schemars(length(max = 512))]
    pub ru_decimal: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[schemars(length(max = 512))]
    pub ru_accusative: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[schemars(length(max = 512))]
    pub en_plural: String,
}

/// A case-sensitive spelling and its three literal readings.
#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DictionaryEntry {
    #[schemars(length(min = 1, max = 128))]
    pub key: String,
    #[serde(default)]
    pub kind: EntryKind,
    #[schemars(length(min = 1, max = 512))]
    pub ru: String,
    #[schemars(length(min = 1, max = 512))]
    pub en: String,
    #[schemars(length(min = 1, max = 512))]
    pub zh: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forms: Option<UnitForms>,
}

impl DictionaryEntry {
    pub fn new(key: &str, kind: EntryKind, ru: &str, en: &str, zh: &str) -> Self {
        Self {
            key: key.into(),
            kind,
            ru: ru.into(),
            en: en.into(),
            zh: zh.into(),
            forms: None,
        }
    }

    pub fn reading(&self, locale: Locale) -> &str {
        match locale {
            Locale::Ru => &self.ru,
            Locale::Zh => &self.zh,
            _ => &self.en,
        }
    }

    fn unit(&self) -> Unit {
        let f = self.forms.clone().unwrap_or_default();
        let fallback = |s: &str, base: &str| {
            if s.is_empty() {
                base.to_owned()
            } else {
                s.to_owned()
            }
        };
        let few = fallback(&f.ru_few, &self.ru);
        let decimal = fallback(&f.ru_decimal, &few);
        Unit {
            code: self.key.clone(),
            ru: [
                self.ru.clone(),
                few,
                fallback(&f.ru_many, &self.ru),
                decimal,
                fallback(&f.ru_accusative, &self.ru),
            ],
            gender: match f.gender {
                UnitGender::Masculine => Gender::M,
                UnitGender::Feminine => Gender::F,
                UnitGender::Neuter => Gender::N,
            },
            en: [self.en.clone(), fallback(&f.en_plural, &self.en)],
            zh: self.zh.clone(),
            time: false,
            length: false,
            custom: true,
        }
    }

    fn validate(&self, path: &str) -> Result<(), Error> {
        field(&self.key, &format!("{path}.key"), limits::FIELD_BYTES)?;
        for (key, s) in [("ru", &self.ru), ("en", &self.en), ("zh", &self.zh)] {
            field(s, &format!("{path}.{key}"), limits::READING_BYTES)?;
        }
        if self.kind == EntryKind::Pattern {
            pattern::validate(self, path)?;
        }
        if let Some(f) = &self.forms {
            if self.kind != EntryKind::Unit {
                return Err(Error::new(ErrorCode::InvalidContext, tr().dict_unit_only())
                    .at(&format!("{path}.forms")));
            }
            for (key, s) in [
                ("ru_few", &f.ru_few),
                ("ru_many", &f.ru_many),
                ("ru_decimal", &f.ru_decimal),
                ("ru_accusative", &f.ru_accusative),
                ("en_plural", &f.en_plural),
            ] {
                if !s.is_empty() {
                    field(s, &format!("{path}.forms.{key}"), limits::READING_BYTES)?;
                }
            }
        }
        Ok(())
    }
}

fn enabled() -> bool {
    true
}

/// Dictionaries are ordered. For equivalent spellings the first enabled
/// dictionary wins, even if the spelling also exists in the built-in catalog.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UserDictionary {
    #[schemars(length(min = 1, max = 128))]
    pub name: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[schemars(length(max = 4096))]
    pub entries: Vec<DictionaryEntry>,
}

impl UserDictionary {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            enabled: true,
            entries: Vec::new(),
        }
    }
}

fn field(text: &str, path: &str, limit: usize) -> Result<(), Error> {
    if text.len() > limit {
        return Err(
            Error::new(ErrorCode::LimitExceeded, tr().dict_field_limit(path, limit)).at(path),
        );
    }
    if text.trim().is_empty()
        || text != text.trim()
        || text.chars().any(|c| {
            c.is_control()
                || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
    {
        return Err(Error::new(ErrorCode::InvalidContext, tr().dict_field_error(path)).at(path));
    }
    Ok(())
}

fn validate(list: &[UserDictionary]) -> Result<(), Error> {
    if list.len() > limits::DICTIONARIES {
        return Err(Error::limit("dictionaries"));
    }
    let mut names = HashSet::new();
    let mut count = 0;
    for (i, d) in list.iter().enumerate() {
        let path = format!("dictionaries[{i}]");
        field(&d.name, &format!("{path}.name"), limits::FIELD_BYTES)?;
        if !names.insert(d.name.to_lowercase()) {
            return Err(
                Error::new(ErrorCode::Conflict, tr().dict_duplicate_name(&d.name))
                    .at(&format!("{path}.name")),
            );
        }
        count += d.entries.len();
        if count > limits::DICTIONARY_ENTRIES {
            return Err(Error::limit("dictionary_entries"));
        }
        let mut keys = HashSet::new();
        for (j, e) in d.entries.iter().enumerate() {
            let item = format!("{path}.entries[{j}]");
            e.validate(&item)?;
            if !keys.insert(index::entry_key(e)) {
                return Err(Error::new(
                    ErrorCode::Conflict,
                    tr().dict_duplicate_key(&d.name, &e.key),
                )
                .at(&format!("{item}.key")));
            }
        }
    }
    Ok(())
}

/// Decode a JSON list, or one dictionary for import. UTF-8 BOM is accepted.
pub fn parse_dictionaries(bytes: &[u8]) -> Result<Vec<UserDictionary>, Error> {
    if bytes.len() > limits::DICTIONARY_BYTES {
        return Err(Error::limit("dictionary_bytes"));
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let list = if bytes.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'{') {
        vec![serde_json::from_slice(bytes).map_err(|e| crate::api::json_error(&e))?]
    } else {
        serde_json::from_slice(bytes).map_err(|e| crate::api::json_error(&e))?
    };
    validate(&list)?;
    Ok(list)
}

/// Load from an explicit reader, not from a path supplied in a request.
pub fn read_dictionaries(reader: impl Read) -> Result<Vec<UserDictionary>, Error> {
    let mut bytes = Vec::new();
    reader
        .take(limits::DICTIONARY_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| Error::new(ErrorCode::InvalidFormat, tr().io_error(e)))?;
    parse_dictionaries(&bytes)
}

/// A reusable immutable index for local applications and batch jobs. Clones
/// share the index. The default empty set does not allocate.
#[derive(Clone, Default)]
pub struct DictionarySet(Option<Arc<Index>>);

impl DictionarySet {
    pub fn compile(list: &[UserDictionary]) -> Result<Self, Error> {
        validate(list)?;
        let mut active = list
            .iter()
            .filter(|d| d.enabled)
            .flat_map(|d| &d.entries)
            .peekable();
        if active.peek().is_none() {
            return Ok(Self::default());
        }
        Ok(Self(Some(Arc::new(Index::new(active)))))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    /// Convert with this set unless a request contains its own dictionaries.
    /// No state is shared with the global converter or HTTP service.
    pub fn convert(&self, request: &Request) -> Result<Outcome, Error> {
        request
            .ui_language
            .unwrap_or_else(tr)
            .with_current(|| engine::convert(request, self))
    }
}
