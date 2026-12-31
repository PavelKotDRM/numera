//! Shared lookup for speech tokens, including the previous spellings of
//! phrases people may have saved. Build and sort each language just once.
use super::*;
use std::{
    collections::HashMap,
    sync::{LazyLock, OnceLock},
};

#[derive(Clone, Copy)]
pub(super) enum Meaning {
    Key(&'static str),
    Run(&'static str, usize),
    Row(usize),
    Derivative(&'static str, usize),
    FromSet(&'static str),
    Operator(&'static str),
}

use Meaning::*;

// Keep offsets into the original for verbatim atoms such as xY and "AbC".
pub(super) fn fold(text: &str) -> String {
    text.chars()
        .map(|c| {
            let lower = c.to_lowercase().next().unwrap();
            match lower {
                'ё' => 'е',
                _ if lower.len_utf8() == c.len_utf8() => lower,
                _ => c,
            }
        })
        .collect()
}

struct Phrase {
    label: String,
    meaning: Meaning,
}

pub(super) struct Vocabulary {
    spaced: bool,
    phrases: HashMap<char, Vec<Phrase>>,
}

impl Vocabulary {
    pub(super) fn get(l: Locale) -> &'static Self {
        static ALL: LazyLock<HashMap<Locale, OnceLock<Vocabulary>>> =
            LazyLock::new(|| Locale::ALL.iter().map(|&l| (l, OnceLock::new())).collect());
        ALL[&l].get_or_init(|| Self::new(l))
    }

    fn new(l: Locale) -> Self {
        let mut vocab = Self {
            spaced: !l.pack().numbers.space.is_empty(),
            phrases: HashMap::new(),
        };
        let m = &l.pack().math;
        let mut terms = m.terms.to_vec();
        match l {
            Locale::Ru => terms.extend([
                ("=", "равна"),
                ("!=", "не равна"),
                ("≈", "приблизительно равна"),
                ("=", "равен"),
                ("!=", "не равен"),
                ("≈", "приблизительно равен"),
                ("°", "градуса"),
                ("°", "градусов"),
                ("°", "градусу"),
                ("°", "градусам"),
                ("at", "при"),
                ("set", "множество"),
                ("vector", russian::VECTOR_GEN),
                ("·", russian::DOT),
                ("×", russian::CROSS),
                ("ordinal_power", "в"),
                ("ordinal_root", "корень"),
                ("degree", "степени"),
                ("expr", "следующего выражения"),
                ("end_expr", "конец выражения"),
                ("body", "выражения"),
                ("such", "такое что"),
                ("such", "такого что"),
                ("∞", "бесконечности"),
                ("fn/eulergamma", "постоянная эйлера маскерони"),
                ("fn/lambda", "лямбда функция"),
                ("fn/restrictedLambda", "лямбда функция с ограничением"),
            ]),
            Locale::En => terms.extend([
                ("+", "positive"),
                ("-", "negative"),
                ("∈", "in"),
                ("∖", "excluding"),
                ("sub", "another subscript"),
                ("⊃", "contains set"),
                ("°", "degrees"),
                ("angle_arg", "of an angle of"),
                ("fn/eulergamma", "euler mascheroni constant"),
            ]),
            _ => {}
        }
        if l == Locale::Zh {
            terms.extend([
                ("⊃", "包含集合"),
                ("+", "带正号的"),
                ("lower", "下限"),
                ("upper", "上限"),
                ("integrand", "被积函数"),
                ("body", "表达式"),
                ("wrt", ZH_INTEGRATION_VARIABLE),
                ("log_mid", ZH_LOG_MIDDLE),
                ("log_end", ZH_LOG_END),
                ("arg_end", ZH_ARGUMENT_END),
                ("interval_end", ZH_INTERVAL_END),
            ]);
        } else if l == Locale::Ru {
            terms.extend(
                russian::SET_RELATIONS
                    .iter()
                    .map(|&(key, phrase, _)| (key, phrase)),
            );
        }
        for op in [
            "+", "-", "*", "/", "=", "<", ">", "<=", ">=", "!=", "≈", "^",
        ] {
            terms.push((op, operator(l, op).expect("common operator")));
        }
        for f in ["sin", "cos", "tan", "abs", "ln", "log"] {
            terms.push((f, function(l, f).expect("common function")));
        }
        terms.extend([
            ("open", m.open),
            ("close", m.close),
            ("sqrt", m.sqrt),
            ("root", m.root[0]),
            ("integrand", m.root[1]),
            ("root_end", m.root[2]),
            ("fraction", m.fraction[0]),
            ("over", m.fraction[1]),
            ("frac_end", m.fraction[2]),
            ("power_end", m.power_end),
            ("+", words::sign(l, "+")),
            ("-", words::sign(l, "-")),
        ]);
        let operator_prefix = named_term(l, "operator");
        if let Some(label) = operator_prefix {
            vocab.insert(label, Operator("operator"));
        }
        for (key, label) in terms {
            if l == Locale::En && key == "interval_to" {
                // "to" is already the upper-bound marker.
                continue;
            }
            if l == Locale::En && lex::function(key) {
                vocab.insert(&format!("{label} of"), Key(key));
            }
            if let Some(mark) = numeric_prime(l, key) {
                vocab.insert(mark, Key(key));
            }
            vocab.insert(
                label,
                Key(match key {
                    "holds" => "such",
                    "add" => "+",
                    "subtract" => "-",
                    "next_equation" => "equation",
                    other => other,
                }),
            );
            if l == Locale::Ru {
                use words::Case::*;
                if matches!(key, "=" | "!=" | "≈") {
                    vocab.insert(&format!("{label} {}", russian::ANGLE_DAT), Key(key));
                    vocab.insert(&format!("{label} выражению"), Key(key));
                }
                if let Some(case) = russian::case(key) {
                    vocab.insert(
                        &format!("{label} {}", russian::number_intro(case)),
                        Key(key),
                    );
                }
                for case in [Gen, Dat, Ins, Prep] {
                    if let Some(label) = russian::domain(key, case) {
                        vocab.insert(&label, Key(key));
                        if key == "interval" {
                            for suffix in ["от", "от числа"] {
                                vocab.insert(&format!("{label} {suffix}"), Key("interval_from"));
                                if case == Gen {
                                    vocab.insert(
                                        &format!("из {label} {suffix}"),
                                        FromSet("interval_from"),
                                    );
                                }
                            }
                        }
                        if case == Gen {
                            vocab.insert(&format!("из {label}"), FromSet(key));
                        }
                    }
                }
            }
            if let Some(prefix) = operator_prefix
                && let Some(name) = operator_name(key)
            {
                vocab.insert(&l.join(&[prefix, label]), Operator(name));
            }
        }
        if !m.terms.is_empty() {
            for n in 1..=limits::NODES {
                if let Ok(heading) = row_heading(l, n) {
                    vocab.insert(&heading, Row(n));
                }
            }
            if matches!(l, Locale::En | Locale::Zh) {
                for kind in ["derivative", "partial"] {
                    for n in 2..=limits::DEPTH {
                        if let Ok(label) = derivative_heading(l, kind, n) {
                            vocab.insert(&label, Derivative(kind, n));
                        }
                    }
                }
            }
            for (key, count, label) in repetitions::labels(l) {
                vocab.insert(&label, Run(key, count));
                if l == Locale::Ru
                    && let Some(case) = russian::case(key)
                {
                    vocab.insert(
                        &format!("{label} {}", russian::number_intro(case)),
                        Run(key, count),
                    );
                }
            }
        }
        // Prefer a named function over an identically pronounced symbol
        // (e.g. "degree") only when an argument list actually follows.
        for entries in vocab.phrases.values_mut() {
            entries.sort_by_key(|p| {
                (
                    std::cmp::Reverse(p.label.len()),
                    !matches!(p.meaning, Key(k) if k.starts_with("fn/")),
                )
            });
        }
        vocab
    }

    fn insert(&mut self, label: &str, meaning: Meaning) {
        let label = fold(label);
        if let Some(head) = label.chars().next() {
            self.phrases
                .entry(head)
                .or_default()
                .push(Phrase { label, meaning });
        }
    }

    fn matches<'a>(&'a self, text: &'a str) -> impl Iterator<Item = (Meaning, &'a str)> {
        text.chars()
            .next()
            .and_then(|c| self.phrases.get(&c))
            .into_iter()
            .flatten()
            .filter_map(move |p| {
                let tail = text.strip_prefix(&p.label)?;
                (!self.spaced || tail.is_empty() || tail.starts_with(' '))
                    .then_some((p.meaning, tail))
            })
    }

    pub(super) fn find(&self, text: &str) -> Option<(Meaning, usize)> {
        self.matches(text).find_map(|(meaning, tail)| {
            // In "of function application (...)" the word "function"
            // belongs to the argument. Reserve the older "of function"
            // derivative marker for cases without a named operator here.
            if matches!(meaning, Key("of"))
                && let Some(after_of) = text.strip_prefix("of ")
                && self
                    .matches(after_of)
                    .any(|(m, _)| matches!(m, Key(key) if key.starts_with("fn/")))
            {
                return None;
            }
            if let Key(key) = meaning
                && let Some(name) = key.strip_prefix("fn/")
                && !named_constant(name)
                && !self
                    .matches(tail.trim_start())
                    .any(|(m, _)| matches!(m, Key("open") | Run("open", _)))
            {
                return None;
            }
            Some((meaning, text.len() - tail.len()))
        })
    }
}
