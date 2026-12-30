use crate::{
    engine::{Answer, Fault, Job, Res},
    number::{Number, unpad},
    numeric::{decimal, last_two},
    words::{self, Gender, Gram, ru},
    *,
};

#[derive(Clone, Copy)]
struct Name<'a> {
    ru: [&'a str; 3],
    gender: Gender,
    genitive: &'a str,
    en: [&'a str; 2],
    zh: &'a str,
}

macro_rules! name {
    ($a:literal,$b:literal,$c:literal,$one:literal,$many:literal,$zh:literal) => {
        Name {
            ru: [$a, $b, $c],
            gender: Gender::M,
            genitive: $b,
            en: [$one, $many],
            zh: $zh,
        }
    };
    (f $a:literal,$b:literal,$c:literal,$one:literal,$many:literal,$zh:literal) => {
        Name {
            gender: Gender::F,
            ..name!($a, $b, $c, $one, $many, $zh)
        }
    };
}

impl<'a> Name<'a> {
    fn say(&self, l: Locale, n: &Number) -> Res<String> {
        let g = Gram {
            gender: self.gender,
            ..Default::default()
        };
        let digits = if l == Locale::Zh && n.whole == "2" && n.fraction.is_empty() {
            format!("{}两", words::sign(l, n.sign))
        } else {
            decimal::speak(l, n, false, g)?
        };
        let suffix = match l.regional()?.family {
            Family::Russian if !n.fraction.is_empty() => self.genitive,
            Family::Russian => self.ru[ru::category(last_two(&n.whole).into())],
            Family::American => {
                self.en[usize::from(unpad(&n.whole) != "1" || !n.fraction.is_empty())]
            }
            Family::Chinese => self.zh,
        };
        Ok(l.join(&[&digits, suffix]))
    }

    fn names(&self, l: Locale) -> Res<Vec<&'a str>> {
        Ok(match l.regional()?.family {
            Family::Russian => vec![self.ru[0], self.ru[1], self.ru[2], self.genitive],
            Family::American => self.en.to_vec(),
            Family::Chinese => vec![self.zh],
        })
    }

    fn parse(&self, l: Locale, s: &str) -> Res<Number> {
        for name in self.names(l)? {
            let suffix = words::normalize(l, name);
            let Some(prefix) = s.strip_suffix(&suffix) else {
                continue;
            };
            if l != Locale::Zh && !prefix.ends_with(' ') {
                continue;
            }
            let prefix = prefix.trim_end();
            let n = if l == Locale::Ru
                && self.gender != Gender::M
                && !prefix.contains(" цел")
                && !prefix.contains(" точка ")
                && !prefix.contains(" запятая ")
            {
                let (sign, body) = words::split_sign(l, prefix);
                let d = words::parse_card(
                    l,
                    body,
                    Some(Gram {
                        gender: self.gender,
                        ..Default::default()
                    }),
                )?;
                Number::parse(&format!("{sign}{d}"), l, Mode::Source, true)?
            } else {
                decimal::read(l, prefix, Mode::Source, false)?
            };
            let expected = words::normalize(l, &self.say(l, &n)?);
            // The numeric grammar already checked the positions of 两. In
            // 两千米, both 两 千米 and 两千 米 must survive agreement checks.
            if expected == s
                || (l == Locale::Zh && expected.replace('两', "二") == s.replace('两', "二"))
            {
                return Ok(n);
            }
        }
        Err(Fault::format(crate::tr().unit_agreement()))
    }
}

pub(crate) mod angle;
mod compound;
mod lexicon;
mod money;
mod quantity;
mod search;
mod units;
pub(crate) use lexicon::Unit;
pub use lexicon::{UnitInfo, units};
pub(crate) use quantity::number_prefix;
pub use search::{search_units, unit_page};
pub(crate) use units::{in_text, standalone};

pub(crate) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    if job.kind == Kind::Unit {
        units::convert(job, source)
    } else {
        money::convert(job, source)
    }
}
