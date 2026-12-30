//! Match only the notation of the requested class, then reuse the existing
//! numerical validator. In particular a numeric request never evaluates an AST.
use super::{lex::Token, *};

fn signed(tokens: &[Token]) -> (&'static str, &[Token]) {
    match tokens {
        [Token::Op(s @ ("+" | "-")), rest @ ..] => (*s, rest),
        _ => ("", tokens),
    }
}

fn scalar(tokens: &[Token]) -> Option<String> {
    let (sign, tokens) = signed(tokens);
    match tokens {
        [Token::Number(n)] => Some(format!("{sign}{n}")),
        _ => None,
    }
}

fn fraction(tokens: &[Token]) -> Option<String> {
    use Token::*;
    match tokens {
        [
            Fraction,
            Brace,
            Number(n),
            EndBrace,
            Brace,
            Number(d),
            EndBrace,
        ]
        | [Number(n), Op("/"), Number(d)] => Some(format!("{n}/{d}")),
        _ => None,
    }
}

fn power(tokens: &[Token]) -> Option<String> {
    use Token::*;
    let [Number(ten), Op("^"), exponent @ ..] = tokens else {
        return None;
    };
    if ten != "10" {
        return None;
    }
    let exponent = match exponent {
        [Brace, body @ .., EndBrace] => body,
        body => body,
    };
    Some(format!("10^{}", scalar(exponent)?))
}

fn extract(kind: Kind, tokens: &[Token]) -> Option<String> {
    use Token::*;
    let (sign, body) = signed(tokens);
    match (kind, tokens) {
        (Kind::Integer | Kind::Decimal, _) => scalar(tokens),
        (Kind::Identifier, [Id(name)]) => Some(name.clone()),
        (Kind::Percent, [n @ .., Percent]) => Some(format!("{}%", scalar(n)?)),
        (Kind::Fraction, _) => Some(format!("{sign}{}", fraction(body)?)),
        (Kind::MixedFraction, _) => {
            let [Number(whole), f @ ..] = body else {
                return None;
            };
            Some(format!("{sign}{whole} {}", fraction(f)?))
        }
        (Kind::Ratio, _) => {
            let colon = tokens.iter().position(|t| t == &Colon)?;
            Some(format!(
                "{}:{}",
                scalar(&tokens[..colon])?,
                scalar(&tokens[colon + 1..])?
            ))
        }
        (Kind::Power, _) => power(tokens),
        (Kind::Scientific, _) => {
            let [Number(mantissa), Op("*"), p @ ..] = body else {
                return None;
            };
            Some(format!("{sign}{mantissa}*{}", power(p)?))
        }
        _ => None,
    }
}

pub(crate) fn decode(job: &mut Job, source: &str) -> Res<(String, Option<String>)> {
    if job.syntax.xml()
        && let Some((tree, xml)) = mathml::decode(job, source)?
    {
        return super::mathml::content::as_typed(job.kind, &tree)
            .map(|value| (value, Some(xml)))
            .ok_or_else(|| Fault::format(crate::tr().typed_notation(job.syntax, job.kind)));
    }
    let stream = lex::tokens(job, source)?;
    let tokens = stream.strip_suffix(&[Token::End]).unwrap_or(&stream);
    extract(job.kind, tokens)
        .map(|value| (value, None))
        .ok_or_else(|| Fault::format(crate::tr().typed_notation(job.syntax, job.kind)))
}
