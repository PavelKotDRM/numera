//! Linear Unicode notation. Superscripts are used for integer exponents;
//! braces keep the scope of composite limits and operator arguments explicit.
use super::{CollectionKind, Expr, MatrixStyle, literal, symbols};

/// Mathematical Alphanumeric Symbols encode typeface as part of the code
/// point. Keep semantic symbols (including number domains and differentials)
/// distinct. General compatibility normalization would erase script levels.
pub(crate) fn math_letter(c: char) -> char {
    match c {
        '\u{1d400}'..='\u{1d6a3}' if c.is_alphabetic() => {
            let i = ((c as u32 - 0x1d400) % 52) as u8;
            (if i < 26 { b'A' + i } else { b'a' + (i - 26) }) as char
        }
        '\u{1d6a8}'..='\u{1d7c9}' => {
            let i = ((c as u32 - 0x1d6a8) % 58) as usize;
            "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΘΣΤΥΦΧΨΩ∇αβγδεζηθικλμνξοπρςστυφχψω∂ϵϑϰϕϱϖ"
                .chars()
                .nth(i)
                .unwrap_or(c)
        }
        '\u{1d7ce}'..='\u{1d7ff}' => (b'0' + ((c as u32 - 0x1d7ce) % 10) as u8) as char,
        'ℬ' => 'B',
        'ℭ' => 'C',
        'ℰ' => 'E',
        'ℱ' => 'F',
        'ℋ' | 'ℌ' => 'H',
        'ℐ' | 'ℑ' => 'I',
        'ℒ' => 'L',
        'ℳ' => 'M',
        'ℛ' | 'ℜ' => 'R',
        'ℨ' => 'Z',
        'ℯ' | 'ⅇ' => 'e',
        'ℊ' => 'g',
        'ℎ' => 'h',
        'ℴ' => 'o',
        _ => c,
    }
}

pub(crate) fn vulgar_fraction(c: char) -> Option<(u8, u8)> {
    Some(match c {
        '¼' => (1, 4),
        '½' => (1, 2),
        '¾' => (3, 4),
        '⅐' => (1, 7),
        '⅑' => (1, 9),
        '⅒' => (1, 10),
        '⅓' => (1, 3),
        '⅔' => (2, 3),
        '⅕' => (1, 5),
        '⅖' => (2, 5),
        '⅗' => (3, 5),
        '⅘' => (4, 5),
        '⅙' => (1, 6),
        '⅚' => (5, 6),
        '⅛' => (1, 8),
        '⅜' => (3, 8),
        '⅝' => (5, 8),
        '⅞' => (7, 8),
        '↉' => (0, 3),
        _ => return None,
    })
}

pub(super) fn op(s: &str) -> &str {
    match s {
        "*" => "×",
        "-" => "−",
        "!=" => "≠",
        "<=" => "≤",
        ">=" => "≥",
        _ => s,
    }
}

fn joined(items: &[Expr], sep: &str) -> String {
    items
        .iter()
        .map(|e| render_in(e, true))
        .collect::<Vec<_>>()
        .join(sep)
}

pub(super) fn superscript(n: &str) -> Option<String> {
    n.chars()
        .map(|c| symbols::translate(c, "0123456789+-−", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻"))
        .collect()
}

pub(super) fn subscript(s: &str) -> Option<String> {
    s.chars()
        .map(|c| {
            symbols::translate(
                if c == '−' { '-' } else { c },
                symbols::PLAIN,
                symbols::SUBSCRIPTS,
            )
        })
        .collect()
}

fn script(e: &Expr, sup: bool) -> String {
    let s = render_in(e, !sup);
    if sup {
        if (matches!(e, Expr::Number { .. })
            || matches!(e,Expr::Unary{op,arg} if matches!(op.as_str(),"+"|"-") && matches!(**arg,Expr::Number{..})))
            && let Some(n) = superscript(&s)
        {
            return n;
        }
        if let Expr::Identifier { name } = e
            && name.len() == 1
            && let Some(v) = symbols::translate(
                name.chars().next().unwrap(),
                symbols::UPPER_PLAIN,
                symbols::SUPERSCRIPTS,
            )
        {
            return v.to_string();
        }
        format!("^{{{s}}}")
    } else {
        if (matches!(e, Expr::Number { .. } | Expr::Identifier { .. })
            || matches!(e, Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-") && matches!(**arg, Expr::Number { .. }))
            || matches!(e,Expr::Binary{op,left,right} if matches!(op.as_str(),"="|"+"|"-") && matches!(**left,Expr::Identifier{..}) && matches!(**right,Expr::Number{..})))
            && let Some(x) = subscript(&s)
        {
            return x;
        }
        format!("_{{{s}}}")
    }
}

fn identifier(name: &str) -> String {
    if super::lex::script_start(name).is_some() {
        format!("`{name}`")
    } else {
        name.to_owned()
    }
}

pub(super) fn render(e: &Expr) -> String {
    render_in(e, false)
}

// A chain of (a)⁄(b) forms adds a synthetic group at each level. Use the
// linear fraction constructor for nested fractions so the reader spends
// one level per real fraction, just as it does for LaTeX and MathML.
fn nested_fraction(e: &Expr) -> String {
    if let Expr::Fraction {
        numerator,
        denominator,
    } = e
    {
        format!(
            "frac({};{})",
            nested_fraction(numerator),
            nested_fraction(denominator)
        )
    } else {
        render(e)
    }
}

fn render_in(e: &Expr, list: bool) -> String {
    use Expr::*;
    match e {
        Number { literal } if list && literal.contains(',') => literal.replace(',', "{,}"),
        Number { literal } => literal.clone(),
        Identifier { name } => identifier(name),
        Symbol { symbol } => match symbol.as_str() {
            "*" => "∗".into(),
            "/" => "÷".into(),
            _ => op(symbol).into(),
        },
        Text { text } => literal::quote(text),
        Group { arg } => format!("({})", render(arg)),
        Unary { op: s, arg } => match s.as_str() {
            "+" | "-" | "±" | "∓" => format!("{}{}", op(s), render_in(arg, list)),
            "vec" if matches!(**arg, Identifier { .. }) => format!("{}⃗", render(arg)),
            _ => format!("{s}{{{}}}", render(arg)),
        },
        Binary { op: s, left, right } if s == "^" => {
            format!("{}{}", render_in(left, list), script(right, true))
        }
        Binary { op: s, left, right } => {
            let sign = op(super::product_sign(s, left, right));
            super::infix_text(&render_in(left, list), sign, &render_in(right, list))
        }
        Fraction {
            numerator,
            denominator,
        } if matches!(**numerator, Fraction { .. }) || matches!(**denominator, Fraction { .. }) => {
            nested_fraction(e)
        }
        Fraction {
            numerator,
            denominator,
        } => format!("({})⁄({})", render(numerator), render(denominator)),
        Root { degree, radicand } => format!(
            "√{}({})",
            degree
                .as_ref()
                .map(|d| format!("[{}]", render(d)))
                .unwrap_or_default(),
            render(radicand)
        ),
        Call { name, arg } => format!("{name}({})", render(arg)),
        Apply { function, args }
            if matches!(&**function,Identifier{name} if name=="floor") && args.len() == 1 =>
        {
            format!("⌊{}⌋", render(&args[0]))
        }
        Apply { function, args }
            if matches!(&**function,Identifier{name} if name=="ceiling") && args.len() == 1 =>
        {
            format!("⌈{}⌉", render(&args[0]))
        }
        Apply { function, args } => format!("{}({})", render(function), joined(args, "; ")),
        Postfix { op, arg } => {
            // x!‼ and x‼! have different values. Three ASCII marks would
            // always be read double factorial first.
            let mark = if op == "!!" && matches!(&**arg, Postfix { op, .. } if op == "!") {
                "‼"
            } else {
                op
            };
            format!("{}{mark}", render_in(arg, list))
        }
        Subscript { base, index } if matches!(**base, Subscript { .. }) => {
            format!("{}_{{{}}}", render_in(base, list), render_in(index, true))
        }
        Subscript { base, index } => format!("{}{}", render_in(base, list), script(index, false)),
        Binomial { n, k } => format!("binom({}; {})", render_in(n, true), render_in(k, true)),
        Derivative {
            partial,
            variables,
            arg,
        } => {
            let d = if *partial { "∂" } else { "ⅆ" };
            let power = |n: usize| {
                if n == 1 {
                    String::new()
                } else {
                    superscript(&n.to_string()).unwrap()
                }
            };
            let den = variables
                .chunk_by(|a, b| a == b)
                .map(|run| format!("{d}{}{}", identifier(&run[0]), power(run.len())))
                .collect::<String>();
            let body = arg
                .as_ref()
                .map(|e| format!("{{{}}}", render(e)))
                .unwrap_or_default();
            format!("{d}{}/{den}{body}", power(variables.len()))
        }
        Large {
            op,
            lower,
            upper,
            body,
            differentials,
        } => {
            let mut s = op.clone();
            if let Some(l) = lower {
                s.push_str(&script(l, false));
            }
            if let Some(u) = upper {
                s.push_str(&script(u, true));
            }
            if let Some(b) = body {
                s.push_str(&format!("{{{}}}", render(b)));
            }
            for d in differentials {
                s.push_str(&format!(" ⅆ{}", identifier(d)));
            }
            s
        }
        Quantifier { op, binding, body } => {
            let mut s = format!("{op}{{{}}}", render(binding));
            if let Some(b) = body {
                s.push_str(&format!(":{{{}}}", render(b)));
            }
            s
        }
        Collection { kind, items } => {
            let (left, right) = match kind {
                CollectionKind::Set => ("⦃", "⦄"),
                CollectionKind::Vector => ("⟨", "⟩"),
                CollectionKind::Tuple => ("(", ")"),
                CollectionKind::Interval => ("[", "]"),
            };
            format!("{left}{}{right}", joined(items, "; "))
        }
        Matrix { style, rows } => {
            let square = *style == MatrixStyle::Square;
            let data = rows
                .iter()
                .map(|r| {
                    let s = joined(r, ", ");
                    if square { format!("[{s}]") } else { s }
                })
                .collect::<Vec<_>>()
                .join(if square { ", " } else { "; " });
            if square {
                format!("[{data}]")
            } else {
                format!("{}({data})", style.name())
            }
        }
    }
}
