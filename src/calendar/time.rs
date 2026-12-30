use super::*;

mod english;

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
            Self::Offset { minus, h, m } => {
                let hours = if h > 0 || m == 0 {
                    quantity(l, h, 0)?
                } else {
                    String::new()
                };
                let minutes = if m > 0 {
                    quantity(l, m, 1)?
                } else {
                    String::new()
                };
                l.join(&[
                    "UTC",
                    words::sign(l, if minus { "-" } else { "+" }),
                    &hours,
                    &minutes,
                ])
            }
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
        let (h, rest) = read_quantity(l, tail, 0).unwrap_or((0, tail));
        let (m, rest) = if rest.is_empty() && !tail.is_empty() {
            (0, "")
        } else {
            read_quantity(l, rest, 1)?
        };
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
    inflected_quantity(l, n, k, Case::Nom)
}

fn inflected_quantity(l: Locale, n: u32, k: usize, case: Case) -> Res<String> {
    let mut g = if k == 0 { Gram::default() } else { Gram::fem() };
    g.case = case;
    let name = match l.regional()?.family {
        Family::Russian => {
            let category = ru::category(n.into());
            match (case, category) {
                (Case::Acc, 0) => ["час", "минуту", "секунду"][k],
                (Case::Gen, 0) => RU[k][1],
                (Case::Gen, _) => RU[k][2],
                (Case::Dat, 0) => ["часу", "минуте", "секунде"][k],
                (Case::Dat, _) => ["часам", "минутам", "секундам"][k],
                _ => RU[k][category],
            }
        }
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

// Boundaries in everyday speech vary. These ranges supply consistent,
// reversible labels for the twelve-hour option.
fn period_name(l: Locale, h: u32) -> Res<&'static str> {
    Ok(match (l, h) {
        (Locale::Ru, 0..=4) => "ночи",
        (Locale::Ru, 5..=11) => "утра",
        (Locale::Ru, 12..=17) => "дня",
        (Locale::Ru, _) => "вечера",
        (Locale::Zh, 0) => "午夜",
        (Locale::Zh, 1..=5) => "凌晨",
        (Locale::Zh, 12) => "中午",
        (Locale::Zh, 18..=23) => "晚上",
        _ => l.regional()?.periods[usize::from(h >= 12)],
    })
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
        let numeric = s.to_ascii_uppercase().replace('：', ":");
        let s = numeric.as_str();
        let at = s.find("UTC").or_else(|| s.find(['Z', '+', '-']));
        let (body, zone) = if let Some(i) = at {
            (&s[..i], Some(Zone::parse(&s[i..])?))
        } else {
            (s, None)
        };
        let body = body.trim_end();
        let (body, pm) = [("AM", false), ("A.M.", false), ("PM", true), ("P.M.", true)]
            .into_iter()
            .find_map(|(name, pm)| body.strip_suffix(name).map(|t| (t.trim_end(), Some(pm))))
            .unwrap_or((body, None));
        let mut p = body.split(':');
        let h = hour(part(p.next().ok_or_else(clock_error)?, 1, 2)?, pm)?;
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

    fn hour12(&self) -> u32 {
        (self.h + 11) % 12 + 1
    }

    fn clock(&self, l: Locale, legacy: bool) -> Res<String> {
        self.clock_in(l, legacy, Case::Nom)
    }

    fn clock_in(&self, l: Locale, legacy: bool, case: Case) -> Res<String> {
        if l == Locale::En && !legacy {
            return english::clock(self);
        }
        let period = if !self.period {
            ""
        } else if legacy {
            l.regional()?.periods[usize::from(self.h >= 12)]
        } else {
            period_name(l, self.h)?
        };
        let h = if self.period { self.hour12() } else { self.h };
        if l == Locale::Zh {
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
            return Ok(format!("{period}{hh}点{minutes}{seconds}"));
        }
        let full_hour = self.m == 0 && self.s.is_none();
        if self.period && full_hour && !legacy && self.h.is_multiple_of(12) {
            return Ok(match (self.h, case) {
                (0, Case::Dat | Case::Gen) => "полуночи",
                (0, _) => "полночь",
                (_, Case::Dat) => "полудню",
                (_, Case::Gen) => "полудня",
                _ => "полдень",
            }
            .into());
        }
        let hours = if !legacy && self.period && h == 1 {
            match case {
                Case::Gen => "часа",
                Case::Dat => "часу",
                _ => "час",
            }
            .into()
        } else {
            inflected_quantity(l, h, 0, case)?
        };
        let minutes = if full_hour && !legacy {
            String::new()
        } else {
            inflected_quantity(l, self.m, 1, case)?
        };
        let seconds = self
            .s
            .map(|s| inflected_quantity(l, s, 2, case))
            .transpose()?
            .unwrap_or_default();
        Ok(l.join(&[&hours, &minutes, &seconds, period]))
    }

    fn speak(&self, l: Locale, case: Case) -> Res<String> {
        let zone = self
            .zone
            .map(|z| z.speak(l))
            .transpose()?
            .unwrap_or_default();
        Ok(l.join(&[self.clock_in(l, false, case)?, zone]))
    }

    fn read_clock(l: Locale, mut body: &str) -> Res<Self> {
        if l == Locale::En && !body.contains(" hour") {
            return english::read(body);
        }
        if l == Locale::Ru && matches!(body, "полночь" | "полдень") {
            return Ok(Self {
                h: if body == "полночь" { 0 } else { 12 },
                m: 0,
                s: None,
                period: true,
                zone: None,
            });
        }
        let mut pm = None;
        let old = l.regional()?.periods;
        let names: &[(&str, bool)] = match l {
            Locale::Ru => &[
                ("ночи", false),
                ("утра", false),
                ("дня", true),
                ("вечера", true),
            ],
            Locale::Zh => &[
                ("午夜", false),
                ("凌晨", false),
                ("中午", true),
                ("晚上", true),
            ],
            _ => &[],
        };
        // Accept previous releases' literal AM and PM labels as well.
        for (name, after) in names
            .iter()
            .copied()
            .chain([(old[0], false), (old[1], true)])
        {
            let period = name.to_lowercase();
            let rest = if l == Locale::Zh {
                body.strip_prefix(&period)
            } else {
                body.strip_suffix(&period).and_then(|s| s.strip_suffix(' '))
            };
            if let Some(time) = rest {
                body = time;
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
            let (h, tail) = if l == Locale::Ru
                && let Some(tail) = body.strip_prefix("час")
            {
                (1, tail.trim_start())
            } else {
                read_quantity(l, body, 0)?
            };
            let (m, tail) = if tail.is_empty() {
                (0, "")
            } else {
                read_quantity(l, tail, 1)?
            };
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
        Ok(Self {
            h: hour(h, pm)?,
            m,
            s,
            period: pm.is_some(),
            zone: None,
        })
    }

    fn read(l: Locale, source: &str) -> Res<Self> {
        let mut text = words::normalize(l, source);
        if l == Locale::En {
            text = text
                .replace("a.m.", "am")
                .replace("p.m.", "pm")
                .replace(" o'clock ", " ")
                .replace(" o’clock ", " ");
        }
        let (body, zone) = if let Some((body, z)) = text.split_once("utc") {
            (body.trim_end(), Some(Zone::read(l, z.trim_start())?))
        } else {
            (text.as_str(), None)
        };
        let alias;
        let body = match l {
            Locale::En if body == "twelve am" => "midnight",
            Locale::En if body == "twelve pm" => "noon",
            Locale::Ru if body == "час" => "один час",
            Locale::Ru if let Some(h) = body.strip_suffix(" ноль-ноль") => {
                let n = words::parse_small(l, h)?;
                if n >= 24 || words::normalize(l, &words::small(l, n)) != h {
                    return Err(clock_error());
                }
                alias = quantity(l, n, 0)?;
                &alias
            }
            Locale::Zh
                if body.ends_with("点半")
                    || body.ends_with("点一刻")
                    || body.ends_with("点三刻") =>
            {
                alias = body
                    .replace("点半", "点三十分")
                    .replace("点一刻", "点十五分")
                    .replace("点三刻", "点四十五分");
                &alias
            }
            _ => body,
        };
        let mut t = Self::read_clock(l, body)?;
        if t.m >= 60 || t.s.is_some_and(|s| s >= 60) {
            return Err(clock_error());
        }
        let valid = words::normalize(l, &t.clock(l, false)?) == body
            || words::normalize(l, &t.clock(l, true)?) == body;
        if !valid {
            return Err(clock_error());
        }
        t.zone = zone;
        Ok(t)
    }
}

pub(super) fn in_text(l: Locale, source: &str, case: Case) -> Res<String> {
    let mut time = Time::parse(source)?;
    time.period |= l == Locale::En;
    time.speak(l, case)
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
    } else if !job.reverse && job.lang == Locale::En {
        time.period = true;
    }
    let mut a = Answer::new(time.canonical(), time.speak(job.lang, Case::Nom)?);
    a.rule(if time.period { "time.h12" } else { "time.h24" });
    Ok(a)
}
