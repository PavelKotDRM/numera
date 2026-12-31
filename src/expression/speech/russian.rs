//! Agreement for simple mathematical operands. Do not inflect a number
//! that is only the first term of a larger expression.
use super::*;
use words::Case;

pub(super) const VECTOR_GEN: &str = "вектора с координатами";
pub(super) const DOT: &str = "скалярно умножить на";
pub(super) const CROSS: &str = "векторно умножить на";
pub(super) const ANGLE_DAT: &str = "углу в";

// Named fractions are the ordinary Russian reading for the decimal
// comma. Spell out a point in source mode, even in a mixed formula.
pub(super) fn dictated(job: &Job, n: &Number) -> bool {
    job.lang == Locale::Ru && job.mode == Mode::Source && n.sep == Some('.')
}

pub(super) fn number_intro(case: Case) -> &'static str {
    match case {
        Case::Gen => "числа",
        Case::Dat => "числу",
        _ => "",
    }
}

pub(super) fn case(op: &str) -> Option<Case> {
    match op {
        "→" | "<=" | ">=" | "=" | "!=" | "≈" => Some(Case::Dat),
        "<" | ">" | "sqrt" | "root" | "integrand" | "cube_root" | "argument" | "interval_from"
        | "interval_to" => Some(Case::Gen),
        _ if lex::function(op) => Some(Case::Gen),
        _ => None,
    }
}

// Only use an ordinal when its spelling recovers the complete exponent.
// In particular, keep the scale of decimals and any leading zeros.
pub(super) fn degree(expr: &Expr) -> Option<String> {
    let Expr::Number { literal } = expr else {
        return None;
    };
    let n: u128 = literal.parse().ok()?;
    if n.to_string() != *literal {
        return None;
    }
    words::ordinal(
        Locale::Ru,
        n,
        Gram {
            case: Case::Gen,
            ..Gram::fem()
        },
    )
    .ok()
}

pub(super) fn operand(job: &Job, op: &str, expr: &Expr) -> Res<Option<String>> {
    let Some(case) = case(op) else {
        return Ok(None);
    };
    let (sign, expr) = match expr {
        Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-") => {
            (words::sign(Locale::Ru, op), arg.as_ref())
        }
        _ => ("", expr),
    };
    // The sign scopes over the side marker in x → −0⁺.
    let (side, expr) = match expr {
        Expr::Postfix { op: side, arg } if op == "→" && matches!(side.as_str(), "⁺" | "⁻") => {
            (term(Locale::Ru, side)?, arg.as_ref())
        }
        _ => ("", expr),
    };
    let value = match expr {
        Expr::Number { literal } => {
            let n = Number::parse(literal, Locale::Ru, job.mode, false)?;
            if dictated(job, &n) {
                let value = decimal::dictated(Locale::Ru, &n)?;
                return Ok(Some(Locale::Ru.join(&[
                    number_intro(case),
                    sign,
                    &value,
                    side,
                ])));
            }
            decimal::speak(
                Locale::Ru,
                &n,
                false,
                Gram {
                    case,
                    ..Gram::default()
                },
            )?
        }
        Expr::Symbol { symbol } if symbol == "∞" => "бесконечности".into(),
        _ => return Ok(None),
    };
    Ok(Some(Locale::Ru.join(&[sign, &value, side])))
}

// Inflect the domain as a whole. A named set already starts with the
// word «множество», so the operator must not supply a second copy.
pub(super) const SET_RELATIONS: &[(&str, &str, Case)] = &[
    ("∈", "принадлежит", Case::Dat),
    ("∉", "не принадлежит", Case::Dat),
    ("⊂", "содержится в", Case::Prep),
    ("⊃", "включает", Case::Acc),
    ("⊆", "является подмножеством", Case::Gen),
    ("⊇", "является надмножеством", Case::Gen),
    ("⊈", "не является подмножеством", Case::Gen),
    ("⊉", "не является надмножеством", Case::Gen),
    ("⊊", "является строгим подмножеством", Case::Gen),
    ("⊋", "является строгим надмножеством", Case::Gen),
    ("∪", "объединить с", Case::Ins),
    ("∩", "пересечь с", Case::Ins),
    ("∖", "за вычетом", Case::Gen),
    ("△", "симметрическая разность с", Case::Ins),
];

pub(super) fn domain(key: &str, case: Case) -> Option<String> {
    let (set, empty, interval) = match case {
        Case::Gen => ("множества", "пустого множества", "отрезка"),
        Case::Dat => ("множеству", "пустому множеству", "отрезку"),
        Case::Ins => ("множеством", "пустым множеством", "отрезком"),
        Case::Prep => ("множестве", "пустом множестве", "отрезке"),
        _ => return None,
    };
    Some(match key {
        "∅" => empty.into(),
        "interval" | "interval_bounds" => {
            let suffix = term(Locale::Ru, key).ok()?.strip_prefix("отрезок")?;
            format!("{interval}{suffix}")
        }
        "set" | "ℕ" | "ℤ" | "ℚ" | "ℝ" | "ℂ" | "ℙ" | "ℍ" => {
            let suffix = term(Locale::Ru, key).ok()?.strip_prefix("множество")?;
            format!("{set}{suffix}")
        }
        _ => return None,
    })
}
