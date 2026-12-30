use super::*;

struct Currency {
    code: &'static str,
    symbol: char,
    major: Name<'static>,
    minor: Name<'static>,
}

const CURRENCIES: [Currency; 4] = [
    Currency {
        code: "RUB",
        symbol: '₽',
        major: name!("рубль", "рубля", "рублей", "ruble", "rubles", "卢布"),
        minor: name!(f "копейка","копейки","копеек","kopeck","kopecks","戈比"),
    },
    Currency {
        code: "USD",
        symbol: '$',
        major: name!("доллар", "доллара", "долларов", "dollar", "dollars", "美元"),
        minor: name!("цент", "цента", "центов", "cent", "cents", "美分"),
    },
    Currency {
        code: "EUR",
        symbol: '€',
        major: name!("евро", "евро", "евро", "euro", "euros", "欧元"),
        minor: name!("цент", "цента", "центов", "cent", "cents", "欧分"),
    },
    Currency {
        code: "CNY",
        symbol: '¥',
        major: name!("юань", "юаня", "юаней", "yuan", "yuan", "元"),
        minor: name!("фэнь", "фэня", "фэней", "fen", "fen", "分"),
    },
];

fn invalid() -> Fault {
    Fault::format(crate::tr().money_error())
}

fn parse(job: &Job, source: &str) -> Res<(Number, &'static Currency)> {
    let (outer, body) = number::split_sign(source);
    let mut currency = None;
    let mut amount = body;
    for c in &CURRENCIES {
        if let Some(t) = body
            .strip_prefix(c.code)
            .or_else(|| body.strip_prefix(c.symbol))
            .or_else(|| body.strip_suffix(c.code))
            .or_else(|| body.strip_suffix(c.symbol))
        {
            amount = t.trim();
            currency = Some(c);
            break;
        }
    }
    if currency.is_none() && amount.chars().any(|c| c.is_alphabetic()) {
        return Err(Fault::unsupported(crate::tr().unknown_currency()));
    }
    let mut n = Number::parse(amount, job.lang, Mode::Source, false)?;
    if !outer.is_empty() {
        if !n.sign.is_empty() {
            return Err(invalid());
        }
        n.sign = outer;
    }
    if n.fraction.len() > limits::CURRENCY_PLACES {
        return Err(Fault::limit("currency_places"));
    }
    if n.fraction.len() == 1 {
        n.fraction.push('0');
    }
    let c = currency
        .or_else(|| {
            CURRENCIES
                .iter()
                .find(|c| Some(c.code) == job.opt("currency"))
        })
        .ok_or_else(|| context::ask("currency"))?;
    Ok((n, c))
}

fn minor_zh(f: u32) -> String {
    let mut out = String::new();
    if f / 10 > 0 {
        out.push_str(&format!("{}角", words::small(Locale::Zh, f / 10)));
    } else if f != 0 {
        out.push('零');
    }
    if !f.is_multiple_of(10) || f == 0 {
        out.push_str(&format!("{}分", words::small(Locale::Zh, f % 10)));
    }
    out
}

fn read_minor_zh(s: &str) -> Res<u32> {
    let (tens, tail) = if let Some((a, b)) = s.split_once('角') {
        (words::parse_small(Locale::Zh, a)?, b)
    } else {
        (0, s)
    };
    let ones = if tail.is_empty() {
        0
    } else {
        words::parse_small(Locale::Zh, tail.strip_suffix('分').ok_or_else(invalid)?)?
    };
    if tens > 9 || ones > 9 {
        return Err(invalid());
    }
    Ok(tens * 10 + ones)
}

fn speak(l: Locale, n: &Number, c: &Currency) -> Res<String> {
    let major = Number {
        sign: n.sign,
        whole: n.whole.clone(),
        sep: None,
        fraction: String::new(),
    };
    let first = c.major.say(l, &major)?;
    if n.fraction.is_empty() {
        return Ok(first);
    }
    let f = format!("{:0<2}", n.fraction);
    let minor = if c.code == "CNY" && l == Locale::Zh {
        minor_zh(f.parse().map_err(|_| invalid())?)
    } else {
        c.minor
            .say(l, &Number::parse(unpad(&f), l, Mode::Source, true)?)?
    };
    Ok(format!("{first}{}{minor}", l.regional()?.minor_separator))
}

fn read(l: Locale, s: &str) -> Res<(Number, &'static Currency)> {
    let text = words::normalize(l, s);
    for c in &CURRENCIES {
        for name in c.major.names(l)? {
            let Some((a, b)) = text.split_once(name) else {
                continue;
            };
            let Ok(mut n) = c.major.parse(l, &format!("{a}{name}")) else {
                continue;
            };
            if !n.fraction.is_empty() {
                continue;
            }
            if !b.is_empty() {
                let Some(tail) = b.strip_prefix(l.regional()?.minor_separator) else {
                    continue;
                };
                let f = if l == Locale::Zh && c.code == "CNY" {
                    read_minor_zh(tail)?
                } else {
                    let minor = c.minor.parse(l, tail)?;
                    if !minor.fraction.is_empty() || !minor.sign.is_empty() {
                        return Err(invalid());
                    }
                    minor.whole.parse().map_err(|_| invalid())?
                };
                if f > 99 {
                    return Err(invalid());
                }
                n.sep = Some('.');
                n.fraction = format!("{f:02}");
            }
            if words::normalize(l, &speak(l, &n, c)?) == text {
                return Ok((n, c));
            }
        }
    }
    Err(invalid())
}

pub(super) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let (mut n, c) = if job.reverse {
        read(l, source)?
    } else {
        parse(job, source)?
    };
    job.set("currency", c.code)?;
    n.apply(job.mode);
    let value = format!("{} {}", n.canonical(), c.code);
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let mut a = Answer::new(value, speak(l, &n, c)?);
    a.rule("currency.minor_two_digits");
    Ok(a)
}
