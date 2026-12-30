//! Russian agreement. Never infer a declension from the spelling of an unknown noun.
use crate::{
    engine::{Fault, Job, Res},
    words::{Case, Gender, Gram, ru},
    *,
};

struct Noun {
    gender: Gender,
    animate: bool,
    singular: [&'static str; 6],
    plural: [&'static str; 6],
}

const NOUNS: [Noun; 5] = [
    Noun {
        gender: Gender::F,
        animate: false,
        singular: ["книга", "книги", "книге", "книгу", "книгой", "книге"],
        plural: ["книги", "книг", "книгам", "книги", "книгами", "книгах"],
    },
    Noun {
        gender: Gender::M,
        animate: false,
        singular: ["стол", "стола", "столу", "стол", "столом", "столе"],
        plural: ["столы", "столов", "столам", "столы", "столами", "столах"],
    },
    Noun {
        gender: Gender::N,
        animate: false,
        singular: ["окно", "окна", "окну", "окно", "окном", "окне"],
        plural: ["окна", "окон", "окнам", "окна", "окнами", "окнах"],
    },
    Noun {
        gender: Gender::M,
        animate: true,
        singular: ["кот", "кота", "коту", "кота", "котом", "коте"],
        plural: ["коты", "котов", "котам", "котов", "котами", "котах"],
    },
    Noun {
        gender: Gender::M,
        animate: true,
        singular: [
            "студент",
            "студента",
            "студенту",
            "студента",
            "студентом",
            "студенте",
        ],
        plural: [
            "студенты",
            "студентов",
            "студентам",
            "студентов",
            "студентами",
            "студентах",
        ],
    },
];

fn noun(job: &Job) -> Option<&'static Noun> {
    let name = job.opt("noun")?;
    NOUNS.iter().find(|n| n.singular[0] == name)
}

fn form(n: &Noun, num: u128, g: Gram, ordinal: bool) -> &'static str {
    let c = g.case as usize;
    if ordinal {
        return if g.plural { n.plural[c] } else { n.singular[c] };
    }
    if num == 0 || num.is_multiple_of(1000) {
        return n.plural[1];
    }
    let category = ru::category(num);
    if category == 0 {
        return n.singular[c];
    }
    if matches!(g.case, Case::Nom | Case::Acc) {
        if category == 1 && !(g.case == Case::Acc && g.animate && num <= 4) {
            n.singular[1]
        } else {
            n.plural[1]
        }
    } else {
        n.plural[c]
    }
}

pub fn resolve(job: &mut Job, num: u128) -> Res<Gram> {
    if job.lang != Locale::Ru {
        return Ok(Gram {
            liang: job.style("liang"),
            ..Gram::default()
        });
    }
    let ordinal = job.kind == Kind::Ordinal;
    let collective = job.form == Form::Collective;
    let with_noun = job.opt("noun").is_some() || job.opt("noun_form").is_some();
    let plural = job.opt("number") == Some("plural");
    let profile = job.opt("profile") == Some("citation");
    let known = noun(job);
    if profile && job.opt("case").is_none() {
        job.set("case", "nominative")?;
    }
    if !plural && let Some(n) = known {
        job.set("gender", n.gender.key())?;
    }
    if ordinal && profile && !plural {
        job.set("number", "singular")?;
    }
    let case = ru::CASES
        .into_iter()
        .find(|c| Some(c.key()) == job.opt("case"))
        .unwrap_or_default();
    let needs_gender = !collective
        && !plural
        && (ordinal
            || ru::category(num) == 0
            || (num % 10 == 2
                && num % 100 != 12
                && matches!(case, Case::Nom | Case::Acc)
                && !(num == 2 && case == Case::Acc && job.opt("animacy") == Some("animate"))));
    let mut missing = Vec::new();
    if (ordinal || with_noun || job.opt("gender").is_some()) && job.opt("case").is_none() {
        missing.push(context::field("case"));
    }
    if needs_gender
        && (ordinal || with_noun || job.opt("case").is_some())
        && job.opt("gender").is_none()
    {
        if profile && !with_noun {
            job.set("gender", "masculine")?;
        } else {
            missing.push(context::field("gender"));
        }
    }
    let gender = match job.opt("gender") {
        Some("feminine") => Gender::F,
        Some("neuter") => Gender::N,
        _ => Gender::M,
    };
    if case == Case::Acc {
        let matters = if ordinal {
            gender == Gender::M || plural
        } else {
            collective || (2..=4).contains(&num) || (ru::category(num) == 0 && gender == Gender::M)
        };
        if let Some(n) = known {
            job.set("animacy", if n.animate { "animate" } else { "inanimate" })?;
        } else if matters
            && job.opt("animacy").is_none()
            && !(needs_gender && job.opt("gender").is_none() && (ordinal || ru::category(num) == 0))
        {
            missing.push(context::field("animacy"));
        }
    }
    if job.opt("noun").is_some() && known.is_none() && job.opt("noun_form").is_none() {
        missing.push(context::field("noun_form"));
    }
    if !missing.is_empty() {
        return Err(Fault::Ask(missing));
    }
    let gram = Gram {
        case,
        gender,
        plural,
        animate: job.opt("animacy") == Some("animate"),
        liang: false,
    };
    if let Some(n) = known {
        job.set("noun_form", form(n, num, gram, ordinal))?;
    }
    Ok(gram)
}

pub fn attach(job: &Job, word: &str) -> String {
    if let Some(form) = job.opt("noun_form") {
        format!("{word} {form}")
    } else {
        word.to_owned()
    }
}

pub fn strip<'a>(job: &Job, text: &'a str) -> Res<&'a str> {
    if let Some(known) = noun(job) {
        for suffix in known.singular.iter().chain(known.plural.iter()) {
            if let Some(prefix) = text.strip_suffix(suffix).and_then(|s| s.strip_suffix(' ')) {
                return Ok(prefix);
            }
        }
        return Err(Fault::conflict("noun", crate::tr().noun_expected()));
    }
    if let Some(form) = job.opt("noun_form") {
        return text
            .strip_suffix(&words::normalize(job.lang, form))
            .and_then(|s| s.strip_suffix(' '))
            .ok_or_else(|| Fault::conflict("noun_form", crate::tr().noun_missing()));
    }
    if job.opt("noun").is_some() {
        return Err(context::ask("noun_form"));
    }
    Ok(text)
}

pub fn check_suffix(job: &Job, text: &str, body: &str) -> Res<()> {
    if words::normalize(job.lang, &attach(job, body)) != text {
        return Err(Fault::conflict("noun_form", crate::tr().noun_mismatch()));
    }
    Ok(())
}
