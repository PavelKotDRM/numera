use crate::{Direction, Form, Kind, Locale, Request, Section};

pub fn section(s: Section) -> &'static str {
    let t = crate::tr();
    match s {
        Section::Text => t.kind_text(),
        Section::Markings => t.kind_marking(),
        Section::Numbers => t.section_numbers(),
        Section::Measurements => t.section_measurements(),
        Section::Calendar => t.section_calendar(),
        Section::Codes => t.section_codes(),
        Section::Mathematics => t.section_math(),
    }
}

pub fn kind(k: Kind) -> &'static str {
    match k {
        Kind::Integer => crate::tr().kind_integer(),
        Kind::Decimal => crate::tr().kind_decimal(),
        Kind::Ordinal => crate::tr().kind_ordinal(),
        Kind::Fraction => crate::tr().kind_fraction(),
        Kind::MixedFraction => crate::tr().kind_mixed(),
        Kind::Percent => crate::tr().kind_percent(),
        Kind::Ratio => crate::tr().kind_ratio(),
        Kind::Power => crate::tr().kind_power(),
        Kind::Scientific => crate::tr().kind_scientific(),
        Kind::Date => crate::tr().kind_date(),
        Kind::Time => crate::tr().kind_time(),
        Kind::Currency => crate::tr().kind_currency(),
        Kind::Unit => crate::tr().kind_unit(),
        Kind::Code => crate::tr().kind_code(),
        Kind::Text => crate::tr().kind_text(),
        Kind::Marking => crate::tr().kind_marking(),
        Kind::Identifier => crate::tr().kind_identifier(),
        Kind::Expression => crate::tr().kind_expression(),
    }
}

pub fn form(f: Form) -> &'static str {
    match f {
        Form::Words => crate::tr().form_words(),
        Form::Ordinal => crate::tr().form_ordinal(),
        Form::Collective => crate::tr().form_collective(),
        Form::Mixed => crate::tr().form_mixed(),
        Form::Digits => crate::tr().form_digits(),
        Form::Numeric => crate::tr().form_numeric(),
        Form::Evaluate => crate::tr().form_evaluate(),
        Form::Latex => "LaTeX",
        Form::Mathml => "MathML",
        Form::ContentMathml => "Content MathML",
        Form::Unicode => "Unicode",
    }
}

pub fn label(k: &str) -> &str {
    match k {
        "gender" => crate::tr().field_gender(),
        "case" => crate::tr().field_case(),
        "animacy" => crate::tr().field_animacy(),
        "number" => crate::tr().field_number(),
        "noun" => crate::tr().field_noun(),
        "noun_form" => crate::tr().field_noun_form(),
        "profile" => crate::tr().field_profile(),
        "style" => crate::tr().field_style(),
        "calendar" => crate::tr().field_calendar(),
        "date_order" => crate::tr().field_date_order(),
        "clock" => crate::tr().field_clock(),
        "timezone" => crate::tr().field_timezone(),
        "currency" => crate::tr().field_currency(),
        "unit" => crate::tr().field_unit(),
        "purpose" => crate::tr().field_purpose(),
        "pronunciation" => crate::tr().field_pronunciation(),
        "bindings" => crate::tr().field_bindings(),
        "macros" => crate::tr().field_macros(),
        "content_profile" => crate::tr().field_content_profile(),
        "strict" => crate::tr().option_strict(),
        "variables" => crate::tr().field_variables(),
        "masculine" => crate::tr().option_masculine(),
        "feminine" => crate::tr().option_feminine(),
        "neuter" => crate::tr().option_neuter(),
        "singular" => crate::tr().option_singular(),
        "plural" => crate::tr().option_plural(),
        "animate" => crate::tr().option_animate(),
        "inanimate" => crate::tr().option_inanimate(),
        "nominative" => crate::tr().option_nominative(),
        "genitive" => crate::tr().option_genitive(),
        "dative" => crate::tr().option_dative(),
        "accusative" => crate::tr().option_accusative(),
        "instrumental" => crate::tr().option_instrumental(),
        "prepositional" => crate::tr().option_prepositional(),
        "citation" => crate::tr().option_citation(),
        "standard" => crate::tr().option_standard(),
        "spaced" => crate::tr().option_spaced(),
        "legacy" => crate::tr().option_legacy(),
        "liang" => crate::tr().option_liang(),
        "gregorian" => crate::tr().option_gregorian(),
        "dmy" => crate::tr().option_dmy(),
        "mdy" => crate::tr().option_mdy(),
        "h12" => crate::tr().option_h12(),
        "h24" => crate::tr().option_h24(),
        "code" => crate::tr().option_code(),
        "phone" => crate::tr().option_phone(),
        "letters" => crate::tr().option_letters(),
        "literal" => crate::tr().option_literal(),
        _ => k,
    }
}

pub fn example(k: Kind, l: Locale, d: Direction) -> &'static str {
    l.example(k, d).unwrap_or_default()
}

pub fn phone(q: &Request) -> bool {
    q.kind == Kind::Code && q.context.get("purpose").is_some_and(|s| s == "phone")
}

pub fn phone_hint(q: &Request) -> String {
    let t = crate::tr();
    if q.form != Form::Words {
        return t.phone_hint().to_owned();
    }
    let detail = match q.locale {
        Locale::Ru => t.phone_groups_hint(),
        Locale::Zh => t.phone_one_hint(),
        _ => t.phone_zero_hint(),
    };
    format!("{} {detail}", t.phone_hint())
}

pub fn phone_example(l: Locale, d: Direction, form: Form) -> &'static str {
    match (l, d) {
        (Locale::Ru, Direction::Render) => "+7 (495) 123-04-00",
        (Locale::Ru, Direction::Parse) if form == Form::Digits => {
            "плюс семь четыре девять пять один два три ноль четыре ноль ноль"
        }
        (Locale::Ru, Direction::Parse) => {
            "плюс семь, четыреста девяносто пять, сто двадцать три, ноль четыре, ноль ноль"
        }
        (Locale::Zh, Direction::Render) => "+86 138 0013 8000",
        (Locale::Zh, Direction::Parse) => "加八六幺三八零零幺三八零零零",
        (_, Direction::Render) => "+1 (202) 555-0100",
        (_, Direction::Parse) => "plus one two zero two five five five zero one zero zero",
    }
}

pub fn request_example(q: &Request) -> &'static str {
    if phone(q) {
        phone_example(q.locale, q.direction, q.form)
    } else {
        example(q.kind, q.locale, q.direction)
    }
}

/// Example button label uses the same mixed-form rules as the conversion.
pub fn ordinal(l: Locale) -> String {
    crate::words::mixed(l, 4, crate::words::Gram::default(), false)
        .unwrap_or_else(|_| "4".to_owned())
}
