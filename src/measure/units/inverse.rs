//! Recover the canonical unit and the exact numeric prefix from a reading.
use super::*;
use std::{collections::HashMap, sync::LazyLock};

type Index = HashMap<String, Vec<usize>>;

fn readings(l: Locale) -> &'static Index {
    fn build(l: Locale) -> Index {
        let mut map = Index::new();
        for (i, e) in CATALOG.entries.iter().enumerate() {
            let mut names = e.unit.name().names(l).unwrap();
            if l == Locale::Ru {
                names.push(&e.unit.ru[4]);
                match e.unit.code.as_str() {
                    "person" => names.push("человеко"),
                    "t" => names.push("тонно"),
                    _ => (),
                }
            }
            for name in names {
                let v = map.entry(words::normalize(l, name)).or_default();
                if v.last() != Some(&i) {
                    v.push(i);
                }
            }
        }
        map
    }
    static RU: LazyLock<Index> = LazyLock::new(|| build(Locale::Ru));
    static EN: LazyLock<Index> = LazyLock::new(|| build(Locale::En));
    static ZH: LazyLock<Index> = LazyLock::new(|| build(Locale::Zh));
    match l {
        Locale::Ru => &RU,
        Locale::Zh => &ZH,
        _ => &EN,
    }
}

type Match = (Option<Number>, Unit);

fn suffixes<'a>(s: &'a str, index: &'a Index) -> impl Iterator<Item = (usize, &'a [usize])> {
    // Limit both hashing and the number of candidate noun boundaries,
    // independently of the length of the spoken numeric prefix.
    s.char_indices()
        .rev()
        .take(256)
        .filter_map(|(i, _)| index.get(&s[i..]).map(|ids| (i, ids.as_slice())))
}

// A fresh product or quotient need not have an entry. Join two known noun
// phrases and verify the whole reading with the ordinary agreement checker.
// No recursive grammar expansion or search over pairs of dictionary entries.
fn composed(l: Locale, s: &str, index: &Index, found: &mut Vec<Match>) {
    let joins: &[(&str, &str)] = match l {
        Locale::Ru => &[(" на ", "/"), (" в ", "/"), ("-", "·"), (" ", " ")],
        Locale::Zh => &[("每", "/"), ("", "·"), ("", " ")],
        _ => &[(" per ", "/"), ("-", "·"), (" ", " ")],
    };
    let known_number = !found.is_empty();
    for (end, tail) in suffixes(s, index) {
        for &(sep, op) in joins {
            let Some(left) = s[..end].strip_suffix(sep) else {
                continue;
            };
            for (i, head) in suffixes(left, index) {
                if l != Locale::Zh && i != 0 && !left[..i].ends_with(' ') {
                    continue;
                }
                for &a in head {
                    let a = &CATALOG.entries[a].unit;
                    // A multiplier may also be the last part of the
                    // cardinal ("one million"). Prefer an existing numeric
                    // parse and never treat 千 on its own as a physical factor.
                    if compound::multiplier(a) != (op == " ")
                        || op == " " && known_number
                        // 十 (ten) and 两 (two/liang) can finish a numeral.
                        // There is no product sign in Chinese speech.
                        || l==Locale::Zh && op=="·" && matches!(a.zh.as_str(),"十"|"两")
                    {
                        continue;
                    }
                    for &b in tail {
                        let b = &CATALOG.entries[b].unit;
                        let code = format!("{}{op}{}", a.code, b.code);
                        if let Some(unit) = CATALOG.resolve(&code)
                            && !found.iter().any(|(_, u)| u.code == unit.code)
                            && let Some(n) = unit.parse(l, s)
                        {
                            found.push((n, unit));
                            if found.len() > limits::VARIANTS {
                                return;
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn reverse(
    job: &Job,
    source: &str,
    choice: Option<&Unit>,
) -> Res<(Option<Number>, Unit)> {
    let l = job.lang;
    let s = words::normalize(l, source);
    if let Some(unit) = choice {
        if let Some(n) = unit.parse(l, &s) {
            return Ok((n, unit.clone()));
        }
        // Some Russian quantities are naturally expressed using дни.
        if !unit.custom
            && l == Locale::Ru
            && unit.code == "d"
            && let Some(Some(n)) = CATALOG.named("day").unwrap().parse(l, &s)
            && words::normalize(l, &unit.speak(l, &n)?) == s
        {
            return Ok((Some(n), unit.clone()));
        }
    }
    let index = readings(l);
    let mut found = Vec::new();
    for unit in job.dictionaries.units() {
        job.budget.check()?;
        if unit
            .name()
            .names(l)?
            .iter()
            .any(|label| s.ends_with(&words::normalize(l, label)))
            && let Some(n) = unit.parse(l, &s)
        {
            found.push((n, unit.clone()));
            if found.len() > limits::VARIANTS {
                return Err(Fault::limit("variants"));
            }
        }
    }
    let mut indices = Vec::new();
    for (i, ids) in suffixes(&s, index) {
        if l == Locale::Zh || i == 0 || s[..i].ends_with(' ') {
            indices.extend_from_slice(ids);
        }
    }
    if l == Locale::Zh {
        for code in ["%", "‰", "ppm", "ppb"] {
            if let Some(&i) = CATALOG.symbols.get(code) {
                indices.push(i);
            }
        }
    }
    indices.sort_unstable();
    indices.dedup();
    for index in indices {
        let unit = &CATALOG.entries[index].unit;
        if job.dictionaries.unit(&unit.code).is_none()
            && let Some(n) = unit.parse(l, &s)
        {
            found.push((n, unit.clone()));
        }
    }
    // Chinese has no written word boundary. Even if a suffix already
    // matched, 一千瓦每平方厘米 can mean 1 kW/cm² as well as 1000 W/cm².
    if choice.is_none() && (found.is_empty() || l == Locale::Zh) {
        composed(l, &s, index, &mut found);
    }
    if found.is_empty() {
        return Err(Fault::format(crate::tr().invalid_unit()));
    }
    if choice.is_some() {
        return Err(Fault::conflict("unit", crate::tr().unit_mismatch()));
    }
    if found.len() > 1 {
        return Err(Fault::ambiguous(
            crate::tr().ambiguous_unit(),
            found
                .iter()
                .map(|(n, u)| {
                    Candidate::new(value(n.as_ref(), u), crate::tr().unit_candidate(u.label(l)))
                        .with("unit", &u.code)
                })
                .collect(),
        ));
    }
    Ok(found.pop().unwrap())
}
