use crate::{
    engine::{Fault, Job, Res},
    *,
};

const GENDERS: &[&str] = &["masculine", "feminine", "neuter"];
const CASES: &[&str] = &[
    "nominative",
    "genitive",
    "dative",
    "accusative",
    "instrumental",
    "prepositional",
];
const ANIMACY: &[&str] = &["animate", "inanimate"];
pub(crate) const MONEY: &[&str] = &["RUB", "USD", "EUR", "CNY"];
pub(crate) const UNITS: &[&str] = &[
    "m", "km", "cm", "mm", "kg", "g", "L", "s", "min", "h", "°C", "m²", "m³", "km/h", "m/s",
    "m/s²", "kg/m³",
];

pub(crate) fn field(key: &str) -> FieldRequest {
    let (why, values, example): (&str, &[&str], &str) = match key {
        "gender" => (crate::tr().ask_gender(), GENDERS, "feminine"),
        "case" => (crate::tr().ask_case(), CASES, "nominative"),
        "number" => (crate::tr().ask_number(), &["singular", "plural"], "plural"),
        "animacy" => (crate::tr().ask_animacy(), ANIMACY, "inanimate"),
        "noun" => (crate::tr().ask_noun(), &[], "книга"),
        "noun_form" => (crate::tr().ask_noun_form(), &[], "тетради"),
        "profile" => (crate::tr().ask_profile(), &["citation"], "citation"),
        "calendar" => (crate::tr().ask_calendar(), &["gregorian"], "gregorian"),
        "date_order" => (crate::tr().ask_date_order(), &["dmy", "mdy"], "dmy"),
        "clock" => (crate::tr().ask_clock(), &["h12", "h24"], "h24"),
        "timezone" => (crate::tr().ask_timezone(), &[], "+03:00"),
        "currency" => (crate::tr().ask_currency(), MONEY, "RUB"),
        "unit" => (crate::tr().ask_unit(), UNITS, "km/h"),
        "purpose" => (crate::tr().ask_purpose(), &["code", "phone"], "phone"),
        "pronunciation" => (
            crate::tr().ask_pronunciation(),
            &["letters", "literal"],
            "letters",
        ),
        "style" => (
            crate::tr().ask_style(),
            &["standard", "spaced", "liang", "legacy"],
            "standard",
        ),
        _ => (crate::tr().unknown_parameter(), &[], ""),
    };
    FieldRequest {
        field: key.into(),
        reason: why.into(),
        allowed: values.iter().map(|s| s.to_string()).collect(),
        examples: vec![example.into()],
    }
}

pub(crate) fn ask(key: &str) -> Fault {
    Fault::Ask(vec![field(key)])
}

/// Field descriptions for dynamic clients. Required subsets are decided after parsing.
pub fn context_fields(kind: Kind, locale: Locale, form: Form) -> Vec<FieldRequest> {
    (locale.pack().rules.fields)(kind, locale, form)
}

pub(crate) fn standard_fields(kind: Kind, locale: Locale, form: Form) -> Vec<FieldRequest> {
    use Kind::*;
    if form.notation().is_some() {
        return Vec::new();
    }
    let kind = if kind == Integer && matches!(form, Form::Mixed | Form::Ordinal) {
        Ordinal
    } else {
        kind
    };
    let keys: &[&str] = match kind {
        Date => &["calendar", "date_order"],
        Time => &["clock", "timezone"],
        Currency => &["currency"],
        Unit => &["unit"],
        Code => &["purpose"],
        Identifier => &["pronunciation"],
        Expression if form != Form::Evaluate => &["pronunciation"],
        _ if matches!(form, Form::Digits | Form::Numeric) => &[],
        Integer if form == Form::Collective && locale == Locale::Ru => &["case", "animacy"],
        Integer if locale == Locale::Ru => {
            &["case", "gender", "animacy", "noun", "noun_form", "profile"]
        }
        Ordinal if locale == Locale::Ru => &[
            "case",
            "gender",
            "number",
            "animacy",
            "noun",
            "noun_form",
            "profile",
            "style",
        ],
        Integer | Ordinal if locale == Locale::En && form != Form::Mixed => &["style"],
        Integer if locale == Locale::Zh => &["style"],
        _ => &[],
    };
    keys.iter()
        .filter(|&&key| !(key == "style" && locale == Locale::Ru && form != Form::Mixed))
        .map(|&key| {
            let mut f = field(key);
            if key == "style"
                && let Some(regional) = &locale.pack().regional
            {
                f.allowed = vec!["standard".into(), regional.style.into()];
            }
            f
        })
        .collect()
}

pub(crate) fn validate(job: &Job) -> Res<()> {
    if job.ctx.is_empty() {
        return Ok(());
    }
    let fields = context_fields(job.kind, job.lang, job.form);
    for (key, value) in &job.ctx {
        let f = fields.iter().find(|f| f.field == *key).ok_or_else(|| {
            Fault::invalid(
                key,
                crate::tr().invalid_field(key, job.lang, job.kind, job.form),
            )
        })?;
        if value.trim().is_empty()
            || value.trim() != value
            || value.chars().any(char::is_control)
            || (!f.allowed.is_empty() && !f.allowed.contains(value))
        {
            let hint = if f.allowed.is_empty() {
                crate::tr().field_example(f.examples.join(", "))
            } else {
                crate::tr().allowed_values(f.allowed.join(", "))
            };
            return Err(Fault::invalid(key, format!("{}. {hint}", f.reason)));
        }
    }
    if job.opt("gender").is_some() && job.opt("number") == Some("plural") {
        return Err(Fault::conflict("gender", crate::tr().plural_gender()));
    }
    if job.opt("animacy").is_some() && job.opt("case") != Some("accusative") {
        return Err(Fault::conflict("animacy", crate::tr().animacy_case()));
    }
    Ok(())
}
