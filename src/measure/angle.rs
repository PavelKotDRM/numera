//! Agreement shared by running text and mathematical expressions.
use super::{lexicon::CATALOG, *};
use words::Case;

pub(crate) fn relation(l: Locale, op: &str, variable: char, masculine: bool) -> String {
    let m = &l.pack().math;
    if l != Locale::Ru {
        return match op {
            "≈" => m.approx,
            "!=" => m.unequal,
            _ => m.equals,
        }
        .into();
    }
    let adjective = if masculine || matches!(variable.to_ascii_lowercase(), 'x'..='z') {
        "равен"
    } else if identifier::letter_name(l, variable).is_some_and(|s| s.ends_with('а')) {
        "равна"
    } else {
        "равно"
    };
    match op {
        "≈" => format!("приблизительно {adjective}"),
        "!=" => format!("не {adjective}"),
        _ => adjective.into(),
    }
}

pub(crate) fn degrees(l: Locale, n: &Number, dative: bool) -> Res<String> {
    let degree = CATALOG
        .named("°")
        .expect("degree is a built-in SI companion");
    if dative && l == Locale::Ru {
        return inflected(n, degree);
    }
    degree.speak(l, n)
}

pub(crate) fn is_angle(u: &Unit) -> bool {
    !u.custom
        && matches!(
            u.code.as_str(),
            "°" | "′" | "″" | "rad" | "sr" | "gon" | "°C" | "°F" | "°R" | "°Ré"
        )
}

pub(crate) fn inflected(n: &Number, u: &Unit) -> Res<String> {
    let number = decimal::speak(
        Locale::Ru,
        n,
        false,
        Gram {
            case: Case::Dat,
            gender: u.gender,
            ..Default::default()
        },
    )?;
    let one = ru::category(last_two(&n.whole).into()) == 0;
    let suffix = if !n.fraction.is_empty() {
        u.ru[3].clone()
    } else if n.is_zero() || n.whole.ends_with("000") {
        u.ru[2].clone()
    } else {
        match (u.code.as_str(), one) {
            ("′", true) => "угловой минуте".into(),
            ("′", false) => "угловым минутам".into(),
            ("″", true) => "угловой секунде".into(),
            ("″", false) => "угловым секундам".into(),
            _ => {
                let (head, tail) = u.ru[0].split_at(u.ru[0].find(' ').unwrap_or(u.ru[0].len()));
                format!("{head}{}{tail}", if one { "у" } else { "ам" })
            }
        }
    };
    Ok(format!("{number} {suffix}"))
}
