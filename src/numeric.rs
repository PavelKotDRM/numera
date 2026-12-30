use crate::{
    engine::{Answer, Fault, Job, Res},
    number::{Number, split_sign, unpad, unsigned},
    words::{self, Case, Gram, ru},
    *,
};

pub(crate) mod decimal;
pub(crate) mod fraction;
mod rank;
mod science;

pub(crate) fn last_two(s: &str) -> u32 {
    s.bytes().rev().take(2).enumerate().fold(0, |acc, (i, b)| {
        acc + u32::from(b - b'0') * 10u32.pow(i as u32)
    })
}

pub(crate) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    use Kind::*;
    match job.kind {
        Integer if job.form == Form::Collective => collective(job, source),
        Integer if job.form == Form::Words => integer(job, source),
        Integer | Decimal => decimal::convert(job, source),
        Ordinal => rank::convert(job, source),
        Fraction | MixedFraction => fraction::convert(job, source),
        Percent => decimal::percent(job, source),
        Ratio => ratio(job, source),
        Power | Scientific => science::convert(job, source),
        Code => code(job, source),
        _ => Err(Fault::unsupported(crate::tr().unknown_numeric())),
    }
}

fn integer(job: &mut Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    if job.reverse {
        let text = words::normalize(l, source);
        let (sign, with_noun) = words::split_sign(l, &text);
        let body = agreement::strip(job, with_noun)?;
        let d = words::parse_card(l, body, None)?;
        if l == Locale::Ru && !job.ctx.is_empty() {
            let g = agreement::resolve(job, words::magnitude(l, &d)?)?;
            words::parse_card(l, body, Some(g))
                .map_err(|_| Fault::conflict("case", crate::tr().number_agreement()))?;
            agreement::check_suffix(job, with_noun, body)?;
        }
        let n = Number::parse(&format!("{sign}{d}"), l, job.mode, true)?;
        return Ok(Answer::value(n.canonical()));
    }
    let n = Number::parse(source, l, job.mode, true)?;
    let gram = agreement::resolve(job, words::magnitude(l, &n.whole)?)?;
    let say = |g| -> Res<String> {
        let core = words::card(l, &n.whole, g)?;
        Ok(l.join(&[words::sign(l, n.sign), &agreement::attach(job, &core)]))
    };
    let mut a = Answer::new(n.canonical(), say(gram)?);
    if l == Locale::En && a.text.contains('-') {
        let spaced = a.text.replace('-', " ");
        if job.style("spaced") {
            let original = std::mem::replace(&mut a.text, spaced);
            a.alt(crate::tr().hyphenated(), original);
        } else {
            a.alt(crate::tr().unhyphenated(), spaced);
        }
    }
    if l == Locale::Zh {
        let alt = say(Gram {
            liang: !gram.liang,
            ..gram
        })?;
        a.alt(if gram.liang { "二" } else { "两" }, alt);
    }
    Ok(a)
}

fn collective(job: &mut Job, s: &str) -> Res<Answer> {
    if job.reverse {
        let t = words::normalize(job.lang, s);
        let requested = if job.ctx.is_empty() {
            None
        } else {
            Some(agreement::resolve(job, 2)?)
        };
        for n in 2..=10 {
            if ru::grammars().any(|g| {
                requested.is_none_or(|x| x == g)
                    && ru::collective(n, g).is_some_and(|v| words::normalize(job.lang, &v) == t)
            }) {
                return Ok(Answer::value(n.to_string()));
            }
        }
        return Err(Fault::format(crate::tr().unknown_collective()));
    }
    let n = unsigned(s)?
        .parse::<usize>()
        .ok()
        .filter(|n| (2..=10).contains(n))
        .ok_or_else(|| Fault::limit("collective"))?;
    let g = agreement::resolve(job, n as u128)?;
    Ok(Answer::new(
        n.to_string(),
        ru::collective(n, g).ok_or_else(|| Fault::limit("collective"))?,
    ))
}

fn code(job: &Job, source: &str) -> Res<Answer> {
    if job.opt("purpose") == Some("phone") {
        return crate::phone::convert(job, source);
    }
    let l = job.lang;
    if job.reverse {
        let t = words::normalize(l, source);
        let (sg, body) = words::split_sign(l, &t);
        if sg == "-" {
            return Err(Fault::format(crate::tr().negative_code()));
        }
        return Ok(Answer::value(format!(
            "{sg}{}",
            words::parse_digits(l, body, false)?
        )));
    }
    let (sg, raw) = split_sign(source);
    if sg == "-" {
        return Err(Fault::format(crate::tr().negative_code()));
    }
    let mut value = String::new();
    for piece in raw.split([' ', '-']) {
        value.push_str(unsigned(piece)?);
    }
    let spoken = words::digits(l, &value, false)?;
    Ok(Answer::new(
        format!("{sg}{value}"),
        l.join(&[words::sign(l, sg), &spoken]),
    ))
}

pub(crate) fn ratio(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let sep = l.pack().math.ratio;
    let (a, b) = if job.reverse {
        let text = words::normalize(l, source);
        let (a, b) = text
            .split_once(sep)
            .ok_or_else(|| Fault::format(crate::tr().missing_ratio()))?;
        let read = |s: &str, c: Case| -> Res<Number> {
            let (sign, body) = words::split_sign(l, s);
            let d = words::parse_card(
                l,
                body,
                Some(Gram {
                    case: c,
                    ..Default::default()
                }),
            )?;
            Number::parse(&format!("{sign}{d}"), l, job.mode, true)
        };
        (read(a, Case::Nom)?, read(b, Case::Dat)?)
    } else {
        let (a, b) = source
            .split_once(':')
            .ok_or_else(|| Fault::format(crate::tr().ratio_example()))?;
        (
            Number::parse(a.trim(), l, job.mode, true)?,
            Number::parse(b.trim(), l, job.mode, true)?,
        )
    };
    if b.is_zero() {
        return Err(Fault::undefined(crate::tr().zero_ratio()));
    }
    let value = format!("{}:{}", a.canonical(), b.canonical());
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let left = decimal::speak(l, &a, false, Gram::default())?;
    let right = decimal::speak(
        l,
        &b,
        false,
        Gram {
            case: Case::Dat,
            ..Gram::default()
        },
    )?;
    Ok(Answer::new(value, format!("{left}{sep}{right}")))
}
