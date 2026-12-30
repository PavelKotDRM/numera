use crate::{
    engine::{Answer, Fault, Job, Res},
    number::unsigned,
    words::{self, Case, Gender, Gram, ru},
    *,
};

mod prose;
mod time;
pub(crate) use prose::in_text;

const EN_MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const RU_MONTHS: [&str; 12] = [
    "января",
    "февраля",
    "марта",
    "апреля",
    "мая",
    "июня",
    "июля",
    "августа",
    "сентября",
    "октября",
    "ноября",
    "декабря",
];

fn part(s: &str, min: usize, max: usize) -> Res<u32> {
    if !(min..=max).contains(&s.len()) {
        return Err(Fault::format(crate::tr().date_width()));
    }
    unsigned(s)?
        .parse()
        .map_err(|_| Fault::format(crate::tr().expected_number()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Date {
    year: u32,
    month: u32,
    day: u32,
}

impl Date {
    fn new(year: u32, month: u32, day: u32) -> Res<Self> {
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => 0,
        };
        if !(1..=9999).contains(&year) || day == 0 || day > days {
            return Err(Fault::format(crate::tr().invalid_date()));
        }
        Ok(Self { year, month, day })
    }
    fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn parse(job: &Job, source: &str) -> Res<Self> {
        if source.contains('年') {
            let (y, tail) = source
                .split_once('年')
                .ok_or_else(|| Fault::format(crate::tr().expected_year()))?;
            let (m, d) = tail
                .split_once('月')
                .ok_or_else(|| Fault::format(crate::tr().expected_month()))?;
            let d = d
                .strip_suffix('日')
                .ok_or_else(|| Fault::format(crate::tr().expected_day()))?;
            return Self::new(part(y, 4, 4)?, part(m, 1, 2)?, part(d, 1, 2)?);
        }
        let sep = if source.contains('-') {
            '-'
        } else if source.contains('.') {
            '.'
        } else {
            '/'
        };
        let mut p = source.splitn(3, sep);
        let mut next = || {
            p.next()
                .ok_or_else(|| Fault::format(crate::tr().expected_date()))
        };
        let (a, b, c) = (next()?, next()?, next()?);
        if sep == '-' {
            return Self::new(part(a, 4, 4)?, part(b, 2, 2)?, part(c, 2, 2)?);
        }
        if sep == '.' {
            return Self::new(part(c, 4, 4)?, part(b, 2, 2)?, part(a, 2, 2)?);
        }
        let (a, b, y) = (part(a, 1, 2)?, part(b, 1, 2)?, part(c, 4, 4)?);
        let dmy = Self::new(y, b, a);
        let mdy = Self::new(y, a, b);
        match job.opt("date_order") {
            Some("dmy") => dmy,
            Some("mdy") => mdy,
            _ => match (dmy, mdy) {
                (Ok(d), Ok(m)) if d != m => Err(Fault::ambiguous(
                    crate::tr().choose_date_order(),
                    vec![
                        Candidate::new(d.iso(), crate::tr().day_first()).with("date_order", "dmy"),
                        Candidate::new(m.iso(), crate::tr().month_first())
                            .with("date_order", "mdy"),
                    ],
                )),
                (Ok(d), _) | (_, Ok(d)) => Ok(d),
                (Err(e), _) => Err(e),
            },
        }
    }

    fn speak(self, l: Locale) -> Res<String> {
        self.speak_in(l, Case::Nom)
    }

    fn russian_day(self, case: Case) -> String {
        let day = ru::ordinal(
            self.day as usize,
            Gram {
                gender: Gender::N,
                case,
                ..Gram::default()
            },
        );
        format!("{day} {}", RU_MONTHS[self.month as usize - 1])
    }

    fn speak_in(self, l: Locale, case: Case) -> Res<String> {
        let i = self.month as usize - 1;
        Ok(match l.regional()?.family {
            Family::Russian => format!(
                "{} {} года",
                self.russian_day(case),
                ru::ordinal(self.year as usize, Gram::genitive())
            ),
            Family::American => format!(
                "{} {}, {}",
                EN_MONTHS[i],
                words::ordinal(l, self.day.into(), Gram::default())?,
                words::small(l, self.year)
            ),
            Family::Chinese => format!(
                "{}年{}月{}日",
                words::digits(l, &format!("{:04}", self.year), false)?,
                words::small(l, self.month),
                words::small(l, self.day)
            ),
        })
    }

    fn read(s: &str, l: Locale) -> Res<Self> {
        let text = words::normalize(l, s);
        let bad = || Fault::format(crate::tr().date_words());
        let d = match l.regional()?.family {
            Family::Russian => {
                let body = text.strip_suffix(" года").ok_or_else(bad)?;
                let (i, a, b) = RU_MONTHS
                    .iter()
                    .enumerate()
                    .find_map(|(i, m)| body.split_once(&format!(" {m} ")).map(|(a, b)| (i, a, b)))
                    .ok_or_else(bad)?;
                let day = ru::parse_ordinal(
                    a,
                    Some(Gram {
                        gender: Gender::N,
                        ..Gram::default()
                    }),
                )
                .ok_or_else(bad)?;
                let year = ru::parse_ordinal(b, Some(Gram::genitive())).ok_or_else(bad)?;
                Self::new(year as u32, i as u32 + 1, day as u32)?
            }
            Family::American => {
                let (m, tail) = text.split_once(' ').ok_or_else(bad)?;
                let i = EN_MONTHS
                    .iter()
                    .position(|v| v.eq_ignore_ascii_case(m))
                    .ok_or_else(bad)?;
                let (day, year) = tail.split_once(", ").ok_or_else(bad)?;
                let day = u32::try_from(words::parse_ordinal(l, day, None)?).map_err(|_| bad())?;
                Self::new(words::parse_small(l, year)?, i as u32 + 1, day)?
            }
            Family::Chinese => {
                let (year, tail) = text.split_once('年').ok_or_else(bad)?;
                let (month, d) = tail.split_once('月').ok_or_else(bad)?;
                let day = d.strip_suffix('日').ok_or_else(bad)?;
                Self::new(
                    part(&words::parse_digits(l, year, false)?, 4, 4)?,
                    words::parse_small(l, month)?,
                    words::parse_small(l, day)?,
                )?
            }
        };
        if words::normalize(l, &d.speak(l)?) != text {
            return Err(bad());
        }
        Ok(d)
    }
}

pub(crate) fn convert(job: &mut Job, s: &str) -> Res<Answer> {
    if job.kind == Kind::Time {
        return time::convert(job, s);
    }
    let date = if job.reverse {
        Date::read(s, job.lang)?
    } else {
        Date::parse(job, s)?
    };
    let mut a = Answer::new(date.iso(), date.speak(job.lang)?);
    a.rule("date.gregorian");
    Ok(a)
}
