use crate::{
    engine::{Answer, Fault, Job, Res},
    number::{Number, unpad},
    numeric::{decimal, last_two},
    words::{self, Gram, ru},
    *,
};

#[derive(Clone, Copy)]
struct Name {
    ru: [&'static str; 3],
    feminine: bool,
    en: [&'static str; 2],
    zh: &'static str,
}

macro_rules! name {
    ($a:literal,$b:literal,$c:literal,$one:literal,$many:literal,$zh:literal) => {
        Name {
            ru: [$a, $b, $c],
            feminine: false,
            en: [$one, $many],
            zh: $zh,
        }
    };
    (f $a:literal,$b:literal,$c:literal,$one:literal,$many:literal,$zh:literal) => {
        Name {
            feminine: true,
            ..name!($a, $b, $c, $one, $many, $zh)
        }
    };
}

impl Name {
    fn say(&self, l: Locale, n: &Number) -> Res<String> {
        let g = if self.feminine {
            Gram::fem()
        } else {
            Gram::default()
        };
        let digits = if l == Locale::Zh && n.whole == "2" && n.fraction.is_empty() {
            format!("{}两", words::sign(l, n.sign))
        } else {
            decimal::speak(l, n, false, g)?
        };
        let suffix = match l.regional()?.family {
            Family::Russian if !n.fraction.is_empty() => self.ru_decimal(),
            Family::Russian => self.ru[ru::category(last_two(&n.whole).into())],
            Family::American => {
                self.en[usize::from(unpad(&n.whole) != "1" || !n.fraction.is_empty())]
            }
            Family::Chinese => self.zh,
        };
        Ok(l.join(&[&digits, suffix]))
    }

    fn ru_decimal(&self) -> &'static str {
        match self.ru[0] {
            "квадратный метр" => "квадратного метра",
            "кубический метр" => "кубического метра",
            _ => self.ru[1],
        }
    }

    fn names(&self, l: Locale) -> Res<Vec<&'static str>> {
        Ok(match l.regional()?.family {
            Family::Russian => vec![self.ru[0], self.ru[1], self.ru[2], self.ru_decimal()],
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
                && self.feminine
                && !prefix.contains(" цел")
                && !prefix.contains(" точка ")
                && !prefix.contains(" запятая ")
            {
                let (sign, body) = words::split_sign(l, prefix);
                let d = words::parse_card(l, body, Some(Gram::fem()))?;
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

mod money;
struct Unit {
    code: &'static str,
    alias: &'static str,
    name: Name,
}
const UNITS: [Unit; 17] = [
    Unit {
        code: "m",
        alias: "м",
        name: name!("метр", "метра", "метров", "meter", "meters", "米"),
    },
    Unit {
        code: "km",
        alias: "км",
        name: name!(
            "километр",
            "километра",
            "километров",
            "kilometer",
            "kilometers",
            "千米"
        ),
    },
    Unit {
        code: "cm",
        alias: "см",
        name: name!(
            "сантиметр",
            "сантиметра",
            "сантиметров",
            "centimeter",
            "centimeters",
            "厘米"
        ),
    },
    Unit {
        code: "mm",
        alias: "мм",
        name: name!(
            "миллиметр",
            "миллиметра",
            "миллиметров",
            "millimeter",
            "millimeters",
            "毫米"
        ),
    },
    Unit {
        code: "kg",
        alias: "кг",
        name: name!(
            "килограмм",
            "килограмма",
            "килограммов",
            "kilogram",
            "kilograms",
            "千克"
        ),
    },
    Unit {
        code: "g",
        alias: "г",
        name: name!("грамм", "грамма", "граммов", "gram", "grams", "克"),
    },
    Unit {
        code: "L",
        alias: "л",
        name: name!("литр", "литра", "литров", "liter", "liters", "升"),
    },
    Unit {
        code: "s",
        alias: "с",
        name: name!(f "секунда","секунды","секунд","second","seconds","秒"),
    },
    Unit {
        code: "min",
        alias: "мин",
        name: name!(f "минута","минуты","минут","minute","minutes","分钟"),
    },
    Unit {
        code: "h",
        alias: "ч",
        name: name!("час", "часа", "часов", "hour", "hours", "小时"),
    },
    Unit {
        code: "°C",
        alias: "°C",
        name: name!(
            "градус Цельсия",
            "градуса Цельсия",
            "градусов Цельсия",
            "degree Celsius",
            "degrees Celsius",
            "摄氏度"
        ),
    },
    Unit {
        code: "m²",
        alias: "м²",
        name: name!(
            "квадратный метр",
            "квадратных метра",
            "квадратных метров",
            "square meter",
            "square meters",
            "平方米"
        ),
    },
    Unit {
        code: "m³",
        alias: "м³",
        name: name!(
            "кубический метр",
            "кубических метра",
            "кубических метров",
            "cubic meter",
            "cubic meters",
            "立方米"
        ),
    },
    Unit {
        code: "km/h",
        alias: "км/ч",
        name: name!(
            "километр в час",
            "километра в час",
            "километров в час",
            "kilometer per hour",
            "kilometers per hour",
            "千米每小时"
        ),
    },
    Unit {
        code: "m/s",
        alias: "м/с",
        name: name!(
            "метр в секунду",
            "метра в секунду",
            "метров в секунду",
            "meter per second",
            "meters per second",
            "米每秒"
        ),
    },
    Unit {
        code: "m/s²",
        alias: "м/с²",
        name: name!(
            "метр в секунду в квадрате",
            "метра в секунду в квадрате",
            "метров в секунду в квадрате",
            "meter per second squared",
            "meters per second squared",
            "米每二次方秒"
        ),
    },
    Unit {
        code: "kg/m³",
        alias: "кг/м³",
        name: name!(
            "килограмм на кубический метр",
            "килограмма на кубический метр",
            "килограммов на кубический метр",
            "kilogram per cubic meter",
            "kilograms per cubic meter",
            "千克每立方米"
        ),
    },
];

fn unit(job: &mut Job, source: &str) -> Res<Answer> {
    let l = job.lang;
    let (mut n, u) = if job.reverse {
        let t = words::normalize(l, source);
        let mut found = Vec::new();
        for u in &UNITS {
            if let Ok(n) = u.name.parse(l, &t) {
                found.push((n, u));
            }
        }
        if found.len() > 1 {
            if let Some(unit) = job.opt("unit") {
                found.retain(|(_, u)| u.code == unit);
                if found.is_empty() {
                    return Err(Fault::conflict("unit", crate::tr().unit_mismatch()));
                }
            } else {
                return Err(Fault::ambiguous(
                    crate::tr().ambiguous_unit(),
                    found
                        .iter()
                        .map(|(n, u)| {
                            Candidate::new(
                                format!("{} {}", n.canonical(), u.code),
                                crate::tr().unit_candidate(u.name.zh),
                            )
                            .with("unit", u.code)
                        })
                        .collect(),
                ));
            }
        }
        found
            .pop()
            .ok_or_else(|| Fault::format(crate::tr().invalid_unit()))?
    } else {
        let text = source.replace("^2", "²").replace("^3", "³");
        let suffix = UNITS
            .iter()
            .flat_map(|u| [u.code, u.alias].into_iter().map(move |a| (a, u)))
            .filter(|(a, _)| text.ends_with(a))
            .max_by_key(|(a, _)| a.len());
        let (num, u) = if let Some((a, u)) = suffix {
            (text[..text.len() - a.len()].trim_end(), Some(u))
        } else {
            if text.chars().any(|c| c.is_alphabetic() || c == '°') {
                return Err(Fault::unsupported(crate::tr().unknown_unit()));
            }
            (
                text.as_str(),
                UNITS.iter().find(|u| Some(u.code) == job.opt("unit")),
            )
        };
        let n = Number::parse(num, l, Mode::Source, false)?;
        (n, u.ok_or_else(|| context::ask("unit"))?)
    };
    job.set("unit", u.code)?;
    n.apply(job.mode);
    let value = format!("{} {}", n.canonical(), u.code);
    if job.reverse || job.form == Form::Numeric {
        return Ok(Answer::value(value));
    }
    Ok(Answer::new(value, u.name.say(l, &n)?))
}

pub(crate) fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    if job.kind == Kind::Unit {
        unit(job, source)
    } else {
        money::convert(job, source)
    }
}
