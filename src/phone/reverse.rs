use super::*;

fn invalid() -> Fault {
    Fault::format(tr().phone_words())
}

fn pause(c: char) -> bool {
    matches!(c, ',' | ';' | '，' | '；' | '、') || dash(c)
}

fn russian(group: &str, digits_only: bool, out: &mut String) -> Res<()> {
    // Commas delimit fields ("сто, два" = 1002, "сто два" = 102).
    // Within a field, consume a cardinal below 1000 or a single zero.
    let tokens = group.split_whitespace().collect::<Vec<_>>();
    let mut rest = tokens.as_slice();
    while let Some(&first) = rest.first() {
        if matches!(first, "ноль" | "нуль") {
            out.push('0');
            rest = &rest[1..];
        } else if !digits_only
            && matches!(first, "два" | "три")
            && matches!(rest.get(1), Some(&"нуля" | &"ноля"))
        {
            out.push_str(if first == "два" { "00" } else { "000" });
            rest = &rest[2..];
        } else {
            let max = if digits_only { 1 } else { rest.len().min(3) };
            let (n, used) = (1..=max)
                .rev()
                .find_map(|count| {
                    let v =
                        words::ru::parse(&rest[..count].join(" "), Some(words::Gram::default()))?;
                    (v < if digits_only { 10 } else { 1000 }).then_some((v, count))
                })
                .ok_or_else(invalid)?;
            out.push_str(&n.to_string());
            rest = &rest[used..];
        }
        if out.len() > limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
    }
    Ok(())
}

fn english(group: &str, out: &mut String) -> Res<()> {
    let mut tokens = group.split_whitespace();
    while let Some(first) = tokens.next() {
        let (count, name) = match first {
            "double" => (2, tokens.next().ok_or_else(invalid)?),
            "triple" => (3, tokens.next().ok_or_else(invalid)?),
            _ => (1, first),
        };
        let name = if matches!(name, "oh" | "o") {
            "zero"
        } else {
            name
        };
        let index = words::digits_table(Locale::En)
            .iter()
            .position(|&s| s == name)
            .ok_or_else(invalid)?;
        out.extend(std::iter::repeat_n((b'0' + index as u8) as char, count));
        if out.len() > limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
    }
    Ok(())
}

fn field(l: Locale, s: &str, digits: bool) -> Res<String> {
    let mut value = String::new();
    for group in s.split(pause) {
        let group = group.trim();
        if group.is_empty() {
            return Err(invalid());
        }
        match l {
            Locale::Ru => russian(group, digits, &mut value)?,
            Locale::En => english(group, &mut value)?,
            _ => value.push_str(&words::parse_digits(l, group, true)?),
        }
        if value.len() > limits::DIGITS {
            return Err(Fault::limit("digits"));
        }
    }
    Ok(value)
}

fn extension(l: Locale, s: &str) -> Option<(&str, &str)> {
    let names: &[&str] = match l {
        Locale::Ru => &["добавочный", "доб.", "доб"],
        Locale::Zh => &["分机号", "分机", "转"],
        _ => &["extension", "ext.", "ext"],
    };
    for &name in names {
        if let Some((main, extra)) = s.split_once(name) {
            let main = main.trim_end();
            return Some((
                main.strip_suffix(pause).unwrap_or(main),
                extra
                    .trim_start()
                    .strip_prefix([':', '：'])
                    .unwrap_or(extra),
            ));
        }
    }
    None
}

pub(super) fn parse(l: Locale, source: &str, digits: bool) -> Res<Phone> {
    let text = words::normalize(l, source);
    let (sign, body) = if let Some(tail) = text.strip_prefix('+') {
        ("+", tail.trim_start())
    } else if l == Locale::Zh
        && let Some(tail) = text
            .strip_prefix("加号")
            .or_else(|| text.strip_prefix('加'))
    {
        ("+", tail)
    } else {
        words::split_sign(l, &text)
    };
    if sign == "-" {
        return Err(Fault::format(tr().negative_code()));
    }
    let (main, extension) = match extension(l, body) {
        Some((main, extra)) => (main, field(l, extra, digits)?),
        None => (body, String::new()),
    };
    let digits = field(l, main, digits)?;
    if digits.len() + extension.len() > limits::DIGITS {
        return Err(Fault::limit("digits"));
    }
    Ok(Phone {
        plus: sign == "+",
        digits,
        extension,
        groups: Vec::new(),
    })
}
