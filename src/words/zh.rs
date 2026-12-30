const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const RANKS: [&str; 4] = ["", "十", "百", "千"];
const SCALES: [&str; 4] = ["", "万", "亿", "万亿"];

pub(crate) fn card(n: u128, liang: bool) -> String {
    if n == 0 {
        return "零".into();
    }
    let mut output = String::new();
    let mut gap = false;
    for k in (0..4).rev() {
        let g = (n / 10000u128.pow(k as u32) % 10000) as usize;
        if g == 0 {
            gap |= !output.is_empty();
            continue;
        }
        if !output.is_empty() && (gap || g < 1000) {
            output.push('零');
        }
        gap = false;
        let mut started = false;
        for i in (0..4).rev() {
            let d = g / 10usize.pow(i as u32) % 10;
            if d == 0 {
                gap |= started;
                continue;
            }
            if gap {
                output.push('零');
                gap = false;
            }
            if !(d == 1 && i == 1 && output.is_empty()) {
                let use_liang = liang && d == 2 && (i >= 2 || (k > 0 && g == 2));
                output.push(if use_liang { '两' } else { DIGITS[d] });
            }
            output.push_str(RANKS[i]);
            started = true;
        }
        output.push_str(SCALES[k]);
        gap = false;
    }
    output
}

fn group(s: &str) -> Option<u128> {
    let mut pending = 0u128;
    let mut value = 0;
    for c in s.chars() {
        let mult = match c {
            '千' => 1000,
            '百' => 100,
            '十' => 10,
            _ => {
                pending = DIGITS.iter().position(|&d| d == c)? as u128;
                continue;
            }
        };
        value += pending.max(1) * mult;
        pending = 0;
    }
    value += pending;
    (value < 10000).then_some(value)
}

pub(crate) fn parse(s: &str) -> Option<u128> {
    if s.len() > 256 || s.is_empty() {
        return None;
    }
    let s = s.replace('〇', "零");
    let plain = s.replace('两', "二");
    let mut tail = plain.as_str();
    let mut n = 0u128;
    for k in (1..=3).rev() {
        if let Some((a, b)) = tail.split_once(SCALES[k]) {
            n += group(a)? * 10000u128.pow(k as u32);
            tail = b;
        }
    }
    n += group(tail)?;
    if n == 2 && s == "两" {
        return Some(n);
    }
    // A speaker can choose 二 or 两 independently at each allowed rank.
    let shape = card(n, true);
    (shape.len() == s.len()
        && shape
            .chars()
            .zip(s.chars())
            .all(|(expected, actual)| expected == actual || (expected == '两' && actual == '二')))
    .then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_bridges() {
        for (n, s) in [
            (0, "零"),
            (10, "十"),
            (11, "十一"),
            (20, "二十"),
            (101, "一百零一"),
            (110, "一百一十"),
            (1010, "一千零一十"),
            (10010, "一万零一十"),
            (10001, "一万零一"),
            (100000001, "一亿零一"),
            (100010000, "一亿零一万"),
            (1000000000000, "一万亿"),
            (1000100010001, "一万亿零一亿零一万零一"),
        ] {
            assert_eq!(card(n, false), s, "{n}");
            assert_eq!(parse(s), Some(n));
        }
        assert_eq!(card(22002, true), "两万两千零二");
        assert_eq!(parse("一百二"), None);
    }
}
