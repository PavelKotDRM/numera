//! Shared, closed vocabulary. XML operators and TeX commands never become code.
use super::{MatrixStyle, lex::Token};

/// Preferred LaTeX spelling first. Other entries are accepted aliases.
const COMMANDS: &[(&str, &str)] = &[
    ("int", "∫"),
    ("iint", "∬"),
    ("iiint", "∭"),
    ("oint", "∮"),
    ("oiint", "∯"),
    ("oiiint", "∰"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("bigcup", "⋃"),
    ("bigcap", "⋂"),
    ("lim", "lim"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("prime", "′"),
    ("degree", "°"),
    ("in", "∈"),
    ("notin", "∉"),
    ("ni", "∋"),
    ("owns", "∋"),
    ("notni", "∌"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("nexists", "∄"),
    ("emptyset", "∅"),
    ("varnothing", "∅"),
    ("subset", "⊂"),
    ("supset", "⊃"),
    ("subseteq", "⊆"),
    ("supseteq", "⊇"),
    ("nsubseteq", "⊈"),
    ("nsupseteq", "⊉"),
    ("subsetneq", "⊊"),
    ("supsetneq", "⊋"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("setminus", "∖"),
    ("smallsetminus", "∖"),
    ("triangle", "△"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("mapsto", "↦"),
    ("Rightarrow", "⇒"),
    ("implies", "⇒"),
    ("Leftrightarrow", "⇔"),
    ("iff", "⇔"),
    ("land", "∧"),
    ("wedge", "∧"),
    ("lor", "∨"),
    ("vee", "∨"),
    ("neg", "¬"),
    ("lnot", "¬"),
    ("equiv", "≡"),
    ("pm", "±"),
    ("mp", "∓"),
    ("cdots", "⋯"),
    ("ldots", "…"),
    ("dots", "…"),
    ("vdots", "⋮"),
    ("ddots", "⋱"),
    ("perp", "⊥"),
    ("parallel", "∥"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("lbrace", "{"),
    ("rbrace", "}"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("lVert", "‖"),
    ("rVert", "‖"),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("vert", "|"),
    ("Vert", "‖"),
    ("top", "⊤"),
    ("bot", "⊥"),
    ("otimes", "⊗"),
    ("cdot", "·"),
    ("ast", "∗"),
    ("surd", "√"),
    ("textasciicircum", "^"),
    ("times", "×"),
    ("div", "÷"),
    ("leq", "≤"),
    ("le", "≤"),
    ("geq", "≥"),
    ("ge", "≥"),
    ("neq", "≠"),
    ("ne", "≠"),
    ("approx", "≈"),
    ("lt", "<"),
    ("gt", ">"),
];

pub(super) fn command(name: &str) -> Option<Token> {
    COMMANDS
        .iter()
        .find(|(cmd, _)| *cmd == name)
        .and_then(|(_, s)| token(s))
}

pub(super) fn tex(symbol: &str) -> String {
    if let Some((cmd, _)) = COMMANDS.iter().find(|(_, s)| *s == symbol) {
        format!("\\{cmd}")
    } else if let Some(c) = blackboard_letter(symbol) {
        format!("\\mathbb{{{c}}}")
    } else {
        symbol.into()
    }
}

pub(super) fn blackboard(s: &str) -> Option<&'static str> {
    Some(match s {
        "N" => "ℕ",
        "Z" => "ℤ",
        "Q" => "ℚ",
        "R" => "ℝ",
        "C" => "ℂ",
        "P" => "ℙ",
        "H" => "ℍ",
        _ => return None,
    })
}

pub(super) fn blackboard_letter(s: &str) -> Option<char> {
    "NZQRCPH"
        .chars()
        .find(|c| blackboard(&c.to_string()) == Some(s))
}

pub(crate) fn integral(op: &str) -> bool {
    matches!(op, "∫" | "∬" | "∭" | "∮" | "∯" | "∰")
}

pub(super) fn set_operator(op: &str) -> bool {
    matches!(
        op,
        "∈" | "∉"
            | "∋"
            | "∌"
            | "∪"
            | "∩"
            | "∖"
            | "△"
            | "⊂"
            | "⊃"
            | "⊆"
            | "⊇"
            | "⊈"
            | "⊉"
            | "⊊"
            | "⊋"
    )
}

pub(super) fn multiplicity(op: &str) -> usize {
    match op {
        "∬" | "∯" => 2,
        "∭" | "∰" => 3,
        _ => 1,
    }
}

pub(super) fn token(symbol: &str) -> Option<Token> {
    use Token::*;
    Some(match symbol {
        "⌊" => Fence("floor"),
        "⌋" => EndFence("floor"),
        "⌈" => Fence("ceiling"),
        "⌉" => EndFence("ceiling"),
        "+" => Op("+"),
        "-" | "−" => Op("-"),
        "*" | "∗" | "\u{2062}" => Op("*"),
        "×" => Op("×"),
        "·" | "⋅" => Op("·"),
        "÷" | "/" | "∕" => Op("/"),
        "⁄" => Op("⁄"),
        "^" => Op("^"),
        "_" => Sub,
        "=" => Op("="),
        "≠" | "!=" => Op("!="),
        "≈" => Op("≈"),
        "≡" => Op("≡"),
        "<" => Op("<"),
        ">" => Op(">"),
        "≤" | "<=" => Op("<="),
        "≥" | ">=" => Op(">="),
        "±" => Op("±"),
        "∓" => Op("∓"),
        "⊗" => Op("⊗"),
        "(" => Left,
        ")" => Right,
        "[" => Bracket,
        "]" => EndBracket,
        "{" => SetOpen,
        "}" => SetClose,
        "⟨" | "〈" => Angle,
        "⟩" | "〉" => EndAngle,
        "|" => Bar,
        "‖" => Norm,
        "⦃" => SetOpen,
        "⦄" => SetClose,
        "," | "\u{2063}" => Comma,
        ";" => Semi,
        ":" => Colon,
        "%" => Percent,
        "∫" => Large("∫"),
        "∬" => Large("∬"),
        "∭" => Large("∭"),
        "∮" => Large("∮"),
        "∯" => Large("∯"),
        "∰" => Large("∰"),
        "∑" => Large("∑"),
        "∏" => Large("∏"),
        "⋃" => Large("⋃"),
        "⋂" => Large("⋂"),
        "lim" => Large("lim"),
        "∂" => Prefix("∂"),
        "∇" => Prefix("∇"),
        "ⅆ" => Differential,
        "∀" => Quant("∀"),
        "∃" => Quant("∃"),
        "∄" => Quant("∄"),
        "¬" => Prefix("¬"),
        "∈" => Op("∈"),
        "∉" => Op("∉"),
        "∋" => Op("∋"),
        "∌" => Op("∌"),
        "∪" => Op("∪"),
        "∩" => Op("∩"),
        "∖" => Op("∖"),
        "△" => Op("△"),
        "⊂" => Op("⊂"),
        "⊃" => Op("⊃"),
        "⊆" => Op("⊆"),
        "⊇" => Op("⊇"),
        "⊈" => Op("⊈"),
        "⊉" => Op("⊉"),
        "⊊" => Op("⊊"),
        "⊋" => Op("⊋"),
        "∧" => Op("∧"),
        "∨" => Op("∨"),
        "⇒" => Op("⇒"),
        "⇔" => Op("⇔"),
        "→" | "->" => Op("→"),
        "←" => Op("←"),
        "↦" => Op("↦"),
        "∥" => Op("∥"),
        "!" => Post("!"),
        "°" | "º" => Post("°"),
        "!!" | "‼" => Post("!!"),
        "'" | "′" => Post("′"),
        "″" => Post("″"),
        "‴" => Post("‴"),
        "⁗" => Post("⁗"),
        "⃗" => Post("⃗"),
        "√" => SquareRoot,
        "∛" | "∜" | "∃!" => Symbol(symbol.into()),
        "⁺" => Post("⁺"),
        "⁻" => Post("⁻"),
        "ⅈ" | "∞" | "∅" | "ℕ" | "ℝ" | "ℂ" | "ℚ" | "ℤ" | "ℙ" | "ℍ" | "⊤" | "⊥" | "⋯" | "…" | "⋮"
        | "⋱" => Symbol(symbol.into()),
        _ => return None,
    })
}

pub(super) const TABLES: &[(&str, MatrixStyle)] = &[
    ("matrix", MatrixStyle::Plain),
    ("pmatrix", MatrixStyle::Round),
    ("bmatrix", MatrixStyle::Square),
    ("Bmatrix", MatrixStyle::Curly),
    ("vmatrix", MatrixStyle::Determinant),
    ("Vmatrix", MatrixStyle::Norm),
    ("cases", MatrixStyle::System),
    ("aligned", MatrixStyle::Aligned),
];

impl MatrixStyle {
    pub(crate) fn fences(self) -> (&'static str, &'static str) {
        use MatrixStyle::*;
        match self {
            Plain | Aligned => ("", ""),
            Round => ("(", ")"),
            Square => ("[", "]"),
            Curly => ("{", "}"),
            Determinant => ("|", "|"),
            Norm => ("‖", "‖"),
            System => ("{", ""),
        }
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        TABLES.iter().find(|(n, _)| *n == name).map(|p| p.1)
    }

    pub(super) fn name(self) -> &'static str {
        TABLES.iter().find(|(_, v)| *v == self).unwrap().0
    }
}

pub(super) const SUBSCRIPTS: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓᵦᵧᵨᵩᵪ";
pub(super) const PLAIN: &str = "0123456789+-=aehijklmnoprstuvxβγρφχ";

pub(super) fn translate(c: char, from: &str, into: &str) -> Option<char> {
    from.chars()
        .position(|v| v == c)
        .and_then(|i| into.chars().nth(i))
}
pub(super) const SUPERSCRIPTS: &str = "ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻᵀ";
pub(super) const UPPER_PLAIN: &str = "abcdefghijklmnoprstuvwxyzT";

#[cfg(test)]
mod tests {
    use super::COMMANDS;
    use crate::{Direction, Kind, Locale, Outcome, Output, Request, Syntax, convert};

    fn run(s: &str, locale: Locale, syntax: Syntax, direction: Direction) -> Box<Output> {
        let mut r = Request::new(s, locale, Kind::Expression);
        r.direction = direction;
        r.syntax = Some(syntax);
        match convert(&r) {
            Ok(Outcome::Complete(data)) => data,
            other => panic!("{r:?}: {other:?}"),
        }
    }

    #[test]
    fn every_command_has_a_reversible_reading_and_three_spellings() {
        for &(name, _) in COMMANDS {
            let cmd = format!("\\{name}");
            let src = match name {
                "langle" | "rangle" => r"\langle 1, 2\rangle",
                "lbrace" | "rbrace" => r"\lbrace 1, 2\rbrace",
                "lvert" | "rvert" | "vert" => r"\lvert x\rvert",
                "lfloor" | "rfloor" => r"\lfloor x\rfloor",
                "lceil" | "rceil" => r"\lceil x\rceil",
                "lVert" | "rVert" => r"\lVert x\rVert",
                "Vert" => r"\Vert x\Vert",
                _ => &cmd,
            };
            for locale in [Locale::Ru, Locale::En, Locale::Zh] {
                let a = run(src, locale, Syntax::Latex, Direction::Render);
                let spoken = run(&a.text, locale, Syntax::Unicode, Direction::Parse);
                assert_eq!(a.ast, spoken.ast, "{src} {locale}");
                let n = a.notation.unwrap();
                for (syntax, value) in [
                    (Syntax::Latex, n.latex),
                    (Syntax::Unicode, n.unicode),
                    (Syntax::Mathml, n.mathml),
                    (Syntax::ContentMathml, n.content_mathml),
                ] {
                    let b = run(&value, locale, syntax, Direction::Render);
                    assert_eq!(a.ast, b.ast, "{src} as {value}");
                    assert_eq!(a.text, b.text, "{src} as {value}");
                }
            }
        }
    }
}
