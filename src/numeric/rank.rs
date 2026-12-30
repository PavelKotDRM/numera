use super::*;

fn matches_suffix(l: Locale, n: u128, raw: &str, g: Gram) -> bool {
    [false, true]
        .iter()
        .any(|&legacy| words::mixed(l, n, g, legacy).is_ok_and(|s| s == raw))
}

fn rank_of(l: Locale, raw: &str) -> Res<(u128, bool)> {
    let source = raw
        .strip_prefix('第')
        .filter(|_| l == Locale::Zh)
        .unwrap_or(raw);
    let at = source.bytes().take_while(u8::is_ascii_digit).count();
    let digits = unsigned(&source[..at])?;
    let n = words::magnitude(l, digits)?;
    if l == Locale::Ru && n > limits::RU_ORDINAL {
        return Err(Fault::limit("ordinal"));
    }
    let mixed = raw != digits;
    if mixed {
        let valid = if l == Locale::Ru {
            ru::grammars().any(|g| {
                matches_suffix(l, n, raw, g)
                    || matches_suffix(l, n, raw, Gram { plural: true, ..g })
            })
        } else {
            matches_suffix(l, n, raw, Gram::default())
        };
        if !valid {
            return Err(Fault::format(crate::tr().ordinal_suffix()));
        }
    }
    Ok((n, mixed))
}

fn clean(l: Locale, form: Form, s: &str) -> String {
    if form == Form::Mixed {
        s.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        words::normalize(l, s)
    }
}

pub(super) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    if job.reverse {
        let text = clean(l, job.form, source);
        let body = agreement::strip(job, &text)?;
        let n = if job.form == Form::Mixed {
            let (n, suffix) = rank_of(l, body)?;
            if !suffix {
                return Err(Fault::format(crate::tr().missing_ordinal()));
            }
            n
        } else {
            words::parse_ordinal(l, body, None)?
        };
        if l == Locale::Ru && job.ctx.keys().any(|k| k != "style") {
            let g = agreement::resolve(job, n)?;
            let valid = if job.form == Form::Mixed {
                matches_suffix(l, n, body, g)
            } else {
                words::parse_ordinal(l, body, Some(g)).is_ok()
            };
            if !valid {
                return Err(Fault::conflict("case", crate::tr().ordinal_agreement()));
            }
            agreement::check_suffix(job, &text, body)?;
        }
        let mut a = Answer::value(n.to_string());
        if body.ends_with("-ый") {
            a.rule("ru.ordinal.legacy_input");
        }
        return Ok(a);
    }

    let (n, has_suffix) = rank_of(l, source)?;
    if job.form == Form::Numeric {
        return Ok(Answer::value(n.to_string()));
    }
    let g = agreement::resolve(job, n)?;
    if has_suffix && !matches_suffix(l, n, source, g) {
        return Err(Fault::conflict("case", crate::tr().suffix_conflict()));
    }
    let mut a = Answer::value(n.to_string());
    if job.form == Form::Mixed {
        let standard = agreement::attach(job, &words::mixed(l, n, g, false)?);
        if job.style("legacy") {
            let legacy = agreement::attach(job, &words::mixed(l, n, g, true)?);
            if legacy == standard {
                return Err(Fault::conflict("style", crate::tr().legacy_invalid()));
            }
            a.text = legacy;
            a.rule("ru.ordinal.legacy_nonstandard");
            a.alt(crate::tr().standard_suffix(), standard);
        } else {
            a.text = standard;
            if l == Locale::Ru {
                a.alt(
                    crate::tr().legacy_label(),
                    agreement::attach(job, &words::mixed(l, n, g, true)?),
                );
            }
        }
    } else {
        a.text = agreement::attach(job, &words::ordinal(l, n, g)?);
        if l == Locale::En && a.text.contains('-') {
            let spaced = a.text.replace('-', " ");
            if job.style("spaced") {
                let original = std::mem::replace(&mut a.text, spaced);
                a.alt(crate::tr().hyphenated(), original);
            } else {
                a.alt(crate::tr().unhyphenated(), spaced);
            }
        }
    }
    if source.ends_with("-ый") {
        a.rule("ru.ordinal.legacy_input");
    }
    Ok(a)
}
