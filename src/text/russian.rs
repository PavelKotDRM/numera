//! Local agreement for a quantity in Russian prose.
use super::*;
use words::{Case, Gram};

fn preceding_word(before: &str) -> String {
    before
        .split_whitespace()
        .next_back()
        .unwrap_or("")
        .to_lowercase()
}

// "в 2025 г." is a year, but "масса 2025 г" is a weight. Limit this
// interpretation to a four-digit date with a recognizable context.
pub(super) fn year(before: &str, n: &Number, tail: &str) -> Option<(String, usize)> {
    if n.whole.len() != 4
        || !n.fraction.is_empty()
        || !n.sign.is_empty()
        || !n.whole.starts_with(['1', '2'])
    {
        return None;
    }
    let name = tail.trim_start_matches([' ', '\u{a0}', '\u{202f}']);
    let after = name.strip_prefix("г.")?;
    if after.starts_with(char::is_alphanumeric) {
        return None;
    }
    let last = preceding_word(before);
    let (case, word) = match last.as_str() {
        "в" | "во" => (Case::Prep, "году"),
        "к" => (Case::Dat, "году"),
        "с" | "от" | "до" | "после" | "начала" | "конца" => {
            (Case::Gen, "года")
        }
        "за" | "на" | "по" | "" => (Case::Nom, "год"),
        _ => return None,
    };
    let ordinal = words::ordinal(
        Locale::Ru,
        n.whole.parse().ok()?,
        Gram {
            case,
            ..Default::default()
        },
    )
    .ok()?;
    let keep_stop = sentence_stop(after);
    Some((
        format!("{ordinal} {word}"),
        tail.len() - after.len() - usize::from(keep_stop),
    ))
}

fn genitive(before: &str) -> bool {
    matches!(
        preceding_word(before).as_str(),
        "от" | "до"
            | "около"
            | "более"
            | "больше"
            | "менее"
            | "меньше"
            | "свыше"
            | "порядка"
            | "достигает"
    )
}

fn inflected(n: &Number, u: &measure::Unit, case: Case) -> Res<String> {
    let g = Gram {
        gender: u.gender,
        case,
        ..Default::default()
    };
    decimal::speak(Locale::Ru, n, false, g)
}

pub(super) fn measured(before: &str, n: &Number, u: &measure::Unit) -> Res<String> {
    if measure::angle::is_angle(u)
        && matches!(
            preceding_word(before).as_str(),
            "равна" | "равен" | "равно" | "равны" | "к"
        )
    {
        return measure::angle::inflected(n, u);
    }
    let single = words::ru::category(crate::numeric::last_two(&n.whole).into()) == 0;
    let (case, ending) = if genitive(before) {
        (
            Case::Gen,
            if single || !n.fraction.is_empty() {
                3
            } else {
                2
            },
        )
    } else if single
        && n.fraction.is_empty()
        && matches!(
            preceding_word(before).as_str(),
            "через" | "за" | "на" | "спустя" | "каждую" | "составляет"
        )
    {
        (Case::Acc, 4)
    } else {
        return u.speak(Locale::Ru, n);
    };
    Ok(format!("{} {}", inflected(n, u, case)?, u.ru[ending]))
}

// In "от 1 до 3 с" both numerals share the gender of the final unit.
pub(super) fn lower_bound(job: &Job, before: &str, n: &Number, tail: &str) -> Res<Option<String>> {
    if !genitive(before) {
        return Ok(None);
    }
    let Some(rest) = tail
        .trim_start_matches(gap)
        .strip_prefix("до")
        .filter(|s| s.starts_with(gap))
    else {
        return Ok(None);
    };
    let rest = rest.trim_start_matches(gap);
    let Some((_, end)) = measure::number_prefix(Locale::Ru, rest, crate::Kind::Text)? else {
        return Ok(None);
    };
    let Some((u, _, _)) = unit_after(job, &rest[end..])? else {
        return Ok(None);
    };
    Ok(Some(inflected(n, &u, Case::Gen)?))
}
