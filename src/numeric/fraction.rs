use super::*;

struct Fraction {
    sign: &'static str,
    whole: Option<String>,
    numerator: String,
    denominator: u32,
}

fn denom(s: &str) -> Res<u32> {
    let n = unsigned(s)?
        .parse::<u32>()
        .map_err(|_| Fault::limit("denominator"))?;
    match n {
        0 => Err(Fault::undefined(crate::tr().zero_denominator())),
        2..=limits::DENOMINATOR => Ok(n),
        _ => Err(Fault::limit("denominator")),
    }
}

fn from_digits(s: &str, mixed: bool, l: Locale) -> Res<Fraction> {
    let (sign, body) = split_sign(s);
    if let Some(c) = body.chars().last()
        && let Some((n, d)) = crate::expression::vulgar_fraction(c)
    {
        let w = body[..body.len() - c.len_utf8()].trim_end();
        if mixed == w.is_empty() {
            return Err(Fault::format(crate::tr().fraction_example()));
        }
        let sep = if mixed { " " } else { "" };
        return from_digits(&format!("{sign}{w}{sep}{n}/{d}"), mixed, l);
    }
    let (w, f) = if mixed {
        let (w, f) = body
            .rsplit_once(' ')
            .ok_or_else(|| Fault::format(crate::tr().mixed_example()))?;
        let n = Number::parse(w, l, Mode::Source, true)?;
        if !n.sign.is_empty() {
            return Err(Fault::format(crate::tr().mixed_sign()));
        }
        (Some(n.whole), f)
    } else {
        (None, body)
    };
    let (n, d) = f
        .split_once('/')
        .ok_or_else(|| Fault::format(crate::tr().fraction_example()))?;
    Ok(Fraction {
        sign,
        whole: w,
        numerator: unsigned(n)?.into(),
        denominator: denom(d)?,
    })
}

fn denom_name(l: Locale, num: &str, d: u32, alternate: bool) -> Res<String> {
    if l == Locale::Ru {
        let singular = ru::category(last_two(num) as u128) == 0;
        let g = if singular {
            Gram::fem()
        } else {
            Gram {
                plural: true,
                ..Gram::genitive()
            }
        };
        return words::ordinal(l, u128::from(d), g);
    }
    let one = unpad(num) == "1";
    if d == 2 {
        return Ok(if one { "half" } else { "halves" }.into());
    }
    let mut name = if d == 4 && !alternate {
        "quarter".into()
    } else if d == 100 {
        "hundredth".into()
    } else {
        words::ordinal(l, u128::from(d), Gram::default())?
    };
    if !one {
        name.push('s');
    }
    Ok(name)
}

fn speak_parts(l: Locale, num: &str, d: u32, alternate: bool) -> Res<String> {
    if l == Locale::Zh {
        return Ok(format!(
            "{}分之{}",
            words::small(l, d),
            words::plain(l, num)?
        ));
    }
    if alternate && num == "1" && d == 2 {
        return Ok(l.regional()?.half.into());
    }
    if alternate && l == Locale::Ru && num == "1" && d == 4 {
        return Ok("четверть".into());
    }
    Ok(format!(
        "{} {}",
        words::card(l, num, Gram::fem())?,
        denom_name(l, num, d, alternate)?
    ))
}

fn read_parts(l: Locale, s: &str) -> Res<Vec<(String, u32)>> {
    if l == Locale::Zh {
        let (d, n) = s
            .split_once("分之")
            .ok_or_else(|| Fault::format(crate::tr().fraction_particle()))?;
        return Ok(vec![(
            words::parse_card(l, n, None)?,
            denom(&words::parse_card(l, d, None)?)?,
        )]);
    }
    if s == l.regional()?.half {
        return Ok(vec![("1".into(), 2)]);
    }
    if s == l.regional()?.quarter {
        return Ok(vec![("1".into(), 4)]);
    }
    let mut matches = Vec::new();
    // A three-digit ordinal denominator occupies at most four words.
    for (pos, _) in s.rmatch_indices(' ').take(4) {
        let name = &s[pos + 1..];
        let Ok(n) = words::parse_card(l, &s[..pos], Some(Gram::fem())) else {
            continue;
        };
        let d = if l == Locale::En && matches!(name, "half" | "halves") {
            2
        } else if l == Locale::En && matches!(name, "quarter" | "quarters") {
            4
        } else if l == Locale::En && matches!(name, "hundredth" | "hundredths") {
            100
        } else {
            let name = if l == Locale::En {
                name.strip_suffix('s').unwrap_or(name)
            } else {
                name
            };
            let Ok(d) = words::parse_ordinal(l, name, None) else {
                continue;
            };
            if !(2..=u128::from(limits::DENOMINATOR)).contains(&d) {
                continue;
            }
            d as u32
        };
        if [false, true]
            .into_iter()
            .any(|a| speak_parts(l, &n, d, a).is_ok_and(|t| words::normalize(l, &t) == s))
        {
            matches.push((n, d));
        }
    }
    Ok(matches)
}

fn connector(l: Locale, w: &str) -> Res<&'static str> {
    Ok(
        if l == Locale::Ru && ru::category(last_two(w) as u128) == 0 {
            " целая "
        } else {
            l.regional()?.mixed
        },
    )
}

/// A standalone computed fraction can use the language's short reading if
/// the same grammar identifies both parts unambiguously.
pub(crate) fn short_reading(
    l: Locale,
    n: &str,
    denominator: &str,
    negative: bool,
) -> Option<String> {
    let d = denom(denominator).ok()?;
    if n.parse::<u32>().ok()? >= d {
        return None;
    }
    let body = speak_parts(l, n, d, false).ok()?;
    let sign = if negative { "-" } else { "" };
    let text = l.join(&[words::sign(l, sign), &body]);
    let (s, num, den) = read_simple(l, &text)?;
    (s == sign && num == n && den == d).then_some(text)
}

pub(crate) fn read_simple(l: Locale, text: &str) -> Option<(&'static str, String, u32)> {
    // This is a fallback for short standalone expressions only. Compound
    // mathematical phrases use explicit fraction delimiters at every depth.
    if text.len() > 256 {
        return None;
    }
    let f = from_words(text, false, l, Mode::Source).ok()?;
    Some((f.sign, f.numerator, f.denominator))
}

fn from_words(text: &str, mixed: bool, l: Locale, mode: Mode) -> Res<Fraction> {
    let s = words::normalize(l, text);
    let (sign, body) = words::split_sign(l, &s);
    let (whole, part) = if mixed {
        let sep = if l == Locale::Ru && body.contains(" целая ") {
            " целая "
        } else {
            l.regional()?.mixed
        };
        let (a, b) = body
            .split_once(sep)
            .ok_or_else(|| Fault::format(crate::tr().missing_whole()))?;
        let w = words::parse_card(l, a, Some(Gram::fem()))?;
        if connector(l, &w)? != sep {
            return Err(Fault::format(crate::tr().invalid_whole()));
        }
        (Some(w), b)
    } else {
        (None, body)
    };
    let mut alternatives = read_parts(l, part)?
        .into_iter()
        .map(|(numerator, denominator)| Fraction {
            sign,
            whole: whole.clone(),
            numerator,
            denominator,
        })
        .filter(Fraction::valid)
        .collect::<Vec<_>>();
    match alternatives.len() {
        0 => Err(Fault::format(crate::tr().invalid_fraction())),
        1 => Ok(alternatives.remove(0)),
        _ => Err(Fault::ambiguous(
            crate::tr().ambiguous_fraction(),
            alternatives
                .into_iter()
                .map(|mut f| {
                    f.apply(mode);
                    Candidate::new(f.value(), crate::tr().denominator_candidate(f.denominator))
                })
                .collect(),
        )),
    }
}

impl Fraction {
    fn valid(&self) -> bool {
        self.whole.is_none()
            || unpad(&self.numerator)
                .parse::<u32>()
                .is_ok_and(|n| n > 0 && n < self.denominator)
    }

    fn apply(&mut self, mode: Mode) {
        if mode == Mode::Value {
            self.numerator = unpad(&self.numerator).into();
            self.whole = self.whole.as_deref().map(|w| unpad(w).into());
            if self.sign == "+" || self.numerator == "0" {
                self.sign = "";
            }
        }
    }

    fn value(&self) -> String {
        let whole = self
            .whole
            .as_ref()
            .map(|w| format!("{w} "))
            .unwrap_or_default();
        format!(
            "{}{whole}{}/{}",
            self.sign, self.numerator, self.denominator
        )
    }
}

pub(super) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let mixed = job.kind == Kind::MixedFraction;
    let mut f = if job.reverse {
        from_words(source, mixed, l, job.mode)?
    } else {
        from_digits(source, mixed, l)?
    };
    if !f.valid() {
        return Err(Fault::format(crate::tr().fraction_range()));
    }
    f.apply(job.mode);
    let value = f.value();
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let whole = if let Some(w) = &f.whole {
        format!("{}{}", words::card(l, w, Gram::fem())?, connector(l, w)?)
    } else {
        String::new()
    };
    let read = |alternate| -> Res<String> {
        let part = speak_parts(l, &f.numerator, f.denominator, alternate)?;
        Ok(l.join(&[words::sign(l, f.sign), &format!("{whole}{part}")]))
    };
    let mut a = Answer::new(value, read(false)?);
    if !mixed || l == Locale::En {
        a.alt(crate::tr().fraction_alternative(), read(true)?);
    }
    Ok(a)
}
