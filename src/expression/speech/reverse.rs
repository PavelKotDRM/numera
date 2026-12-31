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
    Row(usize),
    Wrt(usize),
    Atom(Token),
}

fn invalid() -> Fault {
    Fault::unsupported(crate::tr().spoken_subset())
}

fn atom(job: &Job, s: &str, previous: &[Piece], next: Option<&str>) -> Res<Piece> {
    let l = job.lang;
    let prev = previous
        .iter()
        .rev()
        .find(|p| !matches!(p, Piece::Key("+" | "-")));
    if next == Some("degree") && matches!(prev, Some(Piece::Key("ordinal_power" | "ordinal_root")))
    {
        let gram = Gram {
            case: words::Case::Gen,
            ..Gram::fem()
        };
        let n = words::parse_ordinal(l, &words::normalize(l, s), Some(gram))?;
        return Ok(Piece::Atom(Number(n.to_string())));
    }
    if next == Some("°") && l == Locale::Zh && s == "两" {
        return Ok(Piece::Atom(Number("2".into())));
    }
    if l == Locale::Ru
        && s == "единицы"
        && matches!(prev, Some(Piece::Key("argument" | "interval_to")))
    {
        return Ok(Piece::Atom(Number("1".into())));
    }
    let candidates = atoms(job, s);
    if candidates.is_empty()
        && l == Locale::Ru
        && let Some(Piece::Key(key)) = prev
        && let Some(case) = russian::case(key)
        && let Ok(n) = decimal::read_formula(l, &words::normalize(l, s), job.mode, case)
        && n.sign.is_empty()
    {
        return Ok(Piece::Atom(Number(n.formula_literal(job.mode))));
    }
    let decoded = unique(candidates)?;
    Ok(Piece::Atom(match decoded {
        Expr::Number { literal } => Number(literal),
        Expr::Identifier { name } => Id(name),
        _ => return Err(invalid()),
    }))
}

fn tokenize(job: &Job, text: &str) -> Res<Vec<Piece>> {
    use vocabulary::{Meaning, Vocabulary};
    let l = job.lang;
    let vocab = Vocabulary::get(l);
    let folded = vocabulary::fold(text);
    let mut result = vec![];
    let mut rest = text;
    let mut raw = text;
    let spaced = !l.pack().numbers.space.is_empty();
    while !rest.is_empty() {
        if result.len() > limits::TOKENS * 3 {
            return Err(Fault::limit("tokens"));
        }
        job.budget.check()?;
        let hit = vocab.find(&folded[text.len() - rest.len()..]);
        if hit.is_none() && !rest.starts_with('"') {
            rest = if spaced {
                rest.split_once(' ').map_or("", |(_, tail)| tail)
            } else {
                &rest[rest.chars().next().unwrap().len_utf8()..]
            };
            continue;
        }
        let prefix = raw[..raw.len() - rest.len()].trim();
        if l == Locale::Ru
            && let Some((Meaning::Key("order"), used)) = hit
            && !prefix.is_empty()
            && matches!(result.last(), Some(Piece::Key("partial" | "derivative")))
        {
            let gram = Gram {
                case: words::Case::Gen,
                ..Gram::default()
            };
            let n = words::parse_ordinal(l, &words::normalize(l, prefix), Some(gram))?;
            result.extend([Piece::Key("order"), Piece::Atom(Number(n.to_string()))]);
            rest = rest[used..].trim_start();
            raw = rest;
            continue;
        }
        if !prefix.is_empty() {
            let next = match hit {
                Some((Meaning::Key(key), _)) => Some(key),
                _ => None,
            };
            result.push(atom(job, prefix, &result, next)?);
        }
        if let Some((meaning, used)) = hit {
            match meaning {
                Meaning::Key(key) => result.push(if let Some(name) = key.strip_prefix("fn/") {
                    Piece::Atom(Id(name.to_owned()))
                } else {
                    Piece::Key(key)
                }),
                Meaning::Run("wrt", n) => result.push(Piece::Wrt(n)),
                Meaning::Row(n) => result.push(Piece::Row(n)),
                Meaning::Derivative(kind, n) => result.extend([
                    Piece::Key(kind),
                    Piece::Key("order"),
                    Piece::Atom(Number(n.to_string())),
                ]),
                Meaning::Run(key, n) => result.extend(std::iter::repeat_n(Piece::Key(key), n)),
                Meaning::FromSet(key) => result.extend([Piece::Key("∈"), Piece::Key(key)]),
                Meaning::Operator(name) => result.extend(
                    [Id("operator".into()), Left, Text(name.into()), Right].map(Piece::Atom),
                ),
            }
            rest = &rest[used..];
        } else {
            let (value, tail) = literal::quoted(rest)?;
            result.push(Piece::Atom(Text(value)));
            rest = tail;
        }
        rest = rest.trim_start();
        raw = rest;
    }
    if !raw.trim().is_empty() {
        result.push(atom(job, raw.trim(), &result, None)?);
    }
    Ok(result)
}

struct Reader<'a> {
    words: &'a [Piece],
    lang: Locale,
    legacy_indices: bool,
}

impl Reader<'_> {
    fn key(&self) -> &'static str {
        match self.words.first() {
            Some(Piece::Key(k)) => k,
            Some(Piece::Wrt(_)) => "wrt",
            Some(Piece::Row(_)) => "row",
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
    fn variables(&mut self, max: usize) -> Res<Vec<String>> {
        let mut vars = Vec::new();
        while self.key() == "wrt" {
            let count = match self.take()? {
                Piece::Wrt(n) => n,
                _ => 1,
            };
            if vars.len() + count > max {
                return Err(invalid());
            }
            let Piece::Atom(Id(name)) = self.take()? else {
                return Err(invalid());
            };
            vars.extend(std::iter::repeat_n(name, count));
        }
        Ok(vars)
    }

    fn signed_atom(&mut self, out: &mut Vec<Token>) -> Res<()> {
        if matches!(self.key(), "+" | "-") {
            out.push(Op(self.key()));
            self.take()?;
        }
        match self.take()? {
            Piece::Atom(t @ (Number(_) | Id(_))) => {
                out.push(t);
                Ok(())
            }
            Piece::Key("∞") => {
                out.push(Symbol("∞".into()));
                Ok(())
            }
            _ => Err(invalid()),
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
        if self.lang == Locale::Ru && symbols::integral(op) && self.key() == "argument" {
            self.take()?;
            out.extend([Sub, Brace]);
            self.signed_atom(&mut out)?;
            self.expect("interval_to")?;
            out.extend([EndBrace, Op("^"), Brace]);
            self.signed_atom(&mut out)?;
            out.push(EndBrace);
        } else if !matches!(self.key(), "lower" | "at" | "upper" | "body" | "integrand") {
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
        for name in self.variables(symbols::multiplicity(op))? {
            out.extend([Differential, Id(name)]);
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
        let arg = if self.key() == "of" || self.lang == Locale::En && self.key() == "integrand" {
            self.take()?;
            Some(self.sequence(&["wrt"], d + 1)?)
        } else {
            None
        };
        let mut vars = self.variables(n)?;
        if n > 1 && vars.len() == 1 {
            vars.resize(n, vars[0].clone());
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
        // Earlier readings label even the first equation. In a system
        // its start is already explicit in the heading.
        if system && self.key() != row {
            out.extend(self.sequence(&[row, end], d + 1)?);
        }
        let mut number = 0;
        while self.key() == row {
            number += 1;
            if let Piece::Row(n) = self.take()?
                && n != number
            {
                return Err(invalid());
            }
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
            "fraction" if self.key() == "numerator" && !self.lang.pack().math.denominator_first => {
                self.take()?;
                ("denominator", "frac_end")
            }
            "fraction"
                if self.key() == "denominator" && self.lang.pack().math.denominator_first =>
            {
                self.take()?;
                ("numerator", "frac_end")
            }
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
                Piece::Wrt(_) | Piece::Row(_) => return Err(invalid()),
            };
            match key {
                "open" | "expr" => out.push(Left),
                "close" | "end_expr" => out.push(Right),
                // The ordinary operand parser consumes the argument's
                // delimiters. Keep the explicit group inside that argument.
                "grouped" => out.extend([Left, Left]),
                "end_grouped" => out.extend([Right, Right]),
                "frac_end" | "end_diff" | "end_cases" | "end_table" => return Err(invalid()),
                "fraction" | "binom" => out.extend(self.pair(key, depth)?),
                "sub" if !self.legacy_indices => {
                    out.extend([Sub, Brace]);
                    self.signed_atom(&mut out)?;
                    out.push(EndBrace);
                }
                "sub" | "sub_expr" => out.extend([Sub, Brace]),
                "end_sub" => out.push(EndBrace),
                "set" => out.push(SetOpen),
                "end_set" => out.push(SetClose),
                "vector" => out.push(Angle),
                "arrow_vector" => out.extend([Prefix("vec"), Angle]),
                "end_vector" => out.push(EndAngle),
                "tuple" => out.push(Left),
                "end_tuple" => out.push(Right),
                "interval" | "interval_bounds" => out.push(Bracket),
                "interval_from" => {
                    out.push(Bracket);
                    self.signed_atom(&mut out)?;
                    self.expect(if self.lang == Locale::En {
                        "upper"
                    } else {
                        "interval_to"
                    })?;
                    out.push(Comma);
                    self.signed_atom(&mut out)?;
                    if self.lang == Locale::Zh {
                        self.expect("interval_end")?;
                    }
                    out.push(EndBracket);
                }
                "end_interval" => out.push(EndBracket),
                "sep" => out.push(Comma),
                "base_log" => {
                    out.extend([Function("log".into()), Sub, Brace]);
                    self.signed_atom(&mut out)?;
                    self.expect(match self.lang {
                        Locale::En => "integrand",
                        Locale::Zh => "log_mid",
                        _ => "argument",
                    })?;
                    out.extend([EndBrace, Left]);
                    self.signed_atom(&mut out)?;
                    if self.lang == Locale::Zh {
                        self.expect("log_end")?;
                    }
                    out.push(Right);
                }
                "argument" if matches!(out.last(), Some(Id(_) | Post("′" | "″" | "‴" | "⁗"))) =>
                {
                    out.push(Left);
                    self.signed_atom(&mut out)?;
                    if self.lang == Locale::Zh {
                        self.expect("arg_end")?;
                    }
                    out.push(Right);
                }
                "then"
                    if matches!(out.last(), Some(Post(_)))
                        && matches!(symbols::token(self.key()), Some(Post(_)))
                        || matches!(out.last(), Some(Op("+" | "-" | "±" | "∓")))
                            && matches!(self.key(), "+" | "-" | "±" | "∓") => {}
                "angle_arg" if matches!(out.last(), Some(Function(_))) => {
                    out.push(Left);
                    if matches!(self.key(), "+" | "-") {
                        out.push(Op(self.key()));
                        self.take()?;
                    }
                    let Piece::Atom(Number(n)) = self.take()? else {
                        return Err(invalid());
                    };
                    self.expect("°")?;
                    out.extend([Number(n), Post("°"), Right]);
                }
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
                "cube_root" => out.extend([SquareRoot, Bracket, Number("3".into()), EndBracket]),
                "ordinal_power" | "ordinal_root" => {
                    let Piece::Atom(Number(n)) = self.take()? else {
                        return Err(invalid());
                    };
                    self.expect("degree")?;
                    if key == "ordinal_root" {
                        self.expect("integrand")?;
                        out.extend([SquareRoot, Bracket, Number(n), EndBracket]);
                    } else {
                        out.extend([Op("^"), Number(n)]);
                    }
                }
                "squared" | "cubed" => {
                    let n = if key == "squared" { "2" } else { "3" };
                    out.extend([Op("^"), Number(n.into())]);
                }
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
                    // A short signed exponent ends with its atom. Keep any
                    // following factorial outside it, just as in x⁻²!.
                    if let [
                        Piece::Key(sign @ ("+" | "-")),
                        Piece::Atom(value @ (Id(_) | Number(_))),
                        ..,
                    ] = self.words
                    {
                        out.extend([Left, Op(sign), value.clone(), Right]);
                        self.words = &self.words[2..];
                    }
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
        // Earlier readings closed every subscript. A current reading
        // with a closing cue always contains an explicit composite opener.
        legacy_indices: pieces.iter().any(|p| matches!(p, Piece::Key("end_sub")))
            && !pieces.iter().any(|p| matches!(p, Piece::Key("sub_expr"))),
    };
    let mut tokens = reader.sequence(&[], 1)?;
    tokens.push(End);
    parser::parse_tokens(job, tokens)
}
