//! Compile-time language registry. Each row generates the public locale,
//! its wire spelling, parser, schema variant, profile lookup and UI entry.
//! Adding a language requires no changes to any transport or expression parser.
use crate::{
    Direction, FieldRequest, Form, Kind,
    engine::{self, Answer, Fault, Job, Res},
    words::Gram,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! languages {
    ($($(#[$attr:meta])* $variant:ident => $tag:literal, $module:ident;)+) => {
        $($(#[$attr])* mod $module;)+

        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
        pub enum Locale {
            $($(#[$attr])* #[serde(rename = $tag)] $variant,)+
        }
        impl Locale {
            pub const ALL: &'static [Self] = &[$($(#[$attr])* Self::$variant,)+];

            pub const fn as_str(self) -> &'static str {
                match self { $($(#[$attr])* Self::$variant => $tag,)+ }
            }
            pub(crate) const fn pack(self) -> &'static Pack {
                match self { $($(#[$attr])* Self::$variant => &$module::PACK,)+ }
            }
        }
    };
}

languages! {
    Ru => "ru-RU", ru;
    En => "en-US", en;
    Zh => "zh-CN", zh;
    // Private-use fixture exercises the same integration path as a real pack.
    #[cfg(test)] Demo => "qaa", demo;
}

impl std::fmt::Display for Locale {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for Locale {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|l| l.as_str() == s)
            .ok_or_else(|| {
                crate::tr().available_languages(
                    Self::ALL
                        .iter()
                        .map(|l| l.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            })
    }
}

impl Locale {
    /// Native language name used by UI clients.
    pub const fn native_name(self) -> &'static str {
        self.pack().name
    }

    /// The example is available only when this direction is implemented.
    pub fn example(self, kind: Kind, direction: Direction) -> Option<&'static str> {
        if crate::forms(kind, self, direction).is_empty() {
            return None;
        }
        Some((self.pack().example)(kind, direction))
    }

    pub(crate) fn join<S: AsRef<str>>(self, parts: &[S]) -> String {
        parts
            .iter()
            .map(AsRef::as_ref)
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(self.pack().numbers.space)
    }

    /// These particular grammars are optional and are never inferred from
    /// the language tag or used as a fallback for an unregistered language.
    pub(crate) fn regional(self) -> Res<&'static Regional> {
        self.pack()
            .regional
            .as_ref()
            .ok_or_else(|| Fault::unsupported(crate::tr().unsupported_regional(self)))
    }
}

type Word = &'static str;
mod math;

pub(crate) struct Pack {
    pub name: Word,
    pub numbers: Numbers,
    pub alphabet: Alphabet,
    pub math: Math,
    pub example: fn(Kind, Direction) -> Word,
    pub rules: Rules,
    pub regional: Option<Regional>,
}

/// A pack can implement new grammar in its own module and delegate the
/// remaining classes to the shared numeric, identifier and expression paths.
pub(crate) struct Rules {
    pub forms: fn(Kind, Locale, Direction) -> Vec<Form>,
    pub fields: fn(Kind, Locale, Form) -> Vec<FieldRequest>,
    pub convert: fn(&mut Job, &str) -> Res<Answer>,
}

pub(super) const STANDARD: Rules = Rules {
    forms: engine::standard_forms,
    fields: crate::context::standard_fields,
    convert: engine::standard_dispatch,
};

pub(crate) struct Numbers {
    pub digits: [Word; 10],
    pub phone_one: Option<Word>,
    pub positive: Word,
    pub negative: Word,
    pub point: Word,
    pub comma: Option<Word>,
    pub space: Word,
    pub max_digits: usize,
    pub normalize: fn(&str) -> String,
    pub cardinal: fn(u128, Gram) -> String,
    pub parse: fn(&str, Option<Gram>) -> Option<u128>,
}

pub(crate) struct Alphabet {
    pub latin: [Word; 26],
    pub greek: [Word; 31],
    pub capital: Word,
    pub underscore: Word,
    pub normalize: fn(&str) -> String,
}

pub(crate) struct Math {
    pub terms: &'static [(Word, Word)],
    pub pause: Word,
    pub stop: Word,
    pub plus: Word,
    pub minus: Word,
    pub multiply: Word,
    pub divide: Word,
    pub power: Word,
    pub power_end: Word,
    pub equals: Word,
    pub unequal: Word,
    pub approx: Word,
    pub lt: Word,
    pub gt: Word,
    pub le: Word,
    pub ge: Word,
    pub sin: Word,
    pub cos: Word,
    pub tan: Word,
    pub ln: Word,
    pub log: Word,
    pub abs: Word,
    pub open: Word,
    pub close: Word,
    pub sqrt: Word,
    pub root: [Word; 3],
    pub radicand_first: bool,
    pub fraction: [Word; 3],
    pub denominator_first: bool,
    pub ratio: Word,
    pub power_of_ten: Word,
}

// Specialized morphology remains explicit. A pack that needs different
// inflection or agreement provides its own handler through Rules::convert.
pub(crate) enum Family {
    Russian,
    American,
    Chinese,
}
pub(crate) struct Regional {
    pub family: Family,
    pub style: Word,

    pub periods: [Word; 2],
    pub minor_separator: Word,
    pub half: Word,
    pub quarter: Word,
    pub mixed: Word,
}

fn spaced(s: &str) -> String {
    s.to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests;
