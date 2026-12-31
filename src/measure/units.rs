use super::{lexicon::CATALOG, *};
mod inverse;

fn han(c: char) -> bool {
    matches!(c, '㐀'..='鿿' | '豈'..='﫿')
}

fn boundary(before: char, after: Option<char>) -> bool {
    after.is_none_or(|c| {
        c.is_whitespace()
            || han(c)
            || han(before)
            || matches!(before, '°' | '′' | '″' | '\'' | '"') && c.is_ascii_digit()
            || matches!(
                c,
                ',' | '.'
                    | ';'
                    | ':'
                    | '!'
                    | '?'
                    | '…'
                    | ')'
                    | ']'
                    | '}'
                    | '”'
                    | '»'
                    | '“'
                    | '、'
                    | '，'
                    | '。'
                    | '；'
                    | '！'
                    | '？'
                    | '：'
                    | '）'
                    | '—'
                    | '–'
                    | '-'
                    | '+'
                    | '±'
                    | '≤'
                    | '≥'
                    | '='
                    | '>'
                    | '<'
            )
    })
}

pub(crate) fn standalone(l: Locale, s: &str) -> Option<String> {
    CATALOG.parse(s, false).map(|u| u.label(l).to_owned())
}

/// An isolated symbol has a larger grammar. Here, avoid treating spaces
/// between prose words as multiplication and leave sentence stops intact.
pub(crate) fn in_text(l: Locale, tail: &str) -> Option<(Unit, usize)> {
    let s = tail.trim_start_matches([' ', '\u{a0}', '\u{202f}', '\t']);
    let skip = tail.len() - s.len();
    let first = s.chars().next()?;
    if matches!(
        first,
        '\r' | '\n' | '.' | ',' | '!' | '?' | '+' | '-' | '–' | '—' | ':' | ';' | '='
    ) {
        return None;
    }
    let mut best = None;
    let mut spaces = 0;
    for (at, c) in s.char_indices() {
        let end = at + c.len_utf8();
        if end > limits::FIELD_BYTES
            || matches!(
                c,
                '\r' | '\n' | ',' | ';' | '!' | '?' | '…' | '，' | '。' | '=' | '；'
            )
        {
            break;
        }
        if c.is_whitespace() {
            spaces += 1;
            if spaces > 6 {
                break;
            }
            continue;
        }
        let next = s[end..].chars().next();
        let symbol = &s[..end];
        let next_quantity = s[end..]
            .strip_prefix(['/', '×', 'x', 'х'])
            .is_some_and(|t| t.trim_start().starts_with(|v: char| v.is_ascii_digit()));
        if !boundary(c, next) && !next_quantity {
            continue;
        }
        if l == Locale::En
            && matches!(symbol, "in" | "at" | "a" | "to")
            && s[end..].trim_start().starts_with(char::is_alphabetic)
        {
            continue;
        }
        // A numeric suffix may be part of a registered spelling such as
        // "10³ шт" or "1/с". Never parse two adjacent numbers as a product.
        // A trailing period may belong to a documented abbreviation. Do
        // not let it change the binding of the last power in a product.
        let candidate = if c == '.' {
            CATALOG
                .named(symbol)
                .cloned()
                .or_else(|| CATALOG.parse(&symbol[..at], false))
        } else if first.is_ascii_digit() && !symbol.starts_with("10") {
            CATALOG.named(symbol).cloned()
        } else {
            CATALOG.parse(symbol, false)
        };
        if let Some(unit) = candidate {
            // End the search at «2 кг. 3 кг». Otherwise the compound
            // unit parser can attach 3 as an exponent of the first kg.
            let new_quantity = c == '.' && crate::text::next_number(&s[end..]);
            let sentence_stop = new_quantity || c == '.' && crate::text::sentence_stop(&s[end..]);
            // Keep the stop even when the *longer* abbreviation only exists
            // with a final dot, e.g. "мм. рт. ст." at the end of a sentence.
            best = Some((unit, skip + end - usize::from(sentence_stop)));
            if new_quantity || next_quantity && !s[end..].starts_with("/100") {
                break;
            }
        }
    }
    best
}

fn zh_before(code: &str) -> bool {
    matches!(code, "%" | "‰" | "ppm" | "ppb")
}

impl Unit {
    // In a rate such as "километр в сутки" the counted noun is
    // "километр". Only the inflected head can trigger collective numerals.
    fn plural_days(&self) -> bool {
        self.ru[0].ends_with("сутки") && self.ru[1].ends_with("суток")
    }

    pub fn speak(&self, l: Locale, n: &Number) -> Res<String> {
        if self.custom {
            return self.name().say(l, n);
        }
        if l == Locale::Zh && zh_before(&self.code) {
            let mut positive = n.clone();
            positive.sign = "";
            return Ok(format!(
                "{}{}{}",
                words::sign(l, n.sign),
                self.zh,
                decimal::speak(l, &positive, false, Gram::default())?
            ));
        }
        if l == Locale::Ru && self.plural_days() && n.fraction.is_empty() {
            let t = last_two(&n.whole);
            let ending = ru::category(t.into());
            let simple = unpad(&n.whole);
            let suffix = match simple {
                "1" => Some("одни"),
                "2" => Some("двое"),
                "3" => Some("трое"),
                "4" => Some("четверо"),
                _ => None,
            };
            if let Some(suffix) = suffix {
                let zeros = &n.whole[..n.whole.len() - simple.len()];
                let prefix = if zeros.is_empty() {
                    String::new()
                } else {
                    words::digits(l, zeros, false)?
                };
                return Ok(l.join(&[words::sign(l, n.sign), &prefix, suffix, &self.ru[ending]]));
            }
            if ending == 0 {
                let digits = words::plain(l, &n.whole)?;
                let stem = digits.strip_suffix("один").unwrap_or(&digits);
                return Ok(l.join(&[words::sign(l, n.sign), &format!("{stem}одни"), &self.ru[0]]));
            }
            if ending == 1 && self.code == "d" {
                return CATALOG.named("day").unwrap().name().say(l, n);
            }
        }
        self.name().say(l, n)
    }

    fn parse(&self, l: Locale, s: &str) -> Option<Option<Number>> {
        if words::normalize(l, self.label(l)) == s {
            return Some(None);
        }
        if !self.custom && l == Locale::Zh && zh_before(&self.code) {
            let (sign, body) = words::split_sign(l, s);
            let mut n = decimal::read(l, body.strip_prefix(&self.zh)?, Mode::Source, false).ok()?;
            n.sign = sign;
            return (self.speak(l, &n).ok()? == s).then_some(Some(n));
        }
        if !self.custom && l == Locale::Ru && self.plural_days() {
            let text = s
                .replace("одни ", "одна ")
                .replace("двое ", "две ")
                .replace("трое ", "три ")
                .replace("четверо ", "четыре ");
            let n = self.name().parse(l, &text).ok()?;
            return (words::normalize(l, &self.speak(l, &n).ok()?) == s).then_some(Some(n));
        }
        self.name().parse(l, s).ok().map(Some)
    }
}

fn value(n: Option<&Number>, unit: &Unit) -> String {
    n.map_or_else(
        || unit.code.clone(),
        |n| format!("{} {}", n.canonical(), unit.code),
    )
}

fn resolve(job: &Job, s: &str) -> Option<Unit> {
    job.dictionaries
        .unit(s)
        .cloned()
        .or_else(|| CATALOG.resolve(s))
}

fn forward(job: &Job, source: &str, choice: Option<&Unit>) -> Res<(Option<Number>, Unit)> {
    let l = job.lang;
    if let Some(unit) = job.dictionaries.unit(source) {
        return Ok((None, unit.clone()));
    }
    let unknown = || Fault::unsupported(crate::tr().unknown_unit());
    if let Some(selected) = choice
        && CATALOG.accepts(selected, source)
    {
        return Ok((None, selected.clone()));
    }
    // Explicit context can resolve a numeric-looking unit alias ("100 шт").
    if let Some(selected) = choice
        && let Some((head, tail)) = source.split_once(char::is_whitespace)
        && CATALOG.accepts(selected, tail.trim())
        && let Ok(n) = Number::parse(head, l, Mode::Source, false)
    {
        return Ok((Some(n), selected.clone()));
    }
    if source.starts_with("1/")
        && let Some(unit) = CATALOG.resolve(source)
    {
        return Ok((None, unit));
    }
    let Some((n, end)) = number_prefix(l, source, Kind::Unit)? else {
        if let Some(unit) = CATALOG.resolve(source) {
            return Ok((None, unit));
        }
        if source.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-')) {
            Number::parse(source, l, Mode::Source, false)?;
        }
        return Err(unknown());
    };
    let suffix = source[end..].trim_start();
    let unit = if suffix.is_empty() {
        choice.cloned().ok_or_else(|| context::ask("unit"))?
    } else if let Some(unit) = choice
        && CATALOG.accepts(unit, suffix)
    {
        unit.clone()
    } else {
        resolve(job, suffix).ok_or_else(unknown)?
    };
    Ok((Some(n), unit))
}

pub(super) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    let choice = job
        .opt("unit")
        .map(|s| resolve(job, s).ok_or_else(|| Fault::invalid("unit", crate::tr().unknown_unit())))
        .transpose()?;
    if let Some(unit) = &choice {
        job.ctx.insert("unit".into(), unit.code.clone());
    }
    let (mut n, u) = if job.reverse {
        inverse::reverse(job, source, choice.as_ref())?
    } else {
        forward(job, source, choice.as_ref())?
    };
    job.set("unit", &u.code)?;
    if u.custom {
        job.used_custom_unit();
    }
    if let Some(n) = &mut n {
        n.apply(job.mode);
    }
    let v = value(n.as_ref(), &u);
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(v));
    }
    let text = if let Some(n) = &n {
        u.speak(job.lang, n)?
    } else {
        u.label(job.lang).into()
    };
    Ok(Answer::new(v, text))
}
