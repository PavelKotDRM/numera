//! Recognize Leibniz notation before applying ordinary fraction precedence.
//! A plain fraction whose numerator and denominator do not agree in order
//! remains a fraction or is diagnosed if its differential syntax is invalid.
use super::{
    lex::Token::{self, *},
    *,
};

pub(super) fn variable(tokens: &[Token]) -> Option<(String, usize)> {
    // MathML exporters often put a separate mrow around a differential.
    let grouped = matches!(tokens.first(), Some(Row | Brace));
    let offset = usize::from(grouped);
    let slice = &tokens[offset..];
    let (name, mut n) = match slice {
        [Id(dx), ..]
            if dx.starts_with('d') && dx.len() == 2 && dx.as_bytes()[1].is_ascii_alphabetic() =>
        {
            (dx[1..].into(), 1)
        }
        [Differential, ..] | [Id(_), ..]
            if slice[0] == Differential || matches!(&slice[0], Id(d) if d=="d") =>
        {
            let mut j = 1;
            if matches!(slice.get(j), Some(Op("*"))) {
                j += 1;
            }
            if matches!(slice.get(j), Some(Prefix("vec"))) {
                j += 1;
            }
            match &slice[j..] {
                [Id(x), ..] => (x.clone(), j + 1),
                [Brace, Id(x), EndBrace, ..] => (x.clone(), j + 3),
                _ => return None,
            }
        }
        _ => return None,
    };
    if slice.get(n) == Some(&Post("⃗")) {
        n += 1;
    }
    if grouped {
        let end = if tokens[0] == Row { EndRow } else { EndBrace };
        if slice.get(n) != Some(&end) {
            return None;
        }
        n += 2;
    }
    Some((name, n))
}

/// Some editors group both the integrand and the trailing differential in
/// the argument of an integral. Keep the end delimiter around the body only.
pub(super) fn separate_suffix(tokens: &mut Vec<Token>, pos: usize, count: usize) {
    // A differential can live inside the numerator of a stacked fraction.
    // Relocate just that suffix, leaving an explicit one for ∫ (dx)/u.
    if count == 1
        && tokens.get(pos) == Some(&Fraction)
        && let Some((top, n)) = group(&tokens[pos + 1..])
        && let Some((_, m)) = group(&tokens[pos + 1 + n..])
        && let Some(j) = (top.len().saturating_sub(9)..top.len())
            .find(|&j| variable(&top[j..]).is_some_and(|(_, len)| j + len == top.len()))
    {
        let mut start = j;
        if j > 0 && matches!(top[j - 1], Op("*" | "·")) {
            start -= 1;
        }
        let suffix = top[j..].to_vec();
        let end = pos + 1 + n + m;
        if variable(&tokens[end..]).is_none() {
            let range = pos + 2 + start..pos + 2 + top.len();
            tokens.splice(end..end, suffix);
            tokens.splice(range, (start == 0).then(|| Number("1".into())));
        }
        return;
    }
    let stream = &mut tokens[pos..];
    if !matches!(stream.first(), Some(Brace | Row)) {
        return;
    }
    let mut level = 0;
    let mut end = 0;
    for (i, t) in stream.iter().enumerate() {
        match t {
            Brace | Row => level += 1,
            EndBrace | EndRow => {
                level -= 1;
                if level == 0 {
                    end = i;
                    break;
                }
            }
            Large(op) if symbols::integral(op) => return,
            _ => {}
        }
    }
    if end < 2 {
        return;
    }
    let mut start = end;
    for _ in 0..count {
        let Some(j) = (start.saturating_sub(9).max(1)..start)
            .find(|&j| variable(&stream[j..start]).is_some_and(|(_, n)| j + n == start))
        else {
            break;
        };
        start = j;
        if start > 1 && matches!(stream[start - 1], Op("*" | "·")) {
            start -= 1;
        }
    }
    if start == end {
        return;
    }
    if start == 1 {
        tokens.remove(pos + end);
        tokens.remove(pos);
    } else {
        stream[start..=end].rotate_right(1);
    }
}

fn order(tokens: &[Token]) -> Option<(usize, usize)> {
    let (n, len) = match tokens {
        [Op("^"), Number(n), ..] => (n, 2),
        [Op("^"), Brace, Number(n), EndBrace, ..] => (n, 4),
        [Op("^"), ..] => return None,
        _ => return Some((1, 0)),
    };
    Some((n.parse().ok()?, len))
}

// A macro such as \newcommand{\sq}[1]{{#1}^2} starts with a group that
// is only the base of a power. A later differential can also delimit a
// product or sum starting with a group. Keep explicit MathML rows atomic.
pub(super) fn group_continues(s: &[Token], integral: bool) -> bool {
    let Some((_, end)) = group(s) else {
        return false;
    };
    let tail = &s[end..];
    if matches!(tail.first(), Some(Op("^") | Sub | Post(_))) {
        return true;
    }
    if !integral || variable(tail).is_some() {
        return false;
    }
    let mut nesting = 0;
    for (i, t) in tail.iter().enumerate() {
        if nesting == 0 {
            if matches!(t, End | Comma | Semi | Large(_)) {
                break;
            }
            if variable(&tail[i..]).is_some() {
                return true;
            }
        }
        match t {
            Brace | Row | Left | SizedLeft | Bracket | Angle | SetOpen => nesting += 1,
            EndBrace | EndRow | Right | SizedRight | EndBracket | EndAngle | SetClose
                if nesting == 0 =>
            {
                break;
            }
            EndBrace | EndRow | Right | SizedRight | EndBracket | EndAngle | SetClose => {
                nesting -= 1
            }
            _ => {}
        }
    }
    false
}

fn group(s: &[Token]) -> Option<(&[Token], usize)> {
    if s.first() != Some(&Brace) {
        return None;
    }
    let mut level = 0;
    for (i, t) in s.iter().enumerate() {
        match t {
            Brace => level += 1,
            EndBrace => {
                level -= 1;
                if level == 0 {
                    return Some((&s[1..i], i + 1));
                }
            }
            _ => {}
        }
    }
    None
}

// A linear Leibniz numerator may include arguments and scripts, as in
// ∂f(x,y)/∂x or dx²/dx. Never sweep a neighbouring sum into the derivative.
fn simple_numerator(tokens: &[Token]) -> bool {
    let mut level = 0usize;
    for token in tokens {
        match token {
            Brace | Left | Row | Bracket | SizedLeft => level += 1,
            EndBrace | Right | EndRow | EndBracket | SizedRight if level > 0 => level -= 1,
            _ if level != 0 => {}
            Id(_) | Function(_) | Number(_) | Op("^") | Sub | Post(_) | SquareRoot | Root => {}
            _ => return false,
        }
    }
    level == 0
}

fn recognize(s: &[Token]) -> Res<Option<(Vec<Token>, usize)>> {
    let stacked = s.first() == Some(&Fraction);
    let (top, denom, used) = if stacked {
        let Some((a, i)) = group(&s[1..]) else {
            return Ok(None);
        };
        let Some((b, j)) = group(&s[1 + i..]) else {
            return Ok(None);
        };
        (a, b, 1 + i + j)
    } else {
        if !matches!(s.first(), Some(Prefix("∂") | Differential))
            && !matches!(s.first(),Some(Id(t)) if t.starts_with('d') && t.len()<=2)
        {
            return Ok(None);
        }
        let mut depth = 0i32;
        let Some(i) = s.iter().position(|t| {
            match t {
                Left | SizedLeft | Brace | Row => depth += 1,
                Right | SizedRight | EndBrace | EndRow => depth -= 1,
                Op("/" | "⁄") if depth == 0 => return true,
                _ => {}
            }
            false
        }) else {
            return Ok(None);
        };
        (&s[..i], &s[i + 1..], i + 1)
    };
    let partial = top.first() == Some(&Prefix("∂"));
    let mut arg = match top.first() {
        Some(Prefix("∂") | Differential) => vec![],
        Some(Id(d)) if d == "d" => vec![],
        Some(Id(dx))
            if dx.starts_with('d') && dx.len() == 2 && dx.as_bytes()[1].is_ascii_alphabetic() =>
        {
            vec![Id(dx[1..].into())]
        }
        _ => return Ok(None),
    };
    let Some((degree, skip)) = (if arg.is_empty() {
        order(&top[1..])
    } else {
        Some((1, 0))
    }) else {
        return Ok(None);
    };
    let rest = &top[1 + skip..];
    if !stacked && !simple_numerator(rest) {
        return Ok(None);
    }
    if !stacked
        && arg.is_empty()
        && matches!(
            rest,
            [Left, .., Right] | [Brace, .., EndBrace] | [SizedLeft, .., SizedRight]
        )
    {
        if rest.len() == 2 {
            return Err(Fault::format(crate::tr().operands()));
        }
        arg.extend_from_slice(&rest[1..rest.len() - 1]);
    } else {
        arg.extend_from_slice(rest);
    }
    let mut i = 0;
    let mut variables = Vec::new();
    while i < denom.len() {
        let var = if partial {
            if let [Prefix("∂"), Id(name), ..] = &denom[i..] {
                Some((name.clone(), 2))
            } else {
                None
            }
        } else {
            variable(&denom[i..])
        };
        let Some((name, len)) = var else { break };
        i += len;
        let Some((n, len)) = order(&denom[i..]) else {
            return Ok(None);
        };
        i += len;
        if n > limits::DEPTH - variables.len() {
            return Err(Fault::limit("derivative_order"));
        }
        if n == 0 {
            return Err(Fault::format(crate::tr().operands()));
        }
        variables.extend(std::iter::repeat_n(name, n));
        if !stacked && variables.len() >= degree {
            break;
        }
    }
    if variables.is_empty() || (stacked && i != denom.len()) {
        return Ok(None);
    }
    if variables.len() != degree {
        return Err(Fault::format(crate::tr().derivative_order()));
    }
    let mut out = vec![Differentiate(partial, variables)];
    if !arg.is_empty() {
        // The numerator already establishes the exact scope of the operand.
        out.push(Row);
        out.extend(arg);
        out.push(EndRow);
    }
    Ok(Some((out, used + if stacked { 0 } else { i })))
}

pub(super) fn normalize(mut stream: Vec<Token>) -> Res<Vec<Token>> {
    let has_integral = stream
        .iter()
        .any(|t| matches!(t,Large(op) if symbols::integral(op)));
    let mut i = 0;
    while i < stream.len() {
        if has_integral
            && let Id(name) = &stream[i]
            && matches!(name.len(), 4 | 6 | 8)
            && name
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .all(|p| p[0] == b'd' && p[1].is_ascii_alphabetic())
        {
            let parts = name
                .as_bytes()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| Id(format!("d{}", p[1] as char)))
                .collect::<Vec<_>>();
            stream.splice(i..i + 1, parts);
        }
        if let Some((tokens, n)) = recognize(&stream[i..])? {
            stream.splice(i..i + n, tokens);
        }
        i += 1;
    }
    // In Cartesian calculus, adjacent one-letter coordinates are factors.
    // Leave longer names and every identifier outside calculus untouched.
    if has_integral
        || stream
            .iter()
            .any(|t| matches!(t, Differentiate(..) | Prefix("∇" | "∂")))
    {
        let mut i = 0;
        while i < stream.len() {
            if let Id(s) = &stream[i]
                && (2..=3).contains(&s.len())
                && s.chars().all(|c| matches!(c, 'x'..='z'))
            {
                let mut factors = Vec::new();
                for c in s.chars() {
                    if !factors.is_empty() {
                        factors.push(Op("*"))
                    }
                    factors.push(Id(c.to_string()));
                }
                stream.splice(i..i + 1, factors);
            }
            i += 1;
        }
    }
    Ok(stream)
}
