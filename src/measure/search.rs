//! Lookup is forgiving about case, unlike conversion. Always rank the exact
//! symbol first (a search for mA must put milliamperes ahead of megaamperes).
use super::{Locale, UnitInfo, lexicon::CATALOG, units};
use crate::{Error, limits};
use std::sync::LazyLock;

fn fold(s: &str) -> String {
    s.to_lowercase().replace('ё', "е").replace('µ', "μ")
}

struct Terms {
    names: [String; 3],
    aliases: Vec<String>,
}

static TERMS: LazyLock<Vec<Terms>> = LazyLock::new(|| {
    CATALOG
        .entries
        .iter()
        .map(|e| Terms {
            names: [&e.unit.ru[0], &e.unit.en[0], &e.unit.zh].map(|s| fold(s)),
            aliases: std::iter::once(&e.unit.code)
                .chain(&e.aliases)
                .chain(&e.context_aliases)
                .map(|s| fold(s))
                .collect(),
        })
        .collect()
});

/// Find units by a symbol, an OKEI code or a name in any of the three
/// installed languages. The output locale is independent of the query.
pub fn search_units(locale: Locale, query: &str) -> Vec<UnitInfo> {
    let s = query.trim();
    if s.is_empty() {
        return units(locale).collect();
    }
    let key = fold(s);
    let mut groups: [Vec<UnitInfo>; 6] = std::array::from_fn(|_| Vec::new());
    for (unit, terms) in units(locale).zip(TERMS.iter()) {
        let rank = if unit.code == s
            || unit.okei.iter().any(|id| id == s)
            || unit.aliases.iter().any(|alias| alias == s)
        {
            0
        } else if terms.names.contains(&key) || terms.aliases.contains(&key) {
            1
        } else if unit.code.starts_with(s) || unit.aliases.iter().any(|v| v.starts_with(s)) {
            2
        } else if terms
            .names
            .iter()
            .chain(&terms.aliases)
            .any(|v| v.starts_with(&key))
        {
            3
        } else if terms.names.iter().any(|v| v.contains(&key)) {
            4
        } else if terms.aliases.iter().any(|v| v.contains(&key)) {
            5
        } else {
            continue;
        };
        groups[rank].push(unit);
    }
    groups.into_iter().flatten().collect()
}

/// Return one bounded page for CLI and HTTP consumers. A missing next offset
/// indicates the last page. Offsets refer to entries, not byte positions.
pub fn unit_page(locale: Locale, query: &str, offset: usize) -> Result<serde_json::Value, Error> {
    const PAGE: usize = 64;
    if query.len() > limits::FIELD_BYTES {
        return Err(Error::limit("context_bytes"));
    }
    let results = search_units(locale, query);
    let end = offset.saturating_add(PAGE).min(results.len());
    let page = serde_json::json!({
        "locale":locale,
        "total":results.len(),
        "offset":offset,
        "next": (end < results.len()).then_some(end),
        "items": &results[offset.min(end)..end]
    });
    limits::check_response(&page)?;
    Ok(page)
}
