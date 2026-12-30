const SMALL: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 10] = [
    "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];
const SCALES: [&str; 12] = [
    "",
    "thousand",
    "million",
    "billion",
    "trillion",
    "quadrillion",
    "quintillion",
    "sextillion",
    "septillion",
    "octillion",
    "nonillion",
    "decillion",
];
const IRREGULAR: [(&str, &str); 7] = [
    ("one", "first"),
    ("two", "second"),
    ("three", "third"),
    ("five", "fifth"),
    ("eight", "eighth"),
    ("nine", "ninth"),
    ("twelve", "twelfth"),
];

pub(crate) fn compound(tens: &str, remainder: &str) -> bool {
    if !TENS[2..].contains(&tens) {
        return false;
    }
    // Dates may have a comma after an ordinal, fraction names may be plural.
    let tail = remainder.strip_suffix(',').unwrap_or(remainder);
    SMALL[1..10].contains(&tail)
        || matches!(
            tail.strip_suffix('s').unwrap_or(tail),
            "first"
                | "second"
                | "third"
                | "fourth"
                | "fifth"
                | "sixth"
                | "seventh"
                | "eighth"
                | "ninth"
        )
}

fn triad(n: usize) -> String {
    let tens = n % 100;
    let mut group = String::new();
    if n >= 100 {
        group.push_str(SMALL[n / 100]);
        group.push_str(" hundred");
    }
    if tens > 0 {
        if n >= 100 {
            group.push(' ');
        }
        if tens < 20 {
            group.push_str(SMALL[tens]);
        } else {
            group.push_str(TENS[tens / 10]);
            if !tens.is_multiple_of(10) {
                group.push('-');
                group.push_str(SMALL[tens % 10]);
            }
        }
    }
    group
}

pub(crate) fn card(mut n: u128) -> String {
    if n == 0 {
        return "zero".into();
    }
    let mut groups = Vec::new();
    for scale in SCALES {
        if n == 0 {
            break;
        }
        let g = (n % 1000) as usize;
        if g > 0 {
            let mut s = triad(g);
            if !scale.is_empty() {
                s.push(' ');
                s.push_str(scale);
            }
            groups.push(s);
        }
        n /= 1000;
    }
    groups.reverse();
    groups.join(" ")
}

pub(super) fn ordinal(n: u128) -> String {
    let s = card(n);
    let at = s.rfind([' ', '-']).map_or(0, |i| i + 1);
    let (prefix, last) = s.split_at(at);
    if let Some((_, ord)) = IRREGULAR.iter().find(|(k, _)| *k == last) {
        return format!("{prefix}{ord}");
    }
    if let Some(stem) = s.strip_suffix('y') {
        return format!("{stem}ieth");
    }
    format!("{s}th")
}

pub(super) fn suffix(n: u128) -> &'static str {
    if matches!(n % 100, 11..=13) {
        return "th";
    }
    match n % 10 {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

pub(crate) fn parse(text: &str, ord: bool) -> Option<u128> {
    let mut parts: Vec<&str> = text.split_whitespace().collect();
    if parts.is_empty() || parts.len() > 80 {
        return None;
    }
    let ending;
    if ord {
        let last = parts.pop()?;
        ending = if let Some((k, _)) = IRREGULAR.iter().find(|(_, ord)| *ord == last) {
            k.to_string()
        } else if let Some(stem) = last.strip_suffix("ieth") {
            format!("{stem}y")
        } else {
            last.strip_suffix("th")?.to_owned()
        };
        parts.push(&ending);
    }
    let mut value = 0u128;
    let mut group = 0u128;
    let mut ceiling = SCALES.len();
    for w in parts {
        if let Some(k) = SMALL.iter().position(|&s| s == w) {
            group += k as u128;
        } else if let Some(k) = TENS.iter().position(|&s| s == w) {
            group += k as u128 * 10;
        } else if w == "hundred" {
            group = group.checked_mul(100)?;
        } else {
            let pos = SCALES.iter().position(|&s| s == w)?;
            if pos >= ceiling || group == 0 {
                return None;
            }
            ceiling = pos;
            value += group * 1000u128.pow(pos as u32);
            group = 0;
        }
        if group >= 1000 {
            return None;
        }
    }
    let n = value + group;
    let expected = if ord { ordinal(n) } else { card(n) };
    (expected.replace('-', " ") == text).then_some(n)
}
