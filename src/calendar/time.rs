use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Zone {
    Utc,
    Offset { minus: bool, h: u32, m: u32 },
}

fn clock_error() -> Fault {
    Fault::format(crate::tr().invalid_time())
}
fn zone_error() -> Fault {
    Fault::format(crate::tr().invalid_zone())
}

impl Zone {
    fn offset(minus: bool, h: u32, m: u32) -> Res<Self> {
        if h > 14 || m >= 60 || (h == 14 && m != 0) {
            return Err(zone_error());
        }
        Ok(Self::Offset { minus, h, m })
    }
    fn parse(s: &str) -> Res<Self> {
        if s == "Z" || s == "UTC" {
            return Ok(Self::Utc);
        }
        let s = s.strip_prefix("UTC").unwrap_or(s);
        let rest = s.strip_prefix(['+', '-']).ok_or_else(zone_error)?;
        let (h, m) = rest.split_once(':').ok_or_else(zone_error)?;
        Self::offset(s.starts_with('-'), part(h, 2, 2)?, part(m, 2, 2)?)
    }
    fn canonical(self) -> String {
        match self {
            Self::Utc => "Z".into(),
            Self::Offset { minus, h, m } => {
                format!("{}{h:02}:{m:02}", if minus { "-" } else { "+" })
            }
        }
    }
    fn speak(self, l: Locale) -> Res<String> {
        Ok(match self {
            Self::Utc => "UTC".into(),
            Self::Offset { minus, h, m } => l.join(&[
                "UTC",
                words::sign(l, if minus { "-" } else { "+" }),
                &quantity(l, h, 0)?,
                &quantity(l, m, 1)?,
            ]),
        })
    }
    fn read(l: Locale, rest: &str) -> Res<Self> {
        if rest.is_empty() {
            return Ok(Self::Utc);
        }
        let (sign, tail) = words::split_sign(l, rest);
        if sign.is_empty() {
            return Err(zone_error());
        }
        let (h, rest) = read_quantity(l, tail, 0)?;
        let (m, rest) = read_quantity(l, rest, 1)?;
        if !rest.is_empty() {
            return Err(zone_error());
        }
        Self::offset(sign == "-", h, m)
    }
}

const RU: [[&str; 3]; 3] = [
    ["час", "часа", "часов"],
    ["минута", "минуты", "минут"],
    ["секунда", "секунды", "секунд"],
];
const EN: [[&str; 2]; 3] = [
    ["hour", "hours"],
    ["minute", "minutes"],
    ["second", "seconds"],
];
const ZH: [&str; 3] = ["小时", "分钟", "秒"];

fn quantity(l: Locale, n: u32, k: usize) -> Res<String> {
    let g = if k == 0 { Gram::default() } else { Gram::fem() };
    let name = match l.regional()?.family {
        Family::Russian => RU[k][ru::category(n.into())],
        Family::American => EN[k][usize::from(n != 1)],
        Family::Chinese => ZH[k],
    };
    let word = if l == Locale::Zh && n == 2 {
        "两".into()
    } else {
        words::small_gram(l, n, g)
    };
    Ok(l.join(&[&word, name]))
}

fn read_quantity(l: Locale, s: &str, k: usize) -> Res<(u32, &str)> {
    let suffixes: &[&str] = match l.regional()?.family {
        Family::Russian => &RU[k],
        Family::American => &EN[k],
        Family::Chinese => &ZH[k..=k],
    };
    for &suffix in suffixes {
        let term = if l == Locale::Zh {
            suffix.into()
        } else {
            format!(" {suffix}")
        };
        if let Some((head, tail)) = s.split_once(&term) {
            if l != Locale::Zh && !tail.is_empty() && !tail.starts_with(' ') {
                continue;
            }
            let n = words::parse_small(l, head)?;
            if words::normalize(l, &quantity(l, n, k)?) == format!("{head}{term}") {
                return Ok((n, tail.trim_start()));
            }
        }
    }
    Err(clock_error())
}

#[derive(Clone, Copy)]
struct Time {
    h: u32,
    m: u32,
    s: Option<u32>,
    period: bool,
    zone: Option<Zone>,
}

fn period_name(l: Locale, pm: bool) -> Res<&'static str> {
    Ok(l.regional()?.periods[usize::from(pm)])
}

fn hour(h: u32, pm: Option<bool>) -> Res<u32> {
    if let Some(pm) = pm {
        if !(1..=12).contains(&h) {
            return Err(clock_error());
        }
        Ok(h % 12 + 12 * u32::from(pm))
    } else if h < 24 {
        Ok(h)
    } else {
        Err(clock_error())
    }
}

impl Time {
    fn parse(s: &str) -> Res<Self> {
        let at = s.find("UTC").or_else(|| s.find(['Z', '+', '-']));
        let (body, zone) = if let Some(i) = at {
            (&s[..i], Some(Zone::parse(&s[i..])?))
        } else {
            (s, None)
        };
        let body = body.trim_end();
        let (body, pm) = if let Some(t) = body
            .strip_suffix(" AM")
            .or_else(|| body.strip_suffix(" am"))
        {
            (t, Some(false))
        } else if let Some(t) = body
            .strip_suffix(" PM")
            .or_else(|| body.strip_suffix(" pm"))
        {
            (t, Some(true))
        } else {
            (body, None)
        };
        let mut p = body.split(':');
        let h = hour(
            part(
                p.next().ok_or_else(clock_error)?,
                if pm.is_some() { 1 } else { 2 },
                2,
            )?,
            pm,
        )?;
        let m = part(p.next().ok_or_else(clock_error)?, 2, 2)?;
        let s = p.next().map(|x| part(x, 2, 2)).transpose()?;
        if p.next().is_some() || m >= 60 || s.is_some_and(|s| s >= 60) {
            return Err(clock_error());
        }
        Ok(Self {
            h,
            m,
            s,
            period: pm.is_some(),
            zone,
        })
    }

    fn canonical(&self) -> String {
        let mut s = format!("{:02}:{:02}", self.h, self.m);
        if let Some(sec) = self.s {
            s.push_str(&format!(":{sec:02}"));
        }
        if let Some(z) = self.zone {
            s.push_str(&z.canonical());
        }
        s
    }

    fn speak(&self, l: Locale) -> Res<String> {
        let period = if self.period {
            period_name(l, self.h >= 12)?
        } else {
            ""
        };
        let h = if self.period {
            (self.h + 11) % 12 + 1
        } else {
            self.h
        };
        let zone = self
            .zone
            .map(|z| z.speak(l))
            .transpose()?
            .unwrap_or_default();
        Ok(if l == Locale::Zh {
            let hh = if h == 2 {
                "两".into()
            } else {
                words::small(l, h)
            };
            let two = |n| {
                if (1..=9).contains(&n) {
                    format!("零{}", words::small(l, n))
                } else {
                    words::small(l, n)
                }
            };
            let minutes = if self.m == 0 && self.s.is_none() {
                "整".into()
            } else {
                format!("{}分", two(self.m))
            };
            let seconds = self.s.map(|s| format!("{}秒", two(s))).unwrap_or_default();
            format!("{period}{hh}点{minutes}{seconds}{zone}")
        } else {
            l.join(&[
                &quantity(l, h, 0)?,
                &quantity(l, self.m, 1)?,
                &self
                    .s
                    .map(|n| quantity(l, n, 2))
                    .transpose()?
                    .unwrap_or_default(),
                period,
                &zone,
            ])
        })
    }

    fn read(l: Locale, s: &str) -> Res<Self> {
        let text = words::normalize(l, s);
        let (mut body, zone) = if let Some((body, z)) = text.split_once("utc") {
            (body.trim_end(), Some(Zone::read(l, z.trim_start())?))
        } else {
            (text.as_str(), None)
        };
        let mut pm = None;
        for after in [true, false] {
            let period = period_name(l, after)?.to_lowercase();
            let rest = if l == Locale::Zh {
                body.strip_prefix(&period)
            } else {
                body.strip_suffix(&period)
            };
            if let Some(time) = rest {
                body = time.trim();
                pm = Some(after);
                break;
            }
        }
        let (h, m, s) = if l == Locale::Zh {
            let (h, rest) = body.split_once('点').ok_or_else(clock_error)?;
            let h = words::parse_small(l, h)?;
            if rest == "整" {
                (h, 0, None)
            } else {
                let (m, s) = rest.split_once('分').ok_or_else(clock_error)?;
                let sec = if s.is_empty() {
                    None
                } else {
                    Some(words::parse_small(
                        l,
                        s.strip_suffix('秒').ok_or_else(clock_error)?,
                    )?)
                };
                (h, words::parse_small(l, m)?, sec)
            }
        } else {
            let (h, tail) = read_quantity(l, body, 0)?;
            let (m, tail) = read_quantity(l, tail, 1)?;
            let sec = if tail.is_empty() {
                None
            } else {
                let (s, end) = read_quantity(l, tail, 2)?;
                if !end.is_empty() {
                    return Err(clock_error());
                }
                Some(s)
            };
            (h, m, sec)
        };
        let t = Self {
            h: hour(h, pm)?,
            m,
            s,
            period: pm.is_some(),
            zone,
        };
        if m >= 60 || s.is_some_and(|s| s >= 60) || words::normalize(l, &t.speak(l)?) != text {
            return Err(clock_error());
        }
        Ok(t)
    }
}

pub(super) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let mut time = if job.reverse {
        Time::read(job.lang, source)?
    } else {
        Time::parse(source)?
    };
    if let Some(zone) = job.opt("timezone") {
        let z =
            Zone::parse(zone).map_err(|_| Fault::invalid("timezone", crate::tr().zone_field()))?;
        if time.zone.is_some_and(|orig| orig != z) {
            return Err(Fault::conflict("timezone", crate::tr().zone_mismatch()));
        }
        time.zone = Some(z);
    }
    if let Some(clock) = job.opt("clock") {
        if job.reverse && (clock == "h12") != time.period {
            return Err(Fault::conflict("clock", crate::tr().clock_mismatch()));
        }
        time.period = clock == "h12";
    }
    let mut a = Answer::new(time.canonical(), time.speak(job.lang)?);
    a.rule(if time.period { "time.h12" } else { "time.h24" });
    Ok(a)
}
