use crate::{
    engine::{Answer, Fault, Job, Res},
    words, *,
};

const GREEK: [char; 11] = ['α', 'β', 'γ', 'δ', 'θ', 'λ', 'μ', 'π', 'σ', 'φ', 'ω'];
pub(crate) const GREEK_COMMANDS: [&str; 11] = [
    "alpha", "beta", "gamma", "delta", "theta", "lambda", "mu", "pi", "sigma", "phi", "omega",
];

pub(crate) fn greek(s: &str) -> Option<char> {
    GREEK_COMMANDS
        .iter()
        .position(|&n| n == s)
        .map(|i| GREEK[i])
}

pub(crate) fn greek_command(c: char) -> Option<&'static str> {
    GREEK
        .iter()
        .position(|&g| g == c)
        .map(|i| GREEK_COMMANDS[i])
}

pub(crate) fn validate(s: &str) -> Res<()> {
    if s.chars().count() > limits::IDENTIFIER_CHARS {
        return Err(Fault::limit("identifier_chars"));
    }
    if s.chars().count() == 1 && s.chars().next().is_some_and(|c| GREEK.contains(&c)) {
        return Ok(());
    }
    if !s.starts_with(|c: char| c.is_ascii_alphabetic())
        || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(Fault::unsupported(crate::tr().latin_or_greek()));
    }
    Ok(())
}

pub(crate) fn say(l: Locale, s: &str, literal: bool) -> Res<String> {
    validate(s)?;
    if literal {
        return Ok(s.into());
    }
    let alphabet = &l.pack().alphabet;
    let mut result = Vec::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            result.push(alphabet.capital);
        }
        let name = if c.is_ascii_alphabetic() {
            alphabet.latin[usize::from(c.to_ascii_lowercase() as u8 - b'a')]
        } else if c.is_ascii_digit() {
            words::digits_table(l)[usize::from(c as u8 - b'0')]
        } else if c == '_' {
            alphabet.underscore
        } else {
            let at = GREEK
                .iter()
                .position(|&d| d == c)
                .ok_or_else(|| Fault::unsupported(crate::tr().unknown_symbol()))?;
            alphabet.greek[at]
        };
        result.push(name);
    }
    Ok(result.join(" "))
}

pub(crate) fn read(l: Locale, s: &str, literal: bool) -> Res<String> {
    if literal {
        validate(s)?;
        return Ok(s.into());
    }
    let alphabet = &l.pack().alphabet;
    let text = (alphabet.normalize)(s);
    let underscore = (alphabet.normalize)(alphabet.underscore);
    let mut upper = false;
    let mut value = String::new();
    let err = || Fault::format(crate::tr().letter_error());
    for w in text.split_whitespace() {
        if w == alphabet.capital {
            if upper {
                return Err(err());
            }
            upper = true;
            continue;
        }
        let mut c = if let Some(at) = alphabet.latin.iter().position(|&v| v == w) {
            (b'a' + at as u8) as char
        } else if let Some(at) = alphabet.greek.iter().position(|&v| v == w) {
            GREEK[at]
        } else if let Some(at) = words::digits_table(l).iter().position(|&v| v == w) {
            (b'0' + at as u8) as char
        } else if w == underscore {
            '_'
        } else {
            return Err(err());
        };
        if upper {
            if !c.is_ascii_alphabetic() {
                return Err(err());
            }
            c = c.to_ascii_uppercase();
            upper = false;
        }
        value.push(c);
        if value.len() > limits::IDENTIFIER_CHARS {
            return Err(Fault::limit("identifier_chars"));
        }
    }
    if upper {
        return Err(err());
    }
    validate(&value)?;
    Ok(value)
}

pub(crate) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let literal = job.opt("pronunciation") == Some("literal");
    if job.reverse {
        return Ok(Answer::value(read(job.lang, source, literal)?));
    }
    Ok(Answer::new(source, say(job.lang, source, literal)?))
}
