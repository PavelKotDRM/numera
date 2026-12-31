//! Runs of identical mathematical tokens carry a count. Never deduplicate
//! text, since repeated words can be part of a name, number or quotation.
use super::*;

// Russian singular and plural genitive, English plural, Chinese noun.
const ENDS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "end_grouped",
        "группы в скобках",
        "групп в скобках",
        "parenthesized groups",
        "括号组",
    ),
    (
        "end_expr",
        "выражения",
        "выражений",
        "expressions",
        "表达式",
    ),
    ("frac_end", "дроби", "дробей", "fractions", "分数"),
    ("end_sub", "индекса", "индексов", "subscripts", "下标"),
    ("end_int", "интеграла", "интегралов", "integrals", "积分"),
    ("end_sum", "суммы", "сумм", "sums", "求和"),
    (
        "end_prod",
        "произведения",
        "произведений",
        "products",
        "连乘",
    ),
    ("end_lim", "предела", "пределов", "limits", "极限"),
    ("end_family", "семейства", "семейств", "families", "集合族"),
    (
        "end_binom",
        "биномиального коэффициента",
        "биномиальных коэффициентов",
        "binomial coefficients",
        "二项式系数",
    ),
    ("end_q", "условия", "условий", "conditions", "条件"),
    ("end_set", "множества", "множеств", "sets", "集合"),
    ("end_vector", "вектора", "векторов", "vectors", "向量"),
    ("end_tuple", "кортежа", "кортежей", "tuples", "元组"),
    ("end_interval", "отрезка", "отрезков", "intervals", "区间"),
    ("end_table", "матрицы", "матриц", "matrices", "矩阵"),
    ("end_cases", "системы", "систем", "systems", "方程组"),
];

const STARTS: &[&str] = &["set", "vector", "tuple", "interval", "binom"];
const POSTFIX: &[&str] = &["!!", "‴", "⁗", "°", "⁺", "⁻", "squared", "cubed"];
const PREFIX: &[&str] = &["sqrt", "cube_root", "grad", "∇²", "∇·", "∇×", "¬"];

// Only direct composition counts. In particular, keep the visible group
// in sin((sin(x))) and the addition in sin(sin(x) + 1).
pub(super) fn inner<'a>(key: &str, expr: &'a Expr) -> Option<&'a Expr> {
    match expr {
        Expr::Call { name, arg } if name == key => Some(arg),
        Expr::Root {
            degree: None,
            radicand,
        } if key == "sqrt" => Some(radicand),
        Expr::Root {
            degree: Some(d),
            radicand,
        } if key == "cube_root"
            && matches!(d.as_ref(), Expr::Number { literal } if literal == "3") =>
        {
            Some(radicand)
        }
        Expr::Unary { op, arg }
            if PREFIX.contains(&key) && (op == key || key == "grad" && op == "∇") =>
        {
            Some(arg)
        }
        _ => None,
    }
}

fn times(l: Locale, n: u32) -> String {
    let number = words::small(l, n);
    match (l, n) {
        (Locale::Ru, 2) => "дважды".into(),
        (Locale::Ru, 3) => "трижды".into(),
        (Locale::Ru, _) => {
            let unit = if words::ru::category(n.into()) == 1 {
                "раза"
            } else {
                "раз"
            };
            format!("{number} {unit}")
        }
        (Locale::Zh, 2) => "连续两次".into(),
        (Locale::Zh, _) => format!("连续{number}次"),
        (_, 2) => "twice".into(),
        _ => format!("{number} times"),
    }
}

pub(super) fn phrase(l: Locale, key: &str, count: usize) -> String {
    let n = count as u32;
    let category = words::ru::category(count as u128);
    if PREFIX.contains(&key) || lex::function(key) {
        let label = match key {
            "sqrt" => l.pack().math.sqrt,
            _ => function(l, key).expect("registered repeatable prefix"),
        };
        let times = times(l, n);
        return match l {
            Locale::Ru if matches!(key, "sqrt" | "cube_root") => format!("{times} извлечь {label}"),
            Locale::Ru => format!("{times} вычислить {label}"),
            Locale::Zh => format!("{times}求{label}"),
            _ => format!("apply {} {times} to", label.trim_end_matches(" of")),
        };
    }
    if key == "wrt" || POSTFIX.contains(&key) {
        let label = term(l, key).expect("registered repeatable operator");
        if l == Locale::Ru && matches!(key, "‴" | "⁗") {
            let gram = Gram {
                case: words::Case::Ins,
                ..Gram::fem()
            };
            let number = words::small_gram(l, n, gram);
            let groups = if category == 0 {
                "группой"
            } else {
                "группами"
            };
            return format!("с {number} {groups} по {label}");
        }
        let times = times(l, n);
        return if key == "wrt" || l == Locale::Zh {
            l.join(&[&times, label])
        } else {
            l.join(&[label, &times])
        };
    }
    let start = STARTS.contains(&key);
    if let Some(&(_, one, many, en, zh)) = ENDS
        .iter()
        .find(|row| row.0 == key || start && row.0.strip_prefix("end_") == Some(key))
    {
        return match l {
            Locale::Ru => {
                let gram = Gram {
                    case: words::Case::Gen,
                    gender: if matches!(
                        key,
                        "frac_end" | "end_sum" | "end_table" | "end_cases" | "end_grouped"
                    ) {
                        words::Gender::F
                    } else {
                        words::Gender::M
                    },
                    ..Gram::default()
                };
                let number = words::small_gram(l, n, gram);
                let noun = if category == 0 { one } else { many };
                let edge = if start { "начало" } else { "конец" };
                format!("{edge} {number} {noun}")
            }
            Locale::Zh => {
                let edge = if start { "开始" } else { "结束" };
                let number = if n == 2 {
                    "两".into()
                } else {
                    words::small(l, n)
                };
                format!("{edge}{number}个{zh}")
            }
            _ => {
                let edge = if start { "start" } else { "end" };
                format!("{edge} of {} {en}", words::small(l, n))
            }
        };
    }
    let number = if l == Locale::Zh && n == 2 {
        "两".into()
    } else {
        words::small(l, n)
    };
    if matches!(key, "+" | "-" | "±" | "∓") {
        let sign = if matches!(key, "+" | "-") {
            words::sign(l, key)
        } else {
            term(l, key).expect("registered plus-minus sign")
        };
        return match l {
            Locale::Ru => {
                let noun = ["знак", "знака", "знаков"][category];
                format!("{number} {noun} {sign}")
            }
            Locale::Zh => format!("连续{number}个{}号", sign.trim_end_matches('号')),
            _ => format!("{number} {sign} signs"),
        };
    }
    debug_assert!(matches!(key, "open" | "close"));
    let open = key == "open";
    match l {
        Locale::Ru => {
            let number = words::small_gram(l, n, Gram::fem());
            let verb = match (open, category == 1) {
                (true, true) => "открываются",
                (true, false) => "открывается",
                (false, true) => "закрываются",
                (false, false) => "закрывается",
            };
            let noun = ["скобка", "скобки", "скобок"][category];
            format!("{verb} {number} {noun}")
        }
        Locale::Zh => format!("连续{number}个{}", if open { "左括号" } else { "右括号" }),
        _ => format!(
            "{} {number} parentheses",
            if open { "open" } else { "close" }
        ),
    }
}

pub(super) fn labels(l: Locale) -> impl Iterator<Item = (&'static str, usize, String)> {
    ["open", "close", "+", "-", "±", "∓", "wrt"]
        .into_iter()
        .chain(STARTS.iter().copied())
        .chain(POSTFIX.iter().copied())
        .chain(PREFIX.iter().copied())
        .chain(["sin", "cos", "tan", "abs", "ln", "log"])
        .chain(
            l.pack()
                .math
                .terms
                .iter()
                .map(|t| t.0)
                .filter(|k| lex::function(k)),
        )
        .chain(ENDS.iter().map(|x| x.0))
        .flat_map(move |key| (2..=limits::DEPTH).map(move |n| (key, n, phrase(l, key, n))))
}
