use std::{collections::HashMap, sync::LazyLock};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Gender {
    #[default]
    M,
    F,
    N,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Case {
    #[default]
    Nom,
    Gen,
    Dat,
    Acc,
    Ins,
    Prep,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gram {
    pub gender: Gender,
    pub case: Case,
    pub animate: bool,
    pub plural: bool,
    pub liang: bool,
}

const ORD_SMALL: [&str; 20] = [
    "нулевой",
    "первый",
    "второй",
    "третий",
    "четвёртый",
    "пятый",
    "шестой",
    "седьмой",
    "восьмой",
    "девятый",
    "десятый",
    "одиннадцатый",
    "двенадцатый",
    "тринадцатый",
    "четырнадцатый",
    "пятнадцатый",
    "шестнадцатый",
    "семнадцатый",
    "восемнадцатый",
    "девятнадцатый",
];
const ORD_TENS: [&str; 8] = [
    "двадцатый",
    "тридцатый",
    "сороковой",
    "пятидесятый",
    "шестидесятый",
    "семидесятый",
    "восьмидесятый",
    "девяностый",
];
const ORD_HUNDREDS: [&str; 9] = [
    "сотый",
    "двухсотый",
    "трёхсотый",
    "четырёхсотый",
    "пятисотый",
    "шестисотый",
    "семисотый",
    "восьмисотый",
    "девятисотый",
];

pub fn inflect(base: &str, g: Gram) -> String {
    let c = if g.case == Case::Acc && g.animate && (g.plural || g.gender == Gender::M) {
        Case::Gen
    } else {
        g.case
    };
    if base == "третий" {
        return match (g.plural, g.gender) {
            (true, _) => [
                "третьи",
                "третьих",
                "третьим",
                "третьи",
                "третьими",
                "третьих",
            ],
            (_, Gender::M) => [
                "третий",
                "третьего",
                "третьему",
                "третий",
                "третьим",
                "третьем",
            ],
            (_, Gender::F) => [
                "третья",
                "третьей",
                "третьей",
                "третью",
                "третьей",
                "третьей",
            ],
            (_, Gender::N) => [
                "третье",
                "третьего",
                "третьему",
                "третье",
                "третьим",
                "третьем",
            ],
        }[c as usize]
            .into();
    }
    let stem = base
        .strip_suffix("ый")
        .or_else(|| base.strip_suffix("ой"))
        .unwrap_or(base);
    let ending = match (g.plural, g.gender) {
        (true, _) => ["ые", "ых", "ым", "ые", "ыми", "ых"],
        (_, Gender::M) if matches!(c, Case::Nom | Case::Acc) => return base.into(),
        (_, Gender::M | Gender::N) => ["ое", "ого", "ому", "ое", "ым", "ом"],
        (_, Gender::F) => ["ая", "ой", "ой", "ую", "ой", "ой"],
    }[c as usize];
    format!("{stem}{ending}")
}

fn thousands(k: usize) -> String {
    if k == 1 {
        return "тысячный".into();
    }
    let mut prefix = triad(k, Gram::genitive()).replace(' ', "");
    if (100..200).contains(&k) {
        prefix = prefix.replacen("ста", "сто", 1);
    }
    if k % 10 == 1 && k % 100 != 11 {
        prefix = prefix.replace("одного", "одно");
    }
    if k % 100 == 90 {
        prefix = prefix.replace("девяноста", "девяносто");
    }
    format!("{prefix}тысячный")
}

pub fn ordinal(n: usize, g: Gram) -> String {
    if n == 0 {
        return inflect("нулевой", g);
    }
    if n.is_multiple_of(1000) {
        return inflect(&thousands(n / 1000), g);
    }
    let (last, base) = if n % 100 > 0 && n % 100 < 20 {
        (n % 100, ORD_SMALL[n % 100])
    } else if !n.is_multiple_of(10) {
        (n % 10, ORD_SMALL[n % 10])
    } else if !n.is_multiple_of(100) {
        (n % 100, ORD_TENS[n % 100 / 10 - 2])
    } else {
        (n % 1000, ORD_HUNDREDS[n % 1000 / 100 - 1])
    };
    let word = inflect(base, g);
    if last == n {
        return word;
    }
    let prefix = card((n - last) as u128, Gram::default());
    let prefix = prefix.strip_prefix("одна ").unwrap_or(&prefix);
    format!("{prefix} {word}")
}

pub fn suffix(word: &str, legacy: bool) -> String {
    let mut it = word.chars().rev();
    let last = it.next().unwrap_or('й');
    let prev = it.next().unwrap_or('ы');
    if legacy && prev == 'ы' && last == 'й' {
        return "ый".into();
    }
    if "аеёиоуыэюяь".contains(prev) {
        last.to_string()
    } else {
        format!("{prev}{last}")
    }
}

fn norm(s: &str) -> String {
    s.replace('ё', "е")
}

struct Lexicon {
    units: HashMap<String, u128>,
    scales: HashMap<String, usize>,
}
static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut units = HashMap::new();
    let mut scales = HashMap::new();
    for c in CASES {
        for gender in [Gender::M, Gender::F, Gender::N] {
            let g = Gram {
                case: c,
                gender,
                ..Gram::default()
            };
            for n in (0..20)
                .chain((20..100).step_by(10))
                .chain((100..1000).step_by(100))
            {
                units.insert(norm(&triad(n, g)), n as u128);
            }
        }
        for i in 1..SCALES.len() {
            for n in [1, 2, 5] {
                scales.insert(norm(&scale(i, n, c)), i);
            }
        }
    }
    Lexicon { units, scales }
});

pub fn grammars() -> impl Iterator<Item = Gram> {
    CASES.into_iter().flat_map(|case| {
        [Gender::M, Gender::F, Gender::N]
            .into_iter()
            .flat_map(move |gender| {
                [false, true]
                    .into_iter()
                    .filter(move |&animate| !animate || case == Case::Acc)
                    .map(move |animate| Gram {
                        gender,
                        case,
                        animate,
                        ..Gram::default()
                    })
            })
    })
}

pub fn parse(text: &str, grammar: Option<Gram>) -> Option<u128> {
    if text.is_empty() || text.len() > 4096 {
        return None;
    }
    let mut sum = 0u128;
    let mut group = 0u128;
    let mut previous = SCALES.len();
    let mut started = false;
    for w in text.split_whitespace() {
        if let Some(&v) = LEXICON.units.get(w) {
            group += v;
            if group >= 1000 {
                return None;
            }
        } else {
            let k = *LEXICON.scales.get(w)?;
            if k >= previous {
                return None;
            }
            if !started && k == 1 {
                group = 1;
            }
            if group == 0 {
                return None;
            }
            previous = k;
            sum += group * 1000u128.pow(k as u32);
            group = 0;
        }
        started = true;
    }
    let n = sum + group;
    let check = |g| {
        let s = norm(&card(n, g));
        s == text || s.strip_prefix("одна ") == Some(text) && text.starts_with("тысяча")
    };
    (match grammar {
        Some(g) => check(g),
        None => grammars().any(check),
    })
    .then_some(n)
}

static ORDINAL_WORDS: LazyLock<HashMap<String, usize>> = LazyLock::new(|| {
    let mut dict = HashMap::new();
    for i in (0..20)
        .chain((20..100).step_by(10))
        .chain((100..1000).step_by(100))
    {
        for g in grammars() {
            dict.insert(norm(&ordinal(i, g)), i);
            dict.insert(norm(&ordinal(i, Gram { plural: true, ..g })), i);
        }
    }
    dict
});

static THOUSANDS: LazyLock<HashMap<String, usize>> = LazyLock::new(|| {
    (1..=999)
        .map(|k| {
            let word = thousands(k);
            (norm(word.strip_suffix("ый").unwrap_or(&word)), k * 1000)
        })
        .collect()
});

pub fn parse_ordinal(s: &str, grammar: Option<Gram>) -> Option<usize> {
    let (prefix, last) = s.rsplit_once(' ').unwrap_or(("", s));
    let end = if let Some(&v) = ORDINAL_WORDS.get(last) {
        v
    } else {
        let stem = [
            "ый", "ого", "ому", "ым", "ом", "ая", "ой", "ую", "ое", "ые", "ых", "ыми",
        ]
        .iter()
        .find_map(|e| last.strip_suffix(e).filter(|s| s.ends_with("тысячн")))?;
        *THOUSANDS.get(stem)?
    };
    let top = if prefix.is_empty() {
        0
    } else {
        parse(prefix, Some(Gram::default()))?
    };
    let n = top + end as u128;
    if n > crate::limits::RU_ORDINAL {
        return None;
    }
    let n = n as usize;
    let check = |g| norm(&ordinal(n, g)) == s;
    match grammar {
        Some(g) => check(g),
        None => grammars().any(|g| check(g) || check(Gram { plural: true, ..g })),
    }
    .then_some(n)
}

impl Gram {
    pub fn fem() -> Self {
        Self {
            gender: Gender::F,
            ..Self::default()
        }
    }
    pub fn genitive() -> Self {
        Self {
            case: Case::Gen,
            ..Self::default()
        }
    }
}

impl Gender {
    pub fn key(self) -> &'static str {
        match self {
            Self::M => "masculine",
            Self::F => "feminine",
            Self::N => "neuter",
        }
    }
}

pub const CASES: [Case; 6] = [
    Case::Nom,
    Case::Gen,
    Case::Dat,
    Case::Acc,
    Case::Ins,
    Case::Prep,
];
impl Case {
    pub fn key(self) -> &'static str {
        [
            "nominative",
            "genitive",
            "dative",
            "accusative",
            "instrumental",
            "prepositional",
        ][self as usize]
    }
}

// Rows are nominative, genitive, dative, accusative, instrumental, prepositional.
const SMALL: [[&str; 6]; 20] = [
    ["ноль", "нуля", "нулю", "ноль", "нулём", "нуле"],
    ["один", "одного", "одному", "один", "одним", "одном"],
    ["два", "двух", "двум", "два", "двумя", "двух"],
    ["три", "трёх", "трём", "три", "тремя", "трёх"],
    [
        "четыре",
        "четырёх",
        "четырём",
        "четыре",
        "четырьмя",
        "четырёх",
    ],
    ["пять", "пяти", "пяти", "пять", "пятью", "пяти"],
    ["шесть", "шести", "шести", "шесть", "шестью", "шести"],
    ["семь", "семи", "семи", "семь", "семью", "семи"],
    ["восемь", "восьми", "восьми", "восемь", "восемью", "восьми"],
    ["девять", "девяти", "девяти", "девять", "девятью", "девяти"],
    ["десять", "десяти", "десяти", "десять", "десятью", "десяти"],
    [
        "одиннадцать",
        "одиннадцати",
        "одиннадцати",
        "одиннадцать",
        "одиннадцатью",
        "одиннадцати",
    ],
    [
        "двенадцать",
        "двенадцати",
        "двенадцати",
        "двенадцать",
        "двенадцатью",
        "двенадцати",
    ],
    [
        "тринадцать",
        "тринадцати",
        "тринадцати",
        "тринадцать",
        "тринадцатью",
        "тринадцати",
    ],
    [
        "четырнадцать",
        "четырнадцати",
        "четырнадцати",
        "четырнадцать",
        "четырнадцатью",
        "четырнадцати",
    ],
    [
        "пятнадцать",
        "пятнадцати",
        "пятнадцати",
        "пятнадцать",
        "пятнадцатью",
        "пятнадцати",
    ],
    [
        "шестнадцать",
        "шестнадцати",
        "шестнадцати",
        "шестнадцать",
        "шестнадцатью",
        "шестнадцати",
    ],
    [
        "семнадцать",
        "семнадцати",
        "семнадцати",
        "семнадцать",
        "семнадцатью",
        "семнадцати",
    ],
    [
        "восемнадцать",
        "восемнадцати",
        "восемнадцати",
        "восемнадцать",
        "восемнадцатью",
        "восемнадцати",
    ],
    [
        "девятнадцать",
        "девятнадцати",
        "девятнадцати",
        "девятнадцать",
        "девятнадцатью",
        "девятнадцати",
    ],
];
const TENS: [[&str; 6]; 8] = [
    [
        "двадцать",
        "двадцати",
        "двадцати",
        "двадцать",
        "двадцатью",
        "двадцати",
    ],
    [
        "тридцать",
        "тридцати",
        "тридцати",
        "тридцать",
        "тридцатью",
        "тридцати",
    ],
    ["сорок", "сорока", "сорока", "сорок", "сорока", "сорока"],
    [
        "пятьдесят",
        "пятидесяти",
        "пятидесяти",
        "пятьдесят",
        "пятьюдесятью",
        "пятидесяти",
    ],
    [
        "шестьдесят",
        "шестидесяти",
        "шестидесяти",
        "шестьдесят",
        "шестьюдесятью",
        "шестидесяти",
    ],
    [
        "семьдесят",
        "семидесяти",
        "семидесяти",
        "семьдесят",
        "семьюдесятью",
        "семидесяти",
    ],
    [
        "восемьдесят",
        "восьмидесяти",
        "восьмидесяти",
        "восемьдесят",
        "восемьюдесятью",
        "восьмидесяти",
    ],
    [
        "девяносто",
        "девяноста",
        "девяноста",
        "девяносто",
        "девяноста",
        "девяноста",
    ],
];
const HUNDREDS: [[&str; 6]; 9] = [
    ["сто", "ста", "ста", "сто", "ста", "ста"],
    [
        "двести",
        "двухсот",
        "двумстам",
        "двести",
        "двумястами",
        "двухстах",
    ],
    [
        "триста",
        "трёхсот",
        "трёмстам",
        "триста",
        "тремястами",
        "трёхстах",
    ],
    [
        "четыреста",
        "четырёхсот",
        "четырёмстам",
        "четыреста",
        "четырьмястами",
        "четырёхстах",
    ],
    [
        "пятьсот",
        "пятисот",
        "пятистам",
        "пятьсот",
        "пятьюстами",
        "пятистах",
    ],
    [
        "шестьсот",
        "шестисот",
        "шестистам",
        "шестьсот",
        "шестьюстами",
        "шестистах",
    ],
    [
        "семьсот",
        "семисот",
        "семистам",
        "семьсот",
        "семьюстами",
        "семистах",
    ],
    [
        "восемьсот",
        "восьмисот",
        "восьмистам",
        "восемьсот",
        "восемьюстами",
        "восьмистах",
    ],
    [
        "девятьсот",
        "девятисот",
        "девятистам",
        "девятьсот",
        "девятьюстами",
        "девятистах",
    ],
];
const SCALES: [&str; 12] = [
    "",
    "тысяча",
    "миллион",
    "миллиард",
    "триллион",
    "квадриллион",
    "квинтиллион",
    "секстиллион",
    "септиллион",
    "октиллион",
    "нониллион",
    "дециллион",
];

pub fn category(n: u128) -> usize {
    if matches!(n % 100, 11..=14) {
        return 2;
    }
    match n % 10 {
        1 => 0,
        2..=4 => 1,
        _ => 2,
    }
}

fn unit(n: usize, g: Gram) -> &'static str {
    let c = g.case as usize;
    if n == 1 {
        match g.gender {
            Gender::F => return ["одна", "одной", "одной", "одну", "одной", "одной"][c],
            Gender::N => return ["одно", "одного", "одному", "одно", "одним", "одном"][c],
            _ => {}
        }
    }
    if g.case == Case::Acc && g.animate && (1..=4).contains(&n) {
        return SMALL[n][1];
    }
    if n == 2 && g.gender == Gender::F && matches!(g.case, Case::Nom | Case::Acc) {
        return "две";
    }
    SMALL[n][c]
}

fn triad(n: usize, g: Gram) -> String {
    let mut v = Vec::new();
    if n >= 100 {
        v.push(HUNDREDS[n / 100 - 1][g.case as usize]);
    }
    let rest = n % 100;
    if rest >= 20 {
        v.push(TENS[rest / 10 - 2][g.case as usize]);
    }
    let end = if rest < 20 { rest } else { rest % 10 };
    if end > 0 || n == 0 {
        v.push(unit(end, g));
    }
    v.join(" ")
}

fn scale(i: usize, n: usize, c: Case) -> String {
    let kind = category(n as u128);
    if i == 1 {
        let row = match c {
            Case::Nom => ["тысяча", "тысячи", "тысяч"],
            Case::Acc => ["тысячу", "тысячи", "тысяч"],
            Case::Gen => ["тысячи", "тысяч", "тысяч"],
            Case::Dat => ["тысяче", "тысячам", "тысячам"],
            Case::Ins => ["тысячей", "тысячами", "тысячами"],
            Case::Prep => ["тысяче", "тысячах", "тысячах"],
        };
        return row[kind].into();
    }
    let suffix = match c {
        Case::Nom | Case::Acc => ["", "а", "ов"][kind],
        Case::Gen => {
            if kind == 0 {
                "а"
            } else {
                "ов"
            }
        }
        Case::Dat => {
            if kind == 0 {
                "у"
            } else {
                "ам"
            }
        }
        Case::Ins => {
            if kind == 0 {
                "ом"
            } else {
                "ами"
            }
        }
        Case::Prep => {
            if kind == 0 {
                "е"
            } else {
                "ах"
            }
        }
    };
    format!("{}{suffix}", SCALES[i])
}

pub fn card(mut n: u128, mut g: Gram) -> String {
    if n == 0 {
        return triad(0, g);
    }
    // Animate 2–4 use the genitive in the accusative only when standalone.
    // See Gramota 295320: "двух котов", but "двадцать два кота".
    if n > 4 && category(n) == 1 {
        g.animate = false;
    }
    let mut parts = Vec::new();
    for i in 0..SCALES.len() {
        if n == 0 {
            break;
        }
        let group = (n % 1000) as usize;
        if group != 0 {
            if i == 0 {
                parts.push(triad(group, g));
            } else {
                let sg = Gram {
                    case: g.case,
                    gender: if i == 1 { Gender::F } else { Gender::M },
                    ..Gram::default()
                };
                parts.push(format!("{} {}", triad(group, sg), scale(i, group, g.case)));
            }
        }
        n /= 1000;
    }
    parts.reverse();
    parts.join(" ")
}

pub fn collective(n: usize, g: Gram) -> Option<String> {
    let base = [
        "двое",
        "трое",
        "четверо",
        "пятеро",
        "шестеро",
        "семеро",
        "восьмеро",
        "девятеро",
        "десятеро",
    ];
    let head = *base.get(n.checked_sub(2)?)?;
    if g.case == Case::Nom || (g.case == Case::Acc && !g.animate) {
        return Some(head.into());
    }
    let stem = if n == 2 {
        "дво"
    } else if n == 3 {
        "тро"
    } else {
        head.strip_suffix('о')?
    };
    let vowel = if n <= 3 { "и" } else { "ы" };
    let suffix = match g.case {
        Case::Dat => "м",
        Case::Ins => "ми",
        _ => "х",
    };
    Some(format!("{stem}{vowel}{suffix}"))
}
