//! American clock readings. Minutes below ten take “oh” in ordinary
//! speech. The optional 24-hour form reads both two-digit fields.
use super::*;

fn twenty_four(n: u32) -> String {
    let v = words::small(Locale::En, n);
    if n < 10 { format!("zero {v}") } else { v }
}

pub(super) fn clock(t: &Time) -> Res<String> {
    let en = Locale::En;
    let mut result = if !t.period {
        let h = twenty_four(t.h);
        let m = if t.m == 0 {
            "hundred".to_string()
        } else {
            twenty_four(t.m)
        };
        format!("{h} {m}")
    } else if t.h.is_multiple_of(12) && t.m == 0 {
        if t.h == 0 {
            "midnight".into()
        } else {
            "noon".into()
        }
    } else {
        let h = words::small(en, t.hour12());
        let m = match t.m {
            0 => String::new(),
            1..=9 => format!("oh {}", words::small(en, t.m)),
            _ => words::small(en, t.m),
        };
        en.join(&[&h, &m, period_name(en, t.h)?])
    };
    if let Some(sec) = t.s {
        result.push_str(" and ");
        result.push_str(&quantity(en, sec, 2)?);
    }
    Ok(result)
}

pub(super) fn read(body: &str) -> Res<Time> {
    let en = Locale::En;
    let (main, s) = if let Some((main, extra)) = body.split_once(" and ") {
        let (s, end) = read_quantity(en, extra, 2)?;
        if !end.is_empty() {
            return Err(clock_error());
        }
        (main, Some(s))
    } else {
        (body, None)
    };
    let time = |h, m, period| Time {
        h,
        m,
        s,
        period,
        zone: None,
    };
    match main {
        "noon" => return Ok(time(12, 0, true)),
        "midnight" => return Ok(time(0, 0, true)),
        _ => {}
    }
    if let Some((main, period @ ("am" | "pm"))) = main.rsplit_once(' ') {
        let (head, minutes) = main.split_once(' ').unwrap_or((main, ""));
        let m = if minutes.is_empty() {
            0
        } else {
            words::parse_small(en, minutes.strip_prefix("oh ").unwrap_or(minutes))?
        };
        return Ok(time(
            hour(words::parse_small(en, head)?, Some(period == "pm"))?,
            m,
            true,
        ));
    }
    // Normalization spells “twenty-one” with a space. Try the longest
    // valid hour first so that the minute field remains intact.
    for h in (0..24).rev() {
        let prefix = words::normalize(en, &twenty_four(h));
        if let Some(minutes) = main.strip_prefix(&prefix).and_then(|v| v.strip_prefix(' ')) {
            let m = if minutes == "hundred" {
                0
            } else {
                words::parse_small(en, minutes)?
            };
            return Ok(time(h, m, false));
        }
    }
    Err(clock_error())
}
