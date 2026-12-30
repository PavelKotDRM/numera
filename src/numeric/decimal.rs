use super::*;

const POWERS: [&str; 9] = [
    "десят",
    "сот",
    "тысячн",
    "десятитысячн",
    "стотысячн",
    "миллионн",
    "десятимиллионн",
    "стомиллионн",
    "миллиардн",
];

pub(crate) fn point(l: Locale, sep: Option<char>) -> &'static str {
    let n = &l.pack().numbers;
    if sep == Some(',') {
        n.comma.unwrap_or(n.point)
    } else {
        n.point
    }
}

fn ending(n: &str) -> bool {
    n.ends_with('1') && !n.ends_with("11")
}

pub(crate) fn speak(l: Locale, n: &Number, by_digit: bool, g: Gram) -> Res<String> {
    let sign = words::sign(l, n.sign);
    let fractions = l == Locale::Ru && !by_digit && (1..=POWERS.len()).contains(&n.fraction.len());
    let whole = if by_digit {
        words::digits(l, &n.whole, false)?
    } else if fractions {
        words::card(l, &n.whole, Gram::fem())?
    } else {
        words::card(l, &n.whole, g)?
    };
    if n.fraction.is_empty() {
        return Ok(l.join(&[sign, &whole]));
    }
    if fractions {
        let w = if ending(&n.whole) {
            "целая"
        } else {
            "целых"
        };
        let f = words::card(l, unpad(&n.fraction), Gram::fem())?;
        let e = if ending(&n.fraction) { "ая" } else { "ых" };
        let name = format!("{}{e}", POWERS[n.fraction.len() - 1]);
        Ok(l.join(&[sign, &whole, w, &f, &name]))
    } else {
        Ok(l.join(&[
            sign,
            &whole,
            point(l, n.sep),
            &words::digits(l, &n.fraction, false)?,
        ]))
    }
}

pub(crate) fn read(l: Locale, text: &str, mode: Mode, by_digit: bool) -> Res<Number> {
    let (sign, s) = words::split_sign(l, text);
    if l == Locale::Ru && !by_digit {
        for token in [" целая ", " целых "] {
            if let Some((a, b)) = s.split_once(token) {
                let whole = words::parse_card(l, a, Some(Gram::fem()))?;
                let (t, name) = b
                    .rsplit_once(' ')
                    .ok_or_else(|| Fault::format(crate::tr().decimal_scale_missing()))?;
                let f = words::parse_card(l, t, Some(Gram::fem()))?;
                let stem = name
                    .strip_suffix("ая")
                    .or_else(|| name.strip_suffix("ых"))
                    .ok_or_else(|| Fault::format(crate::tr().decimal_scale()))?;
                let places = POWERS
                    .iter()
                    .position(|&item| item == stem)
                    .ok_or_else(|| Fault::format(crate::tr().decimal_scale_unknown()))?
                    + 1;
                if f.len() > places {
                    return Err(Fault::format(crate::tr().decimal_precision()));
                }
                let mut n = Number::parse(
                    &format!("{sign}{whole}.{f:0>places$}"),
                    l,
                    Mode::Source,
                    false,
                )?;
                if words::normalize(l, &speak(l, &n, false, Gram::default())?) != text {
                    return Err(Fault::format(crate::tr().decimal_agreement()));
                }
                n.apply(mode);
                return Ok(n);
            }
        }
    }
    for sep in ['.', ','] {
        if sep == ',' && l.pack().numbers.comma.is_none() {
            break;
        }
        let token = point(l, Some(sep));
        let space = l.pack().numbers.space;
        let token = format!("{space}{token}{space}");
        if let Some((whole, tail)) = s.split_once(&token) {
            let whole = if by_digit {
                words::parse_digits(l, whole, false)?
            } else {
                words::parse_card(l, whole, Some(Gram::default()))?
            };
            let f = words::parse_digits(l, tail, false)?;
            return Number::parse(&format!("{sign}{whole}{sep}{f}"), l, mode, false);
        }
    }
    let whole = if by_digit {
        words::parse_digits(l, s, false)?
    } else {
        words::parse_card(l, s, Some(Gram::default()))?
    };
    Number::parse(&format!("{sign}{whole}"), l, mode, true)
}

pub(crate) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let digits = job.form == Form::Digits;
    let mut n = if job.reverse {
        // Check the lexical class before value mode removes a zero fractional part.
        read(l, &words::normalize(l, source), Mode::Source, digits)?
    } else {
        Number::parse(source, l, job.mode, job.kind == Kind::Integer)?
    };
    if job.kind == Kind::Integer && !n.fraction.is_empty() {
        return Err(Fault::format(crate::tr().expected_integer()));
    }
    if job.reverse {
        n.apply(job.mode);
    }
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(n.canonical()));
    }
    let mut a = Answer::new(n.canonical(), speak(l, &n, digits, Gram::default())?);
    if l == Locale::Ru && !n.fraction.is_empty() && !digits && n.fraction.len() <= 9 {
        let head = words::plain(l, &n.whole)?;
        a.alt(
            crate::tr().decimal_alternative(),
            l.join(&[
                words::sign(l, n.sign),
                &head,
                point(l, n.sep),
                &words::digits(l, &n.fraction, false)?,
            ]),
        );
    }
    Ok(a)
}

fn percent_word(n: &Number) -> &'static str {
    if !n.fraction.is_empty() {
        "процента"
    } else {
        ["процент", "процента", "процентов"][ru::category(last_two(&n.whole) as u128)]
    }
}

pub(crate) fn percent(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let mut n = if job.reverse {
        let text = words::normalize(l, source);
        let (body, suffix) = match l.regional()?.family {
            Family::Russian | Family::American => text
                .rsplit_once(' ')
                .ok_or_else(|| Fault::format(crate::tr().missing_percent()))?,
            Family::Chinese => {
                let (sg, body) = words::split_sign(l, &text);
                let body = body
                    .strip_prefix("百分之")
                    .ok_or_else(|| Fault::format(crate::tr().percent_prefix()))?;
                let n = read(l, body, Mode::Source, false)?;
                if !n.sign.is_empty() {
                    return Err(Fault::format(crate::tr().extra_sign()));
                }
                let mut number = n;
                number.sign = sg;
                number.apply(job.mode);
                return Ok(Answer::value(format!("{}%", number.canonical())));
            }
        };
        let mut n = read(l, body, Mode::Source, false)?;
        if suffix
            != if l == Locale::Ru {
                percent_word(&n)
            } else {
                "percent"
            }
        {
            return Err(Fault::format(crate::tr().percent_agreement()));
        }
        n.apply(job.mode);
        n
    } else {
        let value = source
            .strip_suffix('%')
            .ok_or_else(|| Fault::format(crate::tr().percent_symbol()))?;
        Number::parse(value.trim_end(), l, job.mode, false)?
    };
    let value = format!("{}%", n.canonical());
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let text = if l == Locale::Zh {
        let sign = words::sign(l, n.sign);
        n.sign = "";
        format!("{sign}百分之{}", speak(l, &n, false, Gram::default())?)
    } else {
        format!(
            "{} {}",
            speak(l, &n, false, Gram::default())?,
            if l == Locale::Ru {
                percent_word(&n)
            } else {
                "percent"
            }
        )
    };
    Ok(Answer::new(value, text))
}
