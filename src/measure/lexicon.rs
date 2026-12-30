//! The installed unit dictionary is built once. Numeric input uses an exact,
//! case-sensitive index. A unit need not be enumerated to participate in a
//! product or quotient, so context.unit is an editable expression.
use super::{Gender, Locale, Name};
use std::{collections::HashMap, sync::LazyLock};

pub(super) static CATALOG: LazyLock<Catalog> = LazyLock::new(Catalog::build);

/// One searchable entry. Names are given without a numeral. The aliases and
/// OKEI codes are independent of the requested output language.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct UnitInfo {
    pub code: &'static str,
    pub name: &'static str,
    pub aliases: &'static [String],
    /// Ambiguous spellings accepted when context.unit selects this entry.
    pub context_aliases: &'static [String],
    pub okei: &'static [String],
}

/// Enumerate installed symbols, generated prefixed units, OKEI entries and
/// common combinations. Further products and quotients are parsed on demand.
pub fn units(locale: Locale) -> impl ExactSizeIterator<Item = UnitInfo> {
    CATALOG.entries.iter().map(move |entry| UnitInfo {
        code: &entry.unit.code,
        name: entry.unit.label(locale),
        aliases: &entry.aliases,
        context_aliases: &entry.context_aliases,
        okei: &entry.okei,
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Unit {
    pub code: String,
    // Singular, 2–4, 5+, decimal (genitive singular), accusative singular.
    pub ru: [String; 5],
    pub gender: Gender,
    pub en: [String; 2],
    pub zh: String,
    pub time: bool,
    pub length: bool,
    pub custom: bool,
}

impl Unit {
    pub fn label(&self, l: Locale) -> &str {
        match l {
            Locale::Ru => &self.ru[0],
            Locale::Zh => &self.zh,
            _ => &self.en[0],
        }
    }

    pub(super) fn name(&self) -> Name<'_> {
        Name {
            ru: [&self.ru[0], &self.ru[1], &self.ru[2]],
            genitive: &self.ru[3],
            gender: self.gender,
            en: [&self.en[0], &self.en[1]],
            zh: &self.zh,
        }
    }

    fn from_row(row: &[&str]) -> Self {
        let has = |flag| row[3].split(',').any(|v| v == flag);
        Self {
            code: row[0].into(),
            gender: match row[4] {
                "f" => Gender::F,
                "n" => Gender::N,
                "m" => Gender::M,
                _ => unreachable!("invalid unit gender"),
            },
            ru: std::array::from_fn(|i| row[5 + i].into()),
            en: [row[10].into(), row[11].into()],
            zh: row[12].into(),
            time: has("time"),
            length: has("length"),
            custom: false,
        }
    }

    fn prefixed(&self, prefix: &[&str]) -> Self {
        let [intl, _, ru, en, zh, _] = prefix else {
            unreachable!()
        };
        let symbol = intl.split('|').next().unwrap();
        let mut unit = self.clone();
        unit.code.insert_str(0, symbol);
        for term in &mut unit.ru {
            term.insert_str(0, ru);
        }
        for term in &mut unit.en {
            let prefix = match unit.code.as_str() {
                "kΩ" => "kil",
                "MΩ" => "meg",
                _ => en,
            };
            term.insert_str(0, prefix);
        }
        unit.zh.insert_str(0, zh);
        unit
    }
}

pub(super) struct Entry {
    pub unit: Unit,
    pub aliases: Vec<String>,
    pub context_aliases: Vec<String>,
    pub okei: Vec<String>,
}

pub(super) struct Catalog {
    pub entries: Vec<Entry>,
    pub symbols: HashMap<String, usize>,
}

fn parts(s: &str) -> impl Iterator<Item = &str> {
    s.split('|').filter(|v| !v.is_empty())
}

fn rows(s: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    s.lines()
        .filter(|row| !row.is_empty() && !row.starts_with('#'))
        .map(|row| row.split('\t').collect())
}

impl Catalog {
    pub fn named(&self, symbol: &str) -> Option<&Unit> {
        self.symbols.get(symbol).map(|&i| &self.entries[i].unit)
    }

    fn add(&mut self, unit: Unit) -> usize {
        let index = self.entries.len();
        if let Some(&known) = self.symbols.get(&unit.code) {
            return known;
        }
        self.symbols.insert(unit.code.clone(), index);
        self.entries.push(Entry {
            unit,
            aliases: Vec::new(),
            context_aliases: Vec::new(),
            okei: Vec::new(),
        });
        index
    }

    fn alias(&mut self, index: usize, spelling: &str) {
        if spelling.is_empty() {
            return;
        }
        let entry = &mut self.entries[index];
        if let Some(&known) = self.symbols.get(spelling) {
            if known != index && !entry.context_aliases.iter().any(|a| a == spelling) {
                entry.context_aliases.push(spelling.to_owned());
            }
        } else {
            entry.aliases.push(spelling.to_owned());
            self.symbols.insert(spelling.to_owned(), index);
        }
    }

    pub fn accepts(&self, unit: &Unit, spelling: &str) -> bool {
        if unit.custom {
            return unit.code == spelling;
        }
        self.symbols.get(&unit.code).is_some_and(|&i| {
            self.symbols.get(spelling) == Some(&i)
                || self.entries[i]
                    .context_aliases
                    .iter()
                    .any(|a| a == spelling)
        })
    }

    fn prefixed(&mut self, row: &[&str], p: &[&str]) {
        let base = Unit::from_row(row);
        let unit = base.prefixed(p);
        if self.symbols.contains_key(&unit.code) {
            return;
        }
        let index = self.add(unit);
        let (intl, local) = (p[0], p[1]);
        for suffix in parts(row[2])
            .filter(|s| s.chars().count() == 1 && s.starts_with(|c| matches!(c, '一'..='鿿')))
        {
            self.alias(index, &format!("{}{suffix}", p[4]));
        }
        for prefix in parts(intl) {
            for suffix in std::iter::once(row[0]).chain(parts(row[2]).filter(|s| {
                matches!(
                    *s,
                    "l" | "Ω"
                        | "ohm"
                        | "Ohm"
                        | "b"
                        | "byte"
                        | "VAr"
                        | "Hz"
                        | "hz"
                        | "W·h"
                        | "V·A"
                        | "A·h"
                        | "W-h"
                        | "V-A"
                        | "A-h"
                )
            })) {
                self.alias(index, &format!("{prefix}{suffix}"));
            }
        }
        for prefix in parts(local) {
            for suffix in parts(row[1]).chain(parts(row[2]).filter(|s| {
                matches!(
                    *s,
                    "Вт·ч"
                        | "В·А"
                        | "А·ч"
                        | "Вт-ч"
                        | "В-А"
                        | "А-ч"
                        | "б"
                        | "Ом."
                        | "сек"
                        | "сек."
                        | "ом"
                        | "гц"
                        | "вт"
                )
            })) {
                self.alias(index, &format!("{prefix}{suffix}"));
            }
        }
        if p[5] == "-6" {
            for prefix in ["µ", "μ", "u"] {
                for suffix in parts(row[1]) {
                    self.alias(index, &format!("{prefix}{suffix}"));
                }
            }
            self.alias(index, &format!("мк{}", base.code));
        }
    }

    fn build() -> Self {
        let mut dict = Self {
            entries: Vec::new(),
            symbols: HashMap::new(),
        };
        let bases: Vec<_> = rows(include_str!("units.tsv")).collect();
        // Primary symbols beat optional alternative spellings.
        for row in &bases {
            assert_eq!(row.len(), 13, "invalid unit {}", row[0]);
            assert!(
                !dict.symbols.contains_key(row[0]),
                "duplicate unit {}",
                row[0]
            );
            dict.add(Unit::from_row(row));
        }
        // A conventional national symbol such as Тл (tesla) or град
        // (degree) takes precedence over a rare prefixed unit (teraliter
        // or hectoradian). The unambiguous international symbols still work.
        for (i, row) in bases.iter().enumerate() {
            for s in parts(row[1]).filter(|s| s.contains(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')))
            {
                dict.alias(i, s);
            }
        }
        let prefixes: Vec<_> = rows(include_str!("prefixes.tsv")).collect();
        for row in &bases {
            let flags = row[3].split(',').collect::<Vec<_>>();
            for p in &prefixes {
                let info = p[5].starts_with('b');
                if (!info && flags.contains(&"si"))
                    || (flags.contains(&"data")
                        && (info || p[5].parse::<i8>().is_ok_and(|v| v >= 3)))
                {
                    dict.prefixed(row, p);
                }
            }
        }
        for (i, row) in bases.iter().enumerate() {
            for alias in parts(row[1]).chain(parts(row[2])) {
                dict.alias(i, alias);
            }
        }
        // Keep the square/cubic forms and documented high-frequency
        // combinations searchable and readily reversible, too.
        for i in 0..dict.entries.len() {
            if dict.entries[i].unit.length {
                for degree in [2, 3] {
                    let unit = super::compound::power(&dict.entries[i].unit, degree).unwrap();
                    dict.add(unit);
                }
            }
        }
        for row in rows(include_str!("compounds.tsv")) {
            let code = row[0];
            let unit = dict
                .resolve(code)
                .unwrap_or_else(|| panic!("invalid compound {code}"));
            let i = dict.add(unit);
            for alias in parts(row.get(1).copied().unwrap_or("")) {
                dict.alias(i, alias);
            }
        }
        // A numeric identifier is explicit to avoid interpreting a quantity
        // such as "796" as the OKEI code for pieces. Register official
        // spellings after scientific symbols to preserve their usual meaning.
        for row in rows(include_str!("okei.tsv")) {
            let [id, code, aliases] = row.as_slice() else {
                unreachable!()
            };
            let unit = dict
                .resolve(code)
                .unwrap_or_else(|| panic!("invalid OKEI {id} -> {code}"));
            let i = dict.add(unit);
            dict.entries[i].okei.push((*id).into());
            for prefix in ["OKEI:", "ОКЕИ:", "ОКЕИ ", "OKEI "] {
                dict.alias(i, &format!("{prefix}{id}"));
            }
            for alias in parts(aliases) {
                if !alias.bytes().all(|v| v.is_ascii_digit()) {
                    dict.alias(i, alias);
                }
            }
        }
        for i in 0..dict.entries.len() {
            let zh = dict.entries[i].unit.zh.clone();
            dict.alias(i, &zh);
        }
        dict
    }
}
