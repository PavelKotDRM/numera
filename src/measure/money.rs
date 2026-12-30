use super::*;

struct Currency {
    code: &'static str,
    symbol: char,
    major: Name<'static>,
    minor: Name<'static>,
}

impl Currency {
    // With no major amount, "five cents" alone cannot distinguish USD
    // from EUR. Qualify the standalone names so the reading is reversible.
    fn standalone(&self) -> Name<'static> {
        match self.code {
            "USD" => name!(
                "цент США",
                "цента США",
                "центов США",
                "US cent",
                "US cents",
                "美分"
            ),
            "EUR" => name!(
                "евроцент",
                "евроцента",
                "евроцентов",
                "euro cent",
                "euro cents",
                "欧分"
            ),
            _ => self.minor,
        }
    }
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

fn minor_zh(f: u32, standalone: bool) -> String {
    let mut out = String::new();
    let digit = |n, first| {
        if first && n == 2 {
            "两".into()
        } else {
            words::small(Locale::Zh, n)
        }
    };
    if f / 10 > 0 {
        out.push_str(&format!("{}角", digit(f / 10, standalone)));
    } else if f != 0 && !standalone {
        out.push('零');
    }
    if !f.is_multiple_of(10) || f == 0 {
        out.push_str(&format!("{}分", digit(f % 10, standalone && f < 10)));
    }
    out
}

fn read_minor_zh(s: &str) -> Res<u32> {
    if s == "整" {
        return Ok(0);
    }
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

fn speak(l: Locale, n: &Number, c: &Currency, expanded: bool) -> Res<String> {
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
    let f: u32 = format!("{:0<2}", n.fraction)
        .parse()
        .map_err(|_| invalid())?;
    // Extra written zeros in the major amount are part of the source.
    let standalone = !expanded && n.whole == "0" && f != 0;
    let cny = c.code == "CNY" && l == Locale::Zh;
    if cny && f == 0 && !expanded {
        return Ok(format!("{first}整"));
    }
    let minor = if cny {
        minor_zh(f, standalone)
    } else {
        let name = if standalone { c.standalone() } else { c.minor };
        name.say(l, &Number::parse(&f.to_string(), l, Mode::Source, true)?)?
    };
    if standalone {
        return Ok(l.join(&[words::sign(l, n.sign), &minor]));
    }
    Ok(format!("{first}{}{minor}", l.regional()?.minor_separator))
}

fn same(l: Locale, phrase: &str, text: &str) -> bool {
    let normalized = words::normalize(l, phrase);
    normalized == text
        || (l == Locale::Zh && normalized.replace('两', "二") == text.replace('两', "二"))
}

fn read_small(l: Locale, text: &str, hint: Option<&str>) -> Res<(Number, &'static Currency)> {
    let (sign, body) = words::split_sign(l, text);
    for c in &CURRENCIES {
        let (f, unqualified) = if l == Locale::Zh && c.code == "CNY" {
            let Ok(f) = read_minor_zh(body) else {
                continue;
            };
            (f, false)
        } else {
            let (minor, unqualified) = if let Ok(n) = c.standalone().parse(l, body) {
                (n, false)
            } else if matches!(c.code, "USD" | "EUR")
                && l != Locale::Zh
                && let Ok(n) = c.minor.parse(l, body)
            {
                (n, true)
            } else {
                continue;
            };
            if !minor.fraction.is_empty() || !minor.sign.is_empty() || minor.whole.len() > 2 {
                return Err(invalid());
            }
            (minor.whole.parse().map_err(|_| invalid())?, unqualified)
        };
        if f == 0 || f > 99 {
            return Err(invalid());
        }
        if unqualified {
            let Some(hint) = hint else {
                let mut field = context::field("currency");
                field
                    .allowed
                    .retain(|v| matches!(v.as_str(), "USD" | "EUR"));
                field.examples = field.allowed.clone();
                return Err(Fault::Ask(vec![field]));
            };
            if hint != c.code {
                continue;
            }
        }
        let n = Number::parse(&format!("{sign}0.{f:02}"), l, Mode::Source, false)?;
        if unqualified || same(l, &speak(l, &n, c, false)?, text) {
            return Ok((n, c));
        }
    }
    Err(invalid())
}

fn read(l: Locale, s: &str, hint: Option<&str>) -> Res<(Number, &'static Currency)> {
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
            if same(l, &speak(l, &n, c, false)?, &text) || same(l, &speak(l, &n, c, true)?, &text) {
                return Ok((n, c));
            }
        }
    }
    read_small(l, &text, hint)
}

pub(super) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let (mut n, c) = if job.reverse {
        read(l, source, job.opt("currency"))?
    } else {
        parse(job, source)?
    };
    job.set("currency", c.code)?;
    n.apply(job.mode);
    let value = format!("{} {}", n.canonical(), c.code);
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    let mut a = Answer::new(value, speak(l, &n, c, false)?);
    if n.whole == "0"
        && !n.is_zero()
        && !n.fraction.is_empty()
        && !(l == Locale::Zh && c.code == "CNY")
    {
        a.alt(crate::tr().full_amount(), speak(l, &n, c, true)?);
    }
    a.rule("currency.minor_two_digits");
    Ok(a)
}
