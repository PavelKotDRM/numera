//! Forward-only reading of running technical text. Keep the original in
//! Output.value, since punctuation and casing are not recoverable by ear.
mod angle;
mod formula;
pub(crate) mod lex;
mod russian;
use crate::{
    Locale,
    engine::{self, Answer, Fault, Job, Res},
    identifier, limits, measure,
    number::{self, Number},
    numeric::decimal,
    words,
};
use lex::{digit, gap, greek, letter, word_len};

pub(crate) fn starts_equation(s: &str) -> bool {
    angle::head(s).is_some()
}

// A period can both terminate an abbreviation and separate sentences.
// The next sentence may begin with a lowercase variable, e.g. α=30°.
pub(crate) fn sentence_stop(tail: &str) -> bool {
    let next = tail.trim_start_matches(|c| gap(c) || c == '\t');
    next.is_empty()
        || next.starts_with(['\r', '\n'])
        || next.starts_with(char::is_uppercase)
        || starts_equation(next)
        || formula::starts(next)
}

// A number after a sentence stop can begin a new quantity. Keep this
// separate from dates, where «в 2024 г. 1 ГВт» is a single phrase.
pub(crate) fn next_number(tail: &str) -> bool {
    let s = tail.trim_start();
    s.len() < tail.len()
        && s.strip_prefix(['+', '-', '−'])
            .unwrap_or(s)
            .starts_with(|c| engine::normalize_char(c).is_ascii_digit())
}

const TERMINAL: [char; 7] = ['.', '?', '!', '…', '。', '？', '！'];

fn has_sentence(s: &str) -> bool {
    s.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '»' | '”' | '"' | ')' | ']'))
        .ends_with(TERMINAL)
        || s.match_indices(TERMINAL).any(|(i, mark)| {
            let tail = &s[i + mark.len()..];
            tail.starts_with(char::is_whitespace) && (mark != "." || sentence_stop(tail))
        })
}

fn read_word(l: Locale, s: &str) -> String {
    if !s.chars().any(greek) || s.chars().any(|c| digit(c).is_some()) {
        return s.into();
    }
    // Read a letter in "β-излучение" without respelling the Russian word.
    let mut out = String::new();
    let mut was_greek = false;
    for c in s.chars() {
        if greek(c)
            && let Some(name) = identifier::letter_name(l, engine::normalize_char(c))
        {
            if was_greek || out.ends_with(letter) {
                out.push(' ');
            }
            out.push_str(name);
            was_greek = true;
        } else {
            if was_greek && letter(c) {
                out.push(' ');
            }
            out.push(c);
            was_greek = false;
        }
    }
    out
}

// A dimension separator is read only between digits. The last measurement
// is still parsed normally, including its unit and grammatical agreement.
pub(crate) fn dimension(l: Locale, tail: &str) -> Option<(&'static str, usize)> {
    let second = tail
        .trim_start_matches(gap)
        .strip_prefix(['×', 'x', 'х'])?
        .trim_start_matches(gap);
    if !second.starts_with(|c| digit(c).is_some()) {
        return None;
    }
    let by = match l {
        Locale::Ru => " на",
        Locale::Zh => "乘",
        _ => " by",
    };
    Some((by, tail.len() - second.len()))
}

fn number_sign(l: Locale, s: &str) -> Option<(&'static str, usize)> {
    let rest = s
        .strip_prefix(['№', '#'])
        .or_else(|| s.strip_prefix("No."))?
        .trim_start_matches(gap);
    if !rest.starts_with(|c| digit(c).is_some()) {
        return None;
    }
    let name = match l {
        Locale::Ru => "номер ",
        Locale::Zh => "编号",
        _ => "number ",
    };
    Some((name, s.len() - rest.len()))
}

fn speak_number(l: Locale, n: &Number) -> Res<String> {
    if n.fraction.is_empty() && number::unpad(&n.whole).len() > limits::word_digits(l) {
        Ok(l.join(&[words::sign(l, n.sign), &words::digits(l, &n.whole, false)?]))
    } else {
        decimal::speak(l, n, false, Default::default())
    }
}

/// The same longest-match rule applies to adjacent and spaced quantities.
pub(crate) fn unit_after(job: &Job, tail: &str) -> Res<Option<(measure::Unit, usize, bool)>> {
    let builtin = measure::in_text(job.lang, tail);
    let (unit, used, custom) = if let Some((u, n)) = job.dictionaries.unit_in_text(tail)
        && builtin.as_ref().is_none_or(|(_, len)| n >= *len)
    {
        (u.clone(), n, true)
    } else if let Some((u, n)) = builtin {
        (u, n, false)
    } else {
        return Ok(None);
    };
    // Disallow a partial unit match inside a compound word. A numerical
    // range such as 5km-10km has a second complete quantity after the dash.
    if tail.starts_with(letter)
        && let Some(right) = tail[used..].strip_prefix(['-', '‐', '‑', '–', '—'])
        && right.starts_with(|c| letter(c) || digit(c).is_some())
    {
        let Some((_, n)) = measure::number_prefix(job.lang, right, crate::Kind::Text)? else {
            return Ok(None);
        };
        let suffix = &right[n..];
        if suffix.starts_with(letter)
            && measure::in_text(job.lang, suffix).is_none()
            && job.dictionaries.unit_in_text(suffix).is_none()
        {
            return Ok(None);
        }
    }
    Ok(Some((unit, used, custom)))
}

fn read_numeric(job: &Job, s: &str, before: &str) -> Res<Option<(String, usize)>> {
    let l = job.lang;
    let Some((mut n, len)) = measure::number_prefix(l, s, crate::Kind::Text)? else {
        return Ok(None);
    };
    let tail = &s[len..];
    if l == Locale::Ru
        && let Some((year, used)) = russian::year(before, &n, tail)
    {
        return Ok(Some((year, len + used)));
    }
    if let Some((by, used)) = dimension(l, tail) {
        n.apply(job.mode);
        return Ok(Some((format!("{}{by}", speak_number(l, &n)?), len + used)));
    }

    if let Some((unit, used, custom)) = unit_after(job, tail)? {
        if custom {
            job.used_custom_unit();
        }
        n.apply(job.mode);
        let text = if l == Locale::Ru {
            russian::measured(before, &n, &unit)?
        } else {
            unit.speak(l, &n)?
        };
        return Ok(Some((text, len + used)));
    }

    // An unrecognized suffix is part of the word, not a unit.
    if tail.starts_with(letter) {
        let span = word_len(s);
        if span > len {
            return Ok(Some((s[..span].into(), span)));
        }
    }
    n.apply(job.mode);
    if l == Locale::Ru
        && let Some(lower) = russian::lower_bound(job, before, &n, tail)?
    {
        return Ok(Some((lower, len)));
    }
    Ok(Some((speak_number(l, &n)?, len)))
}

// Standalone unit names in a legend have no numeric prefix. Require a
// complete symbol, with single letters restricted to delimited lists.
fn symbol_in_prose(l: Locale, before: &str, s: &str) -> Option<(String, usize)> {
    let c = s.chars().next()?;
    if !(letter(c)
        || matches!(
            c,
            '°' | '℃' | '℉' | '%' | '‰' | '‱' | '㌀'..='㏿' | 'ℓ' | 'Å' | 'K'
        ))
    {
        return None;
    }
    let close = |ch| {
        matches!(
            ch,
            ',' | ';'
                | ':'
                | '!'
                | '?'
                | '.'
                | '。'
                | '、'
                | '，'
                | '；'
                | '：'
                | ')'
                | ']'
                | '»'
                | '）'
        )
    };
    let end = s
        .char_indices()
        .find(|&(i, c)| i > limits::FIELD_BYTES || c.is_whitespace() || close(c))
        .map_or(s.len(), |(i, _)| i);
    if end == 0 || end > limits::FIELD_BYTES {
        return None;
    }
    let symbol = &s[..end];

    if symbol.chars().all(greek) {
        return None;
    }
    let structured = symbol.contains([
        '·', '⋅', '∙', '•', '/', '⁄', '²', '³', '⁻', '^', '°', '℃', '℉', 'Ω', 'Ω', 'µ', 'μ',
    ]) || matches!(c, '㌀'..='㏿');
    let list_item = before
        .trim_end_matches(gap)
        .ends_with([':', ',', ';', '(', '[', '«', '：', '（', '、', '，', '；'])
        && s[end..].chars().next().is_none_or(close);
    let common = matches!(
        symbol,
        "км" | "кг"
            | "мм"
            | "мл"
            | "мкм"
            | "мг"
            | "Гц"
            | "Вт"
            | "Ом"
            | "Па"
            | "Дж"
            | "шт"
            | "km"
            | "kg"
            | "mm"
            | "mg"
            | "cm"
            | "mL"
            | "Hz"
            | "Pa"
            | "kWh"
            | "KiB"
            | "MiB"
            | "GiB"
    ) || symbol.chars().any(char::is_uppercase)
        && symbol.chars().any(char::is_lowercase);
    if !list_item && !common && !structured {
        return None;
    }

    if !structured && symbol.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    Some((measure::standalone(l, symbol)?, end))
}

/// One cursor for general prose. Specialized readers may consume their own
/// tokens and delegate all other input to the ordinary reader.
pub(crate) struct Reader<'a> {
    job: &'a Job,
    source: &'a str,
    pub(crate) rest: &'a str,
    out: String,
    after_number: bool,
    first_spoken: Option<usize>,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(job: &'a Job, source: &'a str) -> Self {
        Self {
            job,
            source,
            rest: source,
            out: String::with_capacity(source.len()),
            after_number: false,
            first_spoken: None,
        }
    }
    pub(crate) fn before(&self) -> &'a str {
        &self.source[..self.source.len() - self.rest.len()]
    }

    pub(crate) fn emit(&mut self, label: &str, used: usize, number: bool) -> Res<()> {
        self.job.budget.check()?;
        if self.out.len() + label.len() > limits::RESPONSE_BYTES {
            return Err(Fault::limit("response_bytes"));
        }
        debug_assert!(used > 0);
        self.out.push_str(label);
        self.rest = &self.rest[used..];
        self.after_number = number;
        Ok(())
    }

    // Keep fragments such as a unit name or an isolated number usable
    // inline. An equation is a clause even without a terminal full stop.
    // Inspect the rendered prefix, where an abbreviation's non-terminal
    // period has already been consumed. Never recase the user's own text.
    fn sentence_initial(&mut self, equation: bool) -> bool {
        let before = self.out.trim_end_matches(|c: char| {
            c.is_whitespace() || matches!(c, '«' | '»' | '“' | '”' | '"' | '(' | ')' | '[' | ']')
        });
        if before.is_empty() {
            if equation {
                return true;
            }
            // Wait for the rendered sentence. A dot inside a date or a
            // telephone extension in the source need not be a full stop.
            self.first_spoken = Some(self.out.len());
            return false;
        }
        if let Some(prefix) = before.strip_suffix('.')
            && let Some(abbr) = prefix.split_whitespace().next_back()
            && abbr.len() <= 16
            && matches!(
                abbr.to_lowercase().as_str(),
                "тел"
                    | "моб"
                    | "доб"
                    | "рис"
                    | "табл"
                    | "стр"
                    | "см"
                    | "напр"
                    | "tel"
                    | "ext"
                    | "fig"
                    | "no"
                    | "eq"
                    | "e.g"
                    | "i.e"
            )
        {
            return false;
        }
        before.ends_with(TERMINAL)
    }

    fn spoken(&mut self, mut phrase: String, used: usize, number: bool) -> Res<()> {
        if self.sentence_initial(false) {
            words::capitalize_at(&mut phrase, 0);
        }
        self.emit(&phrase, used, number)
    }

    pub(crate) fn step(&mut self) -> Res<()> {
        let job = self.job;
        let s = self.rest;
        let c = s.chars().next().expect("nonempty input");
        let before = self.before();
        if let Some((entry, used)) = job.dictionaries.prose(before, s) {
            return self.emit(job.dictionary_reading(entry), used, false);
        }
        if (greek(c) || c == '\\' || c.is_ascii_alphabetic())
            && let Some((mut phrase, used, indexed)) = angle::read(job, before, s)?
        {
            // A bare Latin designator keeps its case. Indexed variables
            // are spoken as words and follow normal sentence capitalization.
            if (indexed || !c.is_ascii_alphabetic()) && self.sentence_initial(true) {
                words::capitalize_at(&mut phrase, 0);
            }
            return self.emit(&phrase, used, true);
        }
        if job.kind == crate::Kind::Text
            && (c.is_ascii_alphanumeric() || greek(c) || matches!(c, '(' | '\\' | '$'))
            && let Some((mut phrase, used)) = formula::read(job, before, s)
        {
            if self.sentence_initial(true) {
                words::capitalize_at(&mut phrase, 0);
            }
            return self.emit(&phrase, used, true);
        }
        if !self.after_number
            && let Some((phrase, used)) = crate::phone::in_text(job.lang, before, s)?
        {
            return self.spoken(phrase, used, false);
        }
        if !self.after_number
            && c.is_ascii_digit()
            && let Some((phrase, used)) = crate::calendar::in_text(job, before, s)
        {
            return self.spoken(phrase, used, false);
        }
        let sign = !self.after_number && matches!(engine::normalize_char(c), '+' | '-');
        if (sign || engine::normalize_char(c).is_ascii_digit() || c == '.' && !self.after_number)
            && let Some((label, used)) = read_numeric(job, s, before)?
        {
            if self.after_number && job.lang != Locale::Zh {
                self.out.push(' ');
            }
            return self.spoken(label, used, true);
        }
        if c == '±'
            && s[c.len_utf8()..]
                .trim_start_matches(gap)
                .starts_with(|v| digit(v).is_some())
        {
            if !self.out.is_empty()
                && !self.out.ends_with(char::is_whitespace)
                && job.lang != Locale::Zh
            {
                self.out.push(' ');
            }
            let name = match job.lang {
                Locale::Ru => "плюс-минус",
                Locale::Zh => "正负",
                _ => "plus or minus",
            };
            self.spoken(name.into(), c.len_utf8(), false)?;
            if !self.rest.starts_with(char::is_whitespace) && job.lang != Locale::Zh {
                self.out.push(' ');
            }
            return Ok(());
        }
        if let Some((name, used)) = number_sign(job.lang, s) {
            return self.spoken(name.into(), used, false);
        }
        if let Some((name, used)) = symbol_in_prose(job.lang, before, s) {
            return self.spoken(name, used, false);
        }
        if letter(c) {
            let word = &s[..word_len(s)];
            let label = read_word(job.lang, word);
            if greek(c) && label != word {
                return self.spoken(label, word.len(), false);
            }
            return self.emit(&label, word.len(), false);
        }
        if let Some(tail) = s.strip_prefix('\\')
            && let cmd = tail
                .split(|v: char| !v.is_ascii_alphabetic())
                .next()
                .unwrap_or("")
            && let Some(name) =
                identifier::greek(cmd).and_then(|v| identifier::letter_name(job.lang, v))
        {
            if self.out.ends_with(letter) {
                self.out.push(' ');
            }
            self.spoken(name.into(), 1 + cmd.len(), false)?;
            if self.rest.starts_with(|c| digit(c).is_some() || letter(c)) {
                self.out.push(' ');
            }
            return Ok(());
        }
        self.emit(&s[..c.len_utf8()], c.len_utf8(), false)
    }

    pub(crate) fn finish(mut self, rule: &str) -> Answer {
        if let Some(at) = self.first_spoken
            && has_sentence(&self.out)
        {
            words::capitalize_at(&mut self.out, at);
        }
        let mut answer = Answer::new(self.source, self.out);
        answer.rule(rule);
        answer
    }
}

pub(crate) fn convert(job: &Job, source: &str) -> Res<Answer> {
    let trimmed = source.trim();
    if trimmed.len() <= limits::FIELD_BYTES
        && job.dictionaries.prose("", trimmed).is_none()
        && !trimmed.chars().all(greek)
        && (!trimmed.chars().any(|c| c.is_ascii_digit())
            || trimmed.contains('^')
            || trimmed.starts_with("ОКЕИ:")
            || trimmed.starts_with("OKEI:"))
        && let Some(name) = measure::standalone(job.lang, trimmed)
    {
        let mut a = Answer::new(source, source.replacen(trimmed, &name, 1));
        a.rule("text.unit");
        return Ok(a);
    }
    let mut reader = Reader::new(job, source);
    while !reader.rest.is_empty() {
        reader.step()?;
    }
    Ok(reader.finish("text.technical"))
}
