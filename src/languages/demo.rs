//! Test-only pack for a private-use language tag. Its synthetic vocabulary is
//! intentionally unlike the three shipped languages so a fallback is visible.
use super::*;

const DIGITS: [Word; 10] = [
    "nul", "un", "du", "tri", "kar", "pan", "ses", "sep", "ok", "nov",
];

pub(super) static PACK: Pack = Pack {
    name: "Qaa",
    numbers: Numbers {
        digits: DIGITS,
        phone_one: None,
        positive: "pos",
        negative: "neg",
        point: "dot",
        comma: Some("vir"),
        space: " ",
        max_digits: 1,
        normalize: spaced,
        cardinal: |n, _| DIGITS[n as usize].into(),
        parse: |s, _| DIGITS.iter().position(|&x| x == s).map(|i| i as u128),
    },
    alphabet: Alphabet {
        latin: [
            "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q",
            "r", "s", "t", "u", "v", "w", "ix", "y", "z",
        ],
        greek: crate::identifier::GREEK_COMMANDS,
        capital: "cap",
        underscore: "bar",
        normalize: str::to_lowercase,
    },
    math: Math {
        terms: &[],
        pause: "",
        stop: "",
        plus: "sum",
        minus: "sub",
        multiply: "mul",
        divide: "div",
        power: "pow",
        power_end: "",
        equals: "eq",
        unequal: "neq",
        approx: "near",
        lt: "lt",
        gt: "gt",
        le: "le",
        ge: "ge",
        sin: "sin",
        cos: "cos",
        tan: "tan",
        ln: "ln",
        log: "log",
        abs: "abs",
        open: "open",
        close: "shut",
        sqrt: "rad",
        root: ["degree", "of", "end"],
        radicand_first: false,
        fraction: ["frac", "over", "stop"],
        denominator_first: false,
        ratio: " per ",
        power_of_ten: "ten pow ",
    },
    regional: None,
    rules: Rules {
        forms,
        fields,
        convert,
    },
    example,
};

fn forms(kind: Kind, l: Locale, direction: Direction) -> Vec<Form> {
    use Kind::*;
    match kind {
        Integer | Decimal | Identifier | Expression => engine::standard_forms(kind, l, direction)
            .into_iter()
            .filter(|f| !matches!(f, Form::Ordinal | Form::Mixed))
            .collect(),
        Code if direction == Direction::Render => vec![Form::Words],
        _ => vec![],
    }
}

fn fields(kind: Kind, l: Locale, form: Form) -> Vec<FieldRequest> {
    if kind == Kind::Code {
        vec![FieldRequest {
            field: "marker".into(),
            reason: "Optional code prefix".into(),
            allowed: vec!["tag".into()],
            examples: vec!["tag".into()],
        }]
    } else {
        crate::context::standard_fields(kind, l, form)
    }
}

fn convert(job: &mut Job, source: &str) -> Res<Answer> {
    let mut a = engine::shared_dispatch(job, source)?;
    if job.kind == Kind::Code
        && let Some(prefix) = job.opt("marker")
    {
        a.text = format!("{prefix} {}", a.text);
        a.rule("qaa.marker");
    }
    Ok(a)
}

fn example(kind: Kind, d: Direction) -> Word {
    use Kind::*;
    match (kind, d) {
        (Integer, Direction::Render) => "2",
        (Integer, Direction::Parse) => "du",
        (Decimal, Direction::Render) => "2,05",
        (Decimal, Direction::Parse) => "du vir nul pan",
        (Identifier, Direction::Render) => "x",
        (Identifier, Direction::Parse) => "ix",
        (Expression, Direction::Render) => "x+2",
        (Expression, Direction::Parse) => "ix sum du",
        (Code, Direction::Render) => "007",
        _ => "",
    }
}
