use crate::{
    engine::{Answer, Fault, Job, Res},
    words, *,
};

const GREEK: [char; 31] = [
    'α', 'β', 'γ', 'δ', 'θ', 'λ', 'μ', 'π', 'σ', 'φ', 'ω', 'ε', 'ζ', 'η', 'ι', 'κ', 'ν', 'ξ', 'ο',
    'ρ', 'τ', 'υ', 'χ', 'ψ', 'ϵ', 'ϑ', 'ϰ', 'ϖ', 'ϱ', 'ς', 'ϕ',
];
pub(crate) const GREEK_COMMANDS: [&str; 31] = [
    "alpha",
    "beta",
    "gamma",
    "delta",
    "theta",
    "lambda",
    "mu",
    "pi",
    "sigma",
    "phi",
    "omega",
    "epsilon",
    "zeta",
    "eta",
    "iota",
    "kappa",
    "nu",
    "xi",
    "omicron",
    "rho",
    "tau",
    "upsilon",
    "chi",
    "psi",
    "varepsilon",
    "vartheta",
    "varkappa",
    "varpi",
    "varrho",
    "varsigma",
    "varphi",
];
const CAPITALS: [&str; 24] = [
    "Alpha", "Beta", "Gamma", "Delta", "Theta", "Lambda", "Mu", "Pi", "Sigma", "Phi", "Omega",
    "Epsilon", "Zeta", "Eta", "Iota", "Kappa", "Nu", "Xi", "Omicron", "Rho", "Tau", "Upsilon",
    "Chi", "Psi",
];

pub(crate) fn greek(s: &str) -> Option<char> {
    GREEK_COMMANDS
        .iter()
        .position(|&n| n == s)
        .map(|i| GREEK[i])
        .or_else(|| {
            CAPITALS
                .iter()
                .position(|&n| n == s)
                .and_then(|i| GREEK[i].to_uppercase().next())
        })
}

pub(crate) fn greek_command(c: char) -> Option<&'static str> {
    let i = greek_index(c)?;
    if c.is_uppercase() {
        CAPITALS.get(i).copied()
    } else {
        Some(GREEK_COMMANDS[i])
    }
}

/// The ordinary spoken name, independent of case and typographic variants.
pub(crate) fn letter_name(l: Locale, c: char) -> Option<&'static str> {
    let c = match c {
        'ϵ' | '϶' | 'έ' | 'Έ' => 'ε',
        'ϑ' | 'ϴ' => 'θ',
        'ϰ' => 'κ',
        'ϖ' => 'π',
        'ϱ' => 'ρ',
        'ς' | 'ϲ' | 'Ϲ' => 'σ',
        'ϕ' => 'φ',
        'ϐ' => 'β',
        'µ' => 'μ',
        '∆' => 'δ',
        'Ω' | 'ώ' | 'Ώ' => 'ω',
        'ά' | 'Ά' => 'α',
        'ή' | 'Ή' => 'η',
        'ί' | 'ϊ' | 'ΐ' | 'Ί' | 'Ϊ' => 'ι',
        'ό' | 'Ό' => 'ο',
        'ύ' | 'ϋ' | 'ΰ' | 'Ύ' | 'Ϋ' => 'υ',
        _ => c,
    };
    Some(l.pack().alphabet.greek[greek_index(c)?])
}

fn greek_index(c: char) -> Option<usize> {
    let lower = c.to_lowercase().next()?;
    GREEK
        .iter()
        .position(|&g| g == lower && (g == c || g.to_uppercase().next() == Some(c)))
}

pub(crate) fn validate(s: &str) -> Res<()> {
    if s.chars().count() > limits::IDENTIFIER_CHARS {
        return Err(Fault::limit("identifier_chars"));
    }
    if s.chars().count() == 1 && s.chars().next().and_then(greek_index).is_some() {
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
        if c.is_uppercase() {
            result.push(alphabet.capital);
        }
        let name = if c.is_ascii_alphabetic() {
            alphabet.latin[usize::from(c.to_ascii_lowercase() as u8 - b'a')]
        } else if c.is_ascii_digit() {
            words::digits_table(l)[usize::from(c as u8 - b'0')]
        } else if c == '_' {
            alphabet.underscore
        } else {
            let at =
                greek_index(c).ok_or_else(|| Fault::unsupported(crate::tr().unknown_symbol()))?;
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
            if !c.is_alphabetic() || greek_index(c).is_some_and(|i| i >= CAPITALS.len()) {
                return Err(err());
            }
            c = c.to_uppercase().next().ok_or_else(err)?;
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
