use super::*;

fn exponent(s: &str, mode: Mode, l: Locale) -> Res<Number> {
    let n = Number::parse(s, l, mode, true)?;
    if unpad(&n.whole).len() > limits::EXPONENT_DIGITS {
        return Err(Fault::limit("exponent"));
    }
    Ok(n)
}

fn parse_power(s: &str, mode: Mode, l: Locale) -> Res<Number> {
    let tail = s
        .strip_prefix("10")
        .ok_or_else(|| Fault::format(crate::tr().power_expected()))?;
    if let Some(exp) = tail.strip_prefix('^') {
        return exponent(exp, mode, l);
    }
    let mut exp = String::new();
    for c in tail.chars() {
        exp.push(
            number::superscript(c)
                .ok_or_else(|| Fault::format(crate::tr().expected_superscript()))?,
        );
    }
    exponent(&exp, mode, l)
}

pub(super) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let scientific = job.kind == Kind::Scientific;
    let math = &l.pack().math;
    let base = math.power_of_ten;
    let end = math.power_end;
    let space = l.pack().numbers.space;
    let times = format!("{space}{}{space}", math.multiply);
    let (mantissa, exp) = if job.reverse {
        let text = words::normalize(l, source);
        let (mantissa, power) = if scientific {
            let (a, b) = text
                .split_once(&times)
                .ok_or_else(|| Fault::format(crate::tr().missing_factor()))?;
            (Some(decimal::read(l, a, job.mode, false)?), b)
        } else {
            (None, text.as_str())
        };
        let suffix = power
            .strip_prefix(base)
            .and_then(|s| s.strip_suffix(end))
            .ok_or_else(|| Fault::format(crate::tr().power_expected()))?;
        let (sg, body) = words::split_sign(l, suffix);
        let digits = words::parse_card(l, body, Some(Gram::default()))?;
        (mantissa, exponent(&format!("{sg}{digits}"), job.mode, l)?)
    } else if scientific {
        let (a, b) = if let Some((a, e)) = source.split_once(['e', 'E']) {
            (a, exponent(e, job.mode, l)?)
        } else {
            let (a, b) = source
                .split_once(['×', '*', '·'])
                .ok_or_else(|| Fault::format(crate::tr().scientific_example()))?;
            (a.trim_end(), parse_power(b.trim_start(), job.mode, l)?)
        };
        (Some(Number::parse(a, l, job.mode, false)?), b)
    } else {
        (None, parse_power(source, job.mode, l)?)
    };
    let value = if let Some(n) = &mantissa {
        format!("{}e{}", n.canonical(), exp.canonical())
    } else {
        format!("10^{}", exp.canonical())
    };
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let power = format!(
        "{base}{}{end}",
        decimal::speak(l, &exp, false, Gram::default())?
    );
    let text = if let Some(m) = mantissa {
        format!(
            "{}{times}{power}",
            decimal::speak(l, &m, false, Gram::default())?
        )
    } else {
        power
    };
    Ok(Answer::new(value, text))
}
