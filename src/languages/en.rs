use super::*;
use crate::words;

pub(super) static PACK: Pack = Pack {
    name: "English",
    numbers: Numbers {
        digits: [
            "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
        ],
        phone_one: None,
        positive: "plus",
        negative: "minus",
        point: "point",
        comma: None,
        space: " ",
        max_digits: 36,
        normalize: |s| {
            spaced(s)
                .split_whitespace()
                .map(|w| {
                    if let Some((head, tail)) = w.split_once('-')
                        && words::en::compound(head, tail)
                    {
                        format!("{head} {tail}")
                    } else {
                        w.to_string()
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        },
        cardinal: |n, _| words::en::card(n),
        parse: |s, _| words::en::parse(s, false),
    },
    alphabet: Alphabet {
        latin: [
            "ay", "bee", "cee", "dee", "ee", "ef", "gee", "aitch", "eye", "jay", "kay", "el", "em",
            "en", "oh", "pee", "cue", "ar", "ess", "tee", "you", "vee", "double-u", "ex", "why",
            "zee",
        ],
        greek: crate::identifier::GREEK_COMMANDS,
        capital: "capital",
        underscore: "underscore",
        normalize: |s| s.to_lowercase().replace("double u", "double-u"),
    },
    math: Math {
        terms: math::EN,
        pause: ",",
        stop: ".",
        plus: "plus",
        minus: "minus",
        multiply: "times",
        divide: "divided by",
        power: "to the power of",
        power_end: "",
        equals: "equals",
        unequal: "does not equal",
        approx: "approximately equals",
        lt: "is less than",
        gt: "is greater than",
        le: "is less than or equal to",
        ge: "is greater than or equal to",
        sin: "sine",
        cos: "cosine",
        tan: "tangent",
        ln: "natural logarithm",
        log: "logarithm",
        abs: "absolute value",
        open: "open parenthesis",
        close: "close parenthesis",
        sqrt: "square root of",
        root: ["root of degree", "of", ""],
        radicand_first: false,
        fraction: ["fraction", "over", "end fraction"],
        denominator_first: false,
        ratio: " to ",
        power_of_ten: "ten to the power of ",
    },
    regional: Some(Regional {
        family: Family::American,
        style: "spaced",
        periods: ["AM", "PM"],
        minor_separator: " and ",
        half: "a half",
        quarter: "a quarter",
        mixed: " and ",
    }),
    example,
    rules: STANDARD,
};

fn example(kind: Kind, direction: Direction) -> Word {
    use Kind::*;
    if direction == Direction::Parse {
        return match kind {
            Integer => "forty-two",
            Decimal => "twelve point five zero",
            Ordinal => "fourth",
            Fraction => "three quarters",
            MixedFraction => "two and one half",
            Percent => "five percent",
            Ratio => "two to three",
            Power => "ten to the power of minus three",
            Scientific => "two times ten to the power of three",
            Date => "May first, two thousand twenty-four",
            Time => "two oh five AM",
            Currency => "two dollars and five cents",
            Unit => "ninety kilometers per hour",
            Code => "zero zero seven",
            Text | Marking => unreachable!("forward only"),
            Identifier => "you ess ee ar underscore eye dee",
            Expression => "Ex plus two.",
        };
    }
    match kind {
        Integer => "42",
        Decimal => "12.50",
        Ordinal => "4",
        Fraction => "3/4",
        MixedFraction => "2 1/2",
        Percent => "5%",
        Ratio => "2:3",
        Power => "10⁻³",
        Scientific => "1.20e-3",
        Date => "29.02.2024",
        Time => "14:05+03:00",
        Currency => "$1,250.45",
        Unit => "90 km/h",
        Code => "007",
        Text => "α=30°",
        Marking => "VP14-12M2",
        Identifier => "user_id",
        Expression => r"\frac{x^{2}+1}{2}",
    }
}
