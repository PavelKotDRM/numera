//! The inverse of the controlled mathematical reading. Delimiters are
//! matched before atom decoding, including the unspaced Chinese phrases.
//! We reuse the formula parser so the same precedence and limits apply.
use super::{
    lex::Token::{self, *},
    *,
};

#[derive(Clone)]
enum Piece {
    Key(&'static str),
    Atom(Token),
}

fn invalid() -> Fault {
    Fault::unsupported(crate::tr().spoken_subset())
}

fn tokenize(job: &Job, text: &str) -> Res<Vec<Piece>> {
    let l = job.lang;
    let m = &l.pack().math;
    let mut dict = m.terms.to_vec();
    match l {
        Locale::Ru => dict.extend([
            ("=", "равна"),
            ("!=", "не равна"),
            ("≈", "приблизительно равна"),
            ("°", "градуса"),
            ("°", "градусов"),
            ("°", "градусу"),
            ("°", "градусам"),
        ]),
        Locale::En => dict.push(("°", "degrees")),
        _ => {}
    }
    for op in [
        "+", "-", "*", "/", "=", "<", ">", "<=", ">=", "!=", "≈", "^",
    ] {
        dict.push((op, operator(l, op)?));
    }
    for f in ["sin", "cos", "tan", "abs", "ln", "log"] {
        dict.push((f, function(l, f)?));
    }
    dict.extend([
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
    dict.retain(|(_, s)| !s.is_empty());
    // “degree” is also a Content MathML qualifier. A function wins
    // an equal-length match only when its argument list follows.
    dict.sort_by_key(|(key, s)| (std::cmp::Reverse(s.len()), !key.starts_with("fn/")));
    let mut result = vec![];
    let mut rest = text;
    let mut raw = text;
    let spaced = !l.pack().numbers.space.is_empty();
    let operator_prefix = named_term(l, "operator");
    let atom = |s: &str| -> Res<Piece> {
        let decoded = unique(atoms(job, s.trim()))?;
        Ok(Piece::Atom(match decoded {
            Expr::Number { literal } => Number(literal),
            Expr::Identifier { name } => Id(name),
            _ => return Err(invalid()),
        }))
    };
    while !rest.is_empty() {
        if result.len() > limits::TOKENS * 3 {
            return Err(Fault::limit("tokens"));
        }
        job.budget.check()?;
        if rest.starts_with('"') {
            let prefix = &raw[..raw.len() - rest.len()];
            if !prefix.trim().is_empty() {
                result.push(atom(prefix)?)
            }
            let (value, tail) = literal::quoted(rest)?;
            result.push(Piece::Atom(Text(value)));
            rest = tail.trim_start();
            raw = rest;
        } else if let Some(label) = operator_prefix.and_then(|s| rest.strip_prefix(s))
            && let Some((name, word)) = operator_terms(l)
                .filter(|(_, s)| {
                    label
                        .trim_start()
                        .strip_prefix(s)
                        .is_some_and(|tail| !spaced || tail.is_empty() || tail.starts_with(' '))
                })
                .max_by_key(|(_, s)| s.len())
        {
            let prefix = &raw[..raw.len() - rest.len()];
            if !prefix.trim().is_empty() {
                result.push(atom(prefix)?);
            }
            result.extend([Id("operator".into()), Left, Text(name.into()), Right].map(Piece::Atom));
            rest = label.trim_start()[word.len()..].trim_start();
            raw = rest;
        } else if let Some((key, word)) = dict.iter().find(|(key, word)| {
            rest.strip_prefix(word).is_some_and(|tail| {
                (!spaced || tail.is_empty() || tail.starts_with(' '))
                    && key.strip_prefix("fn/").is_none_or(|name| {
                        named_constant(name) || tail.trim_start().starts_with(m.open)
                    })
            })
        }) {
            let prefix = &raw[..raw.len() - rest.len()];
            if !prefix.trim().is_empty() {
                let dative = l == Locale::Ru
                    && *key == "°"
                    && matches!(
                        result
                            .iter()
                            .rev()
                            .find(|p| !matches!(p, Piece::Key("+" | "-"))),
                        Some(Piece::Key("=" | "!=" | "≈"))
                    );
                if dative {
                    let n = decimal::read_case(
                        l,
                        &words::normalize(l, prefix.trim()),
                        job.mode,
                        false,
                        words::Case::Dat,
                    )?;
                    result.push(Piece::Atom(Number(n.canonical())));
                } else if l == Locale::Zh && *key == "°" && prefix == "两" {
                    result.push(Piece::Atom(Number("2".into())));
                } else {
                    result.push(atom(prefix)?);
                }
            }
            result.push(if let Some(name) = key.strip_prefix("fn/") {
                Piece::Atom(Id(name.to_owned()))
            } else {
                Piece::Key(key)
            });
            rest = rest[word.len()..].trim_start();
            raw = rest;
        } else if spaced {
            rest = rest.split_once(' ').map_or("", |(_, tail)| tail);
        } else {
            rest = &rest[rest.chars().next().unwrap().len_utf8()..];
        }
    }
    if !raw.trim().is_empty() {
        result.push(atom(raw)?);
    }
    Ok(result)
}

struct Reader<'a> {
    words: &'a [Piece],
    lang: Locale,
}

impl Reader<'_> {
    fn key(&self) -> &'static str {
        match self.words.first() {
            Some(Piece::Key(k)) => k,
            Some(Piece::Atom(_)) => "atom",
            None => "",
        }
    }
    fn take(&mut self) -> Res<Piece> {
        let (first, rest) = self.words.split_first().ok_or_else(invalid)?;
        self.words = rest;
        Ok(first.clone())
    }
    fn expect(&mut self, key: &str) -> Res<()> {
        if self.key() != key {
            return Err(invalid());
        }
        self.take()?;
        Ok(())
    }
    fn variable(&mut self) -> Res<String> {
        if let Piece::Atom(Id(name)) = self.take()? {
            Ok(name)
        } else {
            Err(invalid())
        }
    }

    fn between(&mut self, key: &str, end: &str, d: usize) -> Res<Vec<Token>> {
        self.expect(key)?;
        let value = self.sequence(&[end], d + 1)?;
        self.expect(end)?;
        Ok(value)
    }

    fn large(&mut self, op: &'static str, d: usize) -> Res<Vec<Token>> {
        let mut out = vec![Large(op)];
        if !matches!(self.key(), "lower" | "at" | "upper" | "body" | "integrand") {
            return Ok(out);
        }
        let end = match op {
            "∑" => "end_sum",
            "∏" => "end_prod",
            "lim" => "end_lim",
            "⋃" | "⋂" => "end_family",
            _ => "end_int",
        };
        let stops = ["lower", "at", "upper", "body", "integrand", "wrt", end];
        while matches!(self.key(), "lower" | "at" | "upper" | "body" | "integrand") {
            match self.key() {
                "lower" | "at" => out.push(Sub),
                "upper" => out.push(Op("^")),
                _ => {}
            }
            self.take()?;
            out.push(Brace);
            out.extend(self.sequence(&stops, d + 1)?);
            out.push(EndBrace);
        }
        while self.key() == "wrt" {
            self.take()?;
            out.extend([Differential, Id(self.variable()?)]);
        }
        self.expect(end)?;
        Ok(out)
    }

    fn derivative(&mut self, partial: bool, d: usize) -> Res<Vec<Token>> {
        let n = if self.key() == "order" {
            self.take()?;
            let Piece::Atom(Number(n)) = self.take()? else {
                return Err(invalid());
            };
            n.parse::<usize>().map_err(|_| invalid())?
        } else {
            1
        };
        if n > limits::DEPTH {
            return Err(Fault::limit("derivative_order"));
        }
        let arg = if self.key() == "of" {
            self.take()?;
            Some(self.sequence(&["wrt"], d + 1)?)
        } else {
            None
        };
        let mut vars = vec![];
        while self.key() == "wrt" {
            self.take()?;
            vars.push(self.variable()?);
        }
        if n != vars.len() || n == 0 {
            return Err(invalid());
        }
        self.expect("end_diff")?;
        let mut out = vec![Differentiate(partial, vars)];
        if let Some(a) = arg {
            out.push(Brace);
            out.extend(a);
            out.push(EndBrace);
        }
        Ok(out)
    }

    fn table(&mut self, style: MatrixStyle, d: usize) -> Res<Vec<Token>> {
        let system = matches!(style, MatrixStyle::System | MatrixStyle::Aligned);
        let row = if system { "equation" } else { "row" };
        let end = if system { "end_cases" } else { "end_table" };
        let mut out = vec![Begin(style)];
        while self.key() == row {
            self.take()?;
            if out.len() > 1 {
                out.push(Line);
            }
            out.extend(self.sequence(&[row, end], d + 1)?);
        }
        self.expect(end)?;
        out.push(Finish(style));
        Ok(out)
    }

    fn pair(&mut self, key: &str, d: usize) -> Res<Vec<Token>> {
        let (middle, end) = match key {
            "fraction" => ("over", "frac_end"),
            "binom" => ("choose", "end_binom"),
            _ => return Err(invalid()),
        };
        let mut first = self.sequence(&[middle], d + 1)?;
        let mut second = self.between(middle, end, d)?;
        if key == "fraction" && self.lang.pack().math.denominator_first {
            std::mem::swap(&mut first, &mut second);
        }
        let mut out = vec![
            if key == "fraction" {
                Fraction
            } else {
                Binomial
            },
            Brace,
        ];
        out.extend(first);
        out.extend([EndBrace, Brace]);
        out.extend(second);
        out.push(EndBrace);
        Ok(out)
    }

    fn quantifier(&mut self, key: &'static str, d: usize) -> Res<Vec<Token>> {
        let mut out = vec![Quant(key), Brace];
        out.extend(self.sequence(&["such", "end_q"], d + 1)?);
        out.push(EndBrace);
        if self.key() == "such" {
            self.take()?;
            out.extend([Colon, Brace]);
            out.extend(self.sequence(&["end_q"], d + 1)?);
            out.push(EndBrace);
        }
        self.expect("end_q")?;
        Ok(out)
    }

    fn sequence(&mut self, stops: &[&str], depth: usize) -> Res<Vec<Token>> {
        if depth > limits::DEPTH {
            return Err(Fault::limit("depth"));
        }
        let mut out = vec![];
        let mut powers = vec![];
        while !self.words.is_empty() && !stops.contains(&self.key()) {
            let piece = self.take()?;
            let key = match piece {
                Piece::Atom(t) => {
                    out.push(t);
                    continue;
                }
                Piece::Key(k) => k,
            };
            match key {
                "open" => out.push(Left),
                "close" => out.push(Right),
                "frac_end" | "end_diff" | "end_cases" | "end_table" => return Err(invalid()),
                "fraction" | "binom" => out.extend(self.pair(key, depth)?),
                "sub" => out.extend([Sub, Brace]),
                "end_sub" => out.push(EndBrace),
                "set" => out.push(SetOpen),
                "end_set" => out.push(SetClose),
                "vector" => out.push(Angle),
                "end_vector" => out.push(EndAngle),
                "tuple" => out.push(Left),
                "end_tuple" => out.push(Right),
                "interval" => out.push(Bracket),
                "end_interval" => out.push(EndBracket),
                "sep" => out.push(Comma),
                "derivative" | "partial" => out.extend(self.derivative(key == "partial", depth)?),
                "grad" => out.push(Prefix("∇")),
                "perp" => out.push(Op("⊥")),
                "cross_mark" => out.push(Op("×")),
                "∇²" => out.extend([Prefix("∇"), Op("^"), Number("2".into())]),
                "vec" => out.push(Prefix("vec")),
                "∇·" => out.extend([Prefix("∇"), Op("·")]),
                "∇×" => out.extend([Prefix("∇"), Op("×")]),
                "∀" | "∃" | "∃!" | "∄" if self.key() != "" => {
                    out.extend(self.quantifier(key, depth)?)
                }
                "sqrt" => out.push(SquareRoot),
                "root" => {
                    let mut deg = self.sequence(&["integrand"], depth + 1)?;
                    self.expect("integrand")?;
                    if deg.first() == Some(&Left) && deg.last() == Some(&Right) {
                        deg.remove(0);
                        deg.pop();
                    }
                    out.extend([SquareRoot, Bracket]);
                    out.extend(deg);
                    out.push(EndBracket);
                }
                "^" => {
                    powers.push(out.len());
                    out.push(Op("^"));
                }
                "power_end" => {
                    powers.pop().ok_or_else(invalid)?;
                }
                "root_end" if self.lang.pack().math.radicand_first => {
                    let i = powers.pop().ok_or_else(invalid)?;
                    out[i] = Op("radical");
                }
                _ if MatrixStyle::from_name(key).is_some() => {
                    out.extend(self.table(MatrixStyle::from_name(key).unwrap(), depth)?)
                }
                _ if lex::function(key) => out.push(Function(key.into())),
                _ => match symbols::token(key).ok_or_else(invalid)? {
                    Large(op) => out.extend(self.large(op, depth)?),
                    t => out.push(t),
                },
            }
            if out.len() > limits::TOKENS {
                return Err(Fault::limit("tokens"));
            }
        }
        if !powers.is_empty() && !self.lang.pack().math.power_end.is_empty() {
            return Err(invalid());
        }
        Ok(out)
    }
}

pub(super) fn parse(job: &mut Job, text: &str) -> Res<Expr> {
    let pieces = tokenize(job, text)?;
    if matches!(pieces.as_slice(), [Piece::Key("^")]) {
        return Ok(Expr::Symbol { symbol: "^".into() });
    }
    let mut reader = Reader {
        words: &pieces,
        lang: job.lang,
    };
    let mut tokens = reader.sequence(&[], 1)?;
    tokens.push(End);
    parser::parse_tokens(job, tokens)
}
