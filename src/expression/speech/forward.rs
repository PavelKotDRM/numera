//! Write one sentence per formula. Operands contribute words, not finished
//! sentences. Literal identifiers and quoted strings bypass case conversion.
use super::*;

struct Speaker<'a> {
    job: &'a Job,
    text: String,
    sentence: bool,
    pause: bool,
    // Key, singular label and number of adjacent marks.
    pending: Option<(&'static str, &'static str, usize)>,
}

impl<'a> Speaker<'a> {
    fn new(job: &'a Job, sentence: bool) -> Self {
        Self {
            job,
            text: String::new(),
            sentence,
            pause: false,
            pending: None,
        }
    }

    fn write(&mut self, s: &str, literal: bool) {
        if s.is_empty() {
            return;
        }
        let l = self.job.lang;
        if !self.text.is_empty() {
            if self.pause {
                self.text.push_str(l.pack().math.pause);
            }
            self.text.push_str(l.pack().numbers.space);
        }
        self.pause = false;
        let initial =
            self.sentence && self.text.is_empty() && !literal && !l.pack().math.stop.is_empty();
        self.text.push_str(s);
        if initial {
            words::capitalize_at(&mut self.text, 0);
        }
    }

    fn flush(&mut self) {
        let Some((key, single, count)) = self.pending.take() else {
            return;
        };
        let end = key.starts_with("end_") || key == "frac_end";
        let parenthesis = matches!(key, "open" | "close") && self.job.lang == Locale::Ru;
        if end || parenthesis {
            self.pause = true;
        }
        if count == 1 {
            self.write(single, false);
        } else {
            self.write(&repetitions::phrase(self.job.lang, key, count), false);
        }
        self.pause = end || parenthesis || count > 1 && key == "set";
    }

    fn mark(&mut self, key: &'static str, label: &'static str) {
        if let Some((last, _, count)) = &mut self.pending
            && *last == key
        {
            *count += 1;
            return;
        }
        self.flush();
        self.pending = Some((key, label, 1));
    }

    fn sign(&mut self, op: &str) -> Res<()> {
        let l = self.job.lang;
        let (key, mut label) = match op {
            "+" => ("+", words::sign(l, op)),
            "-" => ("-", words::sign(l, op)),
            "±" => ("±", term(l, op)?),
            "∓" => ("∓", term(l, op)?),
            _ => unreachable!(),
        };
        // Decide when the next *spoken* operator arrives. In x--1/2 the
        // right child of subtraction is a division, not a unary minus.
        if let Some((binary @ ("add" | "subtract"), _, _)) = self.pending {
            match (l, key) {
                (Locale::En, "+") => label = "positive",
                (Locale::En, "-") => label = "negative",
                (Locale::Ru | Locale::En, _) => {
                    self.pending = Some((binary, term(l, binary)?, 1));
                }
                _ => {}
            }
        }
        // Distinguish two successive unary signs from the compound ± and ∓.
        // Identical signs are counted together by mark().
        if let Some((prev, _, _)) = self.pending
            && matches!(prev, "+" | "-" | "±" | "∓")
            && prev != key
        {
            self.pause();
            self.word(term(l, "then")?);
        }
        self.mark(key, label);
        Ok(())
    }

    fn word(&mut self, s: &str) {
        // Some parts of an indexed root are silent in a given language.
        // A silent part must not split a run of adjacent delimiters.
        if s.is_empty() {
            return;
        }
        if self.job.lang == Locale::Zh
            && s.starts_with('正')
            && matches!(self.pending, Some(("+", _, 1)))
        {
            self.pending = Some(("+", "带正号的", 1));
        }
        self.flush();
        self.write(s, false);
    }

    fn pause(&mut self) {
        self.flush();
        self.pause = true;
    }

    fn finish(mut self) -> String {
        self.flush();
        if self.sentence
            && !self
                .text
                .trim_end_matches('"')
                .ends_with(['.', '!', '?', '…', '。', '！', '？'])
        {
            self.text.push_str(self.job.lang.pack().math.stop);
        }
        self.text
    }

    fn name(&mut self, name: &str) -> Res<()> {
        let literal = self.job.opt("pronunciation") == Some("literal");
        let s = identifier::say(self.job.lang, name, literal)?;
        self.flush();
        self.write(&s, literal);
        Ok(())
    }

    fn degrees(&mut self, n: &Number, dative: bool) -> Res<()> {
        let l = self.job.lang;
        if russian::dictated(self.job, n) {
            if dative {
                self.word(russian::ANGLE_DAT);
            }
            self.word(&decimal::dictated(l, n)?);
            self.word("градуса");
        } else {
            self.word(&angle::degrees(l, n, dative)?);
        }
        Ok(())
    }

    fn sequence(&mut self, args: &[Expr]) -> Res<()> {
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                self.pause();
                self.word(term(self.job.lang, "sep")?);
            }
            self.visit(a)?;
        }
        Ok(())
    }

    fn group(&mut self, arg: &Expr) -> Res<()> {
        let m = &self.job.lang.pack().math;
        self.mark("open", m.open);
        self.visit(arg)?;
        self.mark("close", m.close);
        Ok(())
    }

    fn argument(&mut self, expr: &Expr) -> Res<()> {
        let l = self.job.lang;
        match expr {
            // The explicit parentheses already delimit this argument.
            // One distinct pair tells the reader to keep them in the AST.
            Expr::Group { arg } => {
                self.word(term(l, "grouped")?);
                self.pause();
                self.visit(arg)?;
                self.mark("end_grouped", term(l, "end_grouped")?);
                Ok(())
            }
            Expr::Binary { .. }
            | Expr::Unary { .. }
            | Expr::Apply { .. }
            | Expr::Postfix { .. }
            | Expr::Subscript { .. }
            | Expr::Collection {
                kind: CollectionKind::Tuple | CollectionKind::Interval,
                ..
            }
            | Expr::Call { .. }
            | Expr::Root { .. } => {
                if l == Locale::Ru {
                    self.word("следующего выражения");
                    self.pause();
                    self.visit(expr)?;
                    self.mark("end_expr", "конец выражения");
                    Ok(())
                } else {
                    self.group(expr)
                }
            }
            _ => self.visit(expr),
        }
    }

    fn domain(&mut self, expr: &Expr, case: words::Case, binding: bool) -> Res<bool> {
        let (key, contents) = match expr {
            Expr::Symbol { symbol } => (symbol.as_str(), None),
            Expr::Collection {
                kind: CollectionKind::Set,
                items,
            } => ("set", Some((items, "end_set"))),
            Expr::Collection {
                kind: CollectionKind::Interval,
                items,
            } => ("interval", Some((items, "end_interval"))),
            _ => return Ok(false),
        };
        let Some(mut label) = russian::domain(key, case) else {
            return Ok(false);
        };
        if binding {
            self.word("из");
        }
        if let Some((items, "end_interval")) = contents {
            if self.interval(items, Some(&label))? {
                return Ok(true);
            }
            label = russian::domain("interval_bounds", case).unwrap_or(label);
        }
        self.word(&label);
        if let Some((items, end)) = contents {
            self.sequence(items)?;
            self.mark(end, term(self.job.lang, end)?);
        }
        Ok(true)
    }

    fn binary(&mut self, op: &str, left: &Expr, right: &Expr, binding: bool) -> Res<()> {
        let job = self.job;
        let l = job.lang;
        let m = &l.pack().math;
        self.visit(left)?;
        if op == "^"
            && !m.terms.is_empty()
            && let Expr::Number { literal } = right
            && matches!(literal.as_str(), "2" | "3")
        {
            let key = if literal == "2" { "squared" } else { "cubed" };
            self.mark(key, term(l, key)?);
            return Ok(());
        }
        if l == Locale::Ru
            && op == "^"
            && let Some(n) = russian::degree(right)
        {
            self.word(&format!("в {n} степени"));
            return Ok(());
        }
        if l == Locale::Ru
            && let Some(&(_, phrase, case)) = russian::SET_RELATIONS.iter().find(|row| row.0 == op)
        {
            if binding && op == "∈" && self.domain(right, words::Case::Gen, true)? {
                return Ok(());
            }
            self.word(phrase);
            if !self.domain(right, case, false)? {
                self.visit(right)?;
            }
            return Ok(());
        }
        if l == Locale::Ru && matches!(op, "=" | "!=" | "≈") {
            // The index distinguishes a variable without changing the
            // grammatical gender of its name (x₂ равен, α₂ равна).
            let mut subject = left;
            while let Expr::Subscript { base, .. } = subject {
                subject = base;
            }
            let c = match subject {
                Expr::Identifier { name } if name.chars().count() == 1 => {
                    name.chars().next().unwrap()
                }
                _ => ' ',
            };
            self.word(&angle::relation(l, op, c, false));
            if let Some(n) = degree_literal(job, right)? {
                self.degrees(&n, true)?;
            } else if c != ' '
                && let Some(value) = russian::operand(job, op, right)?
            {
                self.word(&value);
            } else {
                if c != ' '
                    && matches!(right, Expr::Binary { op, .. } if matches!(op.as_str(), "+" | "-" | "*" | "/"))
                {
                    self.word("выражению");
                }
                self.visit(right)?;
            }
            return Ok(());
        }
        match op {
            "+" => self.mark("add", m.plus),
            "-" => self.mark("subtract", m.minus),
            "±" | "∓" => self.sign(op)?,
            "∈" if binding && l == Locale::En => self.word("in"),
            "∖" if l == Locale::En => self.word("excluding"),
            "⊥" => self.word(term(l, "perp")?),
            "×" if parser::named_product(left, right) => self.word(term(l, "cross_mark")?),
            "·" | "×"
                if l == Locale::Ru
                    && matches!(
                        right,
                        Expr::Collection {
                            kind: CollectionKind::Vector,
                            ..
                        }
                    ) =>
            {
                self.word(if op == "·" {
                    russian::DOT
                } else {
                    russian::CROSS
                });
            }
            _ => self.word(operator(l, op)?),
        }
        if l == Locale::Ru
            && let Some(s) = russian::operand(job, op, right)?
        {
            self.word(&s);
        } else if op == "^" {
            if matches!(right, Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-")
                && matches!(arg.as_ref(), Expr::Number { .. } | Expr::Identifier { .. }))
            {
                self.visit(right)?;
            } else {
                self.argument(right)?;
            }
            if !m.power_end.is_empty() {
                self.word(m.power_end);
            }
        } else {
            self.visit(right)?;
        }
        Ok(())
    }

    fn operand(&mut self, op: &str, expr: &Expr) -> Res<()> {
        if self.job.lang == Locale::Ru
            && matches!(op, "grad" | "∇×" | "∇·" | "∇²" | "norm" | "abs")
            && let Expr::Collection {
                kind: CollectionKind::Vector,
                items,
            } = expr
        {
            self.word(russian::VECTOR_GEN);
            self.sequence(items)?;
            self.mark("end_vector", term(Locale::Ru, "end_vector")?);
            return Ok(());
        }
        if matches!(op, "sin" | "cos" | "tan" | "cot" | "sec" | "csc")
            && let Some(n) = degree_literal(self.job, expr)?
        {
            let l = self.job.lang;
            if l == Locale::Zh {
                self.pause();
            }
            self.word(term(l, "angle_arg")?);
            self.degrees(&n, false)?;
            return Ok(());
        }
        if self.job.lang == Locale::Ru
            && matches!(expr, Expr::Number { .. } | Expr::Symbol { .. })
            && let Some(s) = russian::operand(self.job, op, expr)?
        {
            self.word(&s);
            return Ok(());
        }
        self.argument(expr)
    }

    fn prefix(&mut self, key: &str, label: &str, mut arg: &Expr) -> Res<()> {
        if key == "vec"
            && let Expr::Collection {
                kind: CollectionKind::Vector,
                items,
            } = arg
        {
            self.word(term(self.job.lang, "arrow_vector")?);
            self.sequence(items)?;
            self.mark("end_vector", term(self.job.lang, "end_vector")?);
            return Ok(());
        }
        let mut count = 1;
        while let Some(inner) = repetitions::inner(key, arg) {
            count += 1;
            arg = inner;
        }
        if count == 1 {
            self.word(label);
            if self.job.lang == Locale::En && lex::function(key) {
                self.word(term(Locale::En, "integrand")?);
            }
        } else {
            self.word(&repetitions::phrase(self.job.lang, key, count));
        }
        self.operand(if key == "cube_root" { "root" } else { key }, arg)
    }

    // In a nested fraction the numerator (in Chinese, the denominator)
    // may start with another fraction even when it is a product or a power.
    fn starts_with_fraction(expr: &Expr, radicand_first: bool) -> bool {
        match expr {
            Expr::Fraction { .. } => true,
            Expr::Binary { left, .. }
            | Expr::Postfix { arg: left, .. }
            | Expr::Subscript { base: left, .. }
            | Expr::Apply { function: left, .. } => {
                Self::starts_with_fraction(left, radicand_first)
            }
            Expr::Root {
                degree: Some(_),
                radicand,
            } if radicand_first => {
                matches!(radicand.as_ref(), Expr::Fraction { .. })
            }
            _ => false,
        }
    }

    // Short forms stay reversible because the inverse consumes exactly one
    // signed atom. Groups, sums and argument lists keep their delimiters.
    fn simple_operand(&mut self, key: &str, value: &Expr) -> Res<()> {
        if self.job.lang == Locale::Ru
            && let Some(s) = russian::operand(self.job, key, value)?
        {
            self.word(&s);
            Ok(())
        } else {
            self.visit(value)
        }
    }

    fn simple_application(&mut self, function: &Expr, args: &[Expr]) -> Res<bool> {
        let [arg] = args else { return Ok(false) };
        let l = self.job.lang;
        if !simple_value(arg) || l.pack().math.terms.is_empty() {
            return Ok(false);
        }
        let log = match function {
            Expr::Subscript { base, index }
                if matches!(base.as_ref(), Expr::Identifier { name } if name == "log")
                    && simple_value(index) =>
            {
                self.word(term(l, "base_log")?);
                self.visit(index)?;
                true
            }
            Expr::Identifier { name } if named_term(l, name).is_none() => {
                self.visit(function)?;
                false
            }
            Expr::Postfix { op, .. } if matches!(op.as_str(), "′" | "″" | "‴" | "⁗") => {
                self.visit(function)?;
                false
            }
            _ => return Ok(false),
        };
        match (l, log) {
            (Locale::En, true) => self.word(term(l, "integrand")?),
            (Locale::Zh, true) => {
                self.word(ZH_LOG_MIDDLE);
                self.pause();
            }
            _ => self.word(term(l, "argument")?),
        }
        self.simple_operand("argument", arg)?;
        if l == Locale::Zh {
            self.word(if log { ZH_LOG_END } else { ZH_ARGUMENT_END });
        }
        Ok(true)
    }

    fn interval(&mut self, items: &[Expr], declined: Option<&str>) -> Res<bool> {
        let [start, end] = items else {
            return Ok(false);
        };
        if !simple_value(start) || !simple_value(end) {
            return Ok(false);
        }
        let l = self.job.lang;
        if let Some(label) = declined {
            self.word(label);
            self.word("от");
        } else {
            self.word(term(l, "interval_from")?);
        }
        self.simple_operand("interval_from", start)?;
        self.word(term(l, "interval_to")?);
        self.simple_operand("interval_to", end)?;
        if l == Locale::Zh {
            self.word(ZH_INTERVAL_END);
        }
        Ok(true)
    }

    fn integral_bound(&mut self, key: &str, value: &Expr) -> Res<()> {
        self.word(term(Locale::Ru, key)?);
        if matches!(value, Expr::Number { literal } if literal == "1") {
            self.word("единицы");
            Ok(())
        } else {
            self.simple_operand(key, value)
        }
    }

    // Keep distinct runs in order. A derivative with one run already
    // specifies its multiplicity in the order of differentiation.
    fn variables(&mut self, variables: &[String], derivative: bool) -> Res<()> {
        let l = self.job.lang;
        for (i, run) in variables.chunk_by(|x, y| x == y).enumerate() {
            if i > 0 {
                self.pause();
            }
            if !derivative && l == Locale::Zh && run.len() == 1 {
                self.word(ZH_INTEGRATION_VARIABLE);
            } else if run.len() == 1 || derivative && run.len() == variables.len() {
                self.word(term(l, "wrt")?);
            } else {
                self.word(&repetitions::phrase(l, "wrt", run.len()));
            }
            self.name(&run[0])?;
        }
        Ok(())
    }

    fn derivative(&mut self, partial: bool, variables: &[String], arg: Option<&Expr>) -> Res<()> {
        let l = self.job.lang;
        let key = if partial { "partial" } else { "derivative" };
        self.word(&derivative_heading(l, key, variables.len())?);
        if let Some(b) = arg {
            if l == Locale::Zh {
                self.pause();
            }
            self.word(term(l, if l == Locale::En { "integrand" } else { "of" })?);
            self.visit(b)?;
        }
        if l == Locale::Zh {
            self.pause();
        }
        self.variables(variables, true)?;
        self.pause();
        self.word(term(l, "end_diff")?);
        Ok(())
    }

    fn visit(&mut self, expr: &Expr) -> Res<()> {
        let job = self.job;
        job.budget.check()?;
        let l = job.lang;
        let m = &l.pack().math;
        let word = |key: &str| term(l, key);
        match expr {
            Expr::Text { text } => {
                self.flush();
                self.write(&literal::quote(text), true);
            }
            Expr::Number { literal } => {
                let n = Number::parse(literal, l, job.mode, false)?;
                if russian::dictated(job, &n) {
                    self.word(&decimal::dictated(l, &n)?);
                } else {
                    self.word(&decimal::speak(l, &n, false, Gram::default())?);
                }
            }
            Expr::Identifier { name }
                if named_constant(name)
                    && let Some(s) = named_term(l, name) =>
            {
                self.word(s)
            }
            Expr::Identifier { name } => self.name(name)?,
            Expr::Group { arg } => self.group(arg)?,
            Expr::Unary { op, arg } if matches!(op.as_str(), "+" | "-" | "±" | "∓") => {
                self.sign(op)?;
                if matches!(op.as_str(), "+" | "-")
                    || matches!(arg.as_ref(), Expr::Unary { op: next, .. } if next == op)
                {
                    self.visit(arg)?;
                } else {
                    self.argument(arg)?;
                }
            }
            Expr::Unary { op, arg } => {
                let key = if op == "∇" { "grad" } else { op };
                self.prefix(key, word(key)?, arg)?;
            }
            Expr::Binary { op, left, right } => self.binary(op, left, right, false)?,
            Expr::Call { name, arg } => self.prefix(name, function(l, name)?, arg)?,
            Expr::Root { degree, radicand } => {
                if matches!(l, Locale::Ru | Locale::En)
                    && matches!(degree.as_deref(), Some(Expr::Number { literal }) if literal == "3")
                {
                    self.prefix("cube_root", word("cube_root")?, radicand)?;
                } else if l == Locale::Ru
                    && let Some(n) = degree.as_deref().and_then(russian::degree)
                {
                    self.word(&format!("корень {n} степени из"));
                    self.operand("root", radicand)?;
                } else if let Some(degree) = degree {
                    self.word(m.root[0]);
                    if m.radicand_first {
                        self.operand("root", radicand)?;
                        self.word(m.root[1]);
                        self.argument(degree)?;
                    } else {
                        self.argument(degree)?;
                        self.word(m.root[1]);
                        self.operand("root", radicand)?;
                    }
                    self.word(m.root[2]);
                } else {
                    self.prefix("sqrt", m.sqrt, radicand)?;
                }
            }
            Expr::Fraction {
                numerator,
                denominator,
            } => {
                let (a, b) = if m.denominator_first {
                    (denominator, numerator)
                } else {
                    (numerator, denominator)
                };
                self.word(m.fraction[0]);
                if l == Locale::Ru || Self::starts_with_fraction(a, m.radicand_first) {
                    self.pause();
                    self.word(word(if m.denominator_first {
                        "denominator"
                    } else {
                        "numerator"
                    })?);
                    self.visit(a)?;
                    self.pause();
                    self.word(word(if m.denominator_first {
                        "numerator"
                    } else {
                        "denominator"
                    })?);
                } else {
                    self.visit(a)?;
                    self.word(m.fraction[1]);
                }
                self.visit(b)?;
                self.mark("frac_end", m.fraction[2]);
            }
            Expr::Symbol { symbol } if lex::function(symbol) => self.word(function(l, symbol)?),
            Expr::Symbol { symbol } => self.word(operator(l, symbol)?),
            Expr::Subscript { base, index } => {
                if matches!(&**base, Expr::Identifier {name} if name == "log") {
                    self.word(m.log);
                } else {
                    self.visit(base)?;
                }
                let compact = simple_value(index);
                self.word(if !compact {
                    word("sub_expr")?
                } else if l == Locale::En && matches!(base.as_ref(), Expr::Subscript { .. }) {
                    "another subscript"
                } else {
                    word("sub")?
                });
                self.visit(index)?;
                if !compact {
                    self.mark("end_sub", word("end_sub")?);
                }
            }
            Expr::Postfix { op, .. }
                if op == "°"
                    && let Some(n) = degree_literal(job, expr)? =>
            {
                self.degrees(&n, false)?;
            }
            Expr::Postfix { arg, op } => {
                let mut inner = arg.as_ref();
                let mut count = 1;
                while let Expr::Postfix { arg, op: other } = inner
                    && other == op
                {
                    count += 1;
                    inner = arg;
                }
                self.visit(inner)?;
                if matches!(inner, Expr::Postfix { .. }) {
                    self.pause();
                    self.word(word("then")?);
                }
                if count == 1
                    && matches!(inner, Expr::Number { .. })
                    && let Some(label) = numeric_prime(l, op)
                {
                    self.word(label);
                } else if count == 1 {
                    self.word(word(op)?);
                } else {
                    self.word(&repetitions::phrase(l, op, count));
                }
            }
            Expr::Apply { function, args } => {
                if self.simple_application(function, args)? {
                    return Ok(());
                }
                if matches!(function.as_ref(), Expr::Identifier { name } if name == "operator")
                    && let [Expr::Text { text }] = args.as_slice()
                    && let Some((_, label)) = m
                        .terms
                        .iter()
                        .find(|(key, _)| operator_name(key) == Some(text))
                {
                    if text != "operator" {
                        self.word(word("fn/operator")?);
                    }
                    self.word(label);
                    return Ok(());
                }
                if let Expr::Identifier { name } = function.as_ref()
                    && let Some(label) = named_term(l, name)
                {
                    self.word(label);
                } else {
                    self.visit(function)?;
                }
                self.mark("open", m.open);
                self.sequence(args)?;
                self.mark("close", m.close);
            }
            Expr::Binomial { n, k } => {
                self.mark("binom", word("binom")?);
                self.visit(n)?;
                self.word(word("choose")?);
                self.visit(k)?;
                self.mark("end_binom", word("end_binom")?);
            }
            Expr::Derivative {
                partial,
                variables,
                arg,
            } => self.derivative(*partial, variables, arg.as_deref())?,
            Expr::Large {
                op,
                lower,
                upper,
                body,
                differentials,
            } => {
                self.word(word(op)?);
                let short_bounds = if l == Locale::Ru
                    && symbols::integral(op)
                    && let (Some(a), Some(b)) = (lower, upper)
                    && simple_value(a)
                    && simple_value(b)
                {
                    self.integral_bound("argument", a)?;
                    self.integral_bound("interval_to", b)?;
                    true
                } else {
                    false
                };
                for (key, part) in [
                    (if op == "lim" { "at" } else { "lower" }, lower),
                    ("upper", upper),
                    (
                        if symbols::integral(op) || l == Locale::En {
                            "integrand"
                        } else {
                            "body"
                        },
                        body,
                    ),
                ] {
                    if short_bounds && matches!(key, "lower" | "upper") {
                        continue;
                    }
                    if let Some(part) = part {
                        if matches!(l, Locale::Ru | Locale::Zh) {
                            self.pause();
                        }
                        self.word(word(key)?);
                        self.visit(part)?;
                    }
                }
                if l == Locale::Zh && !differentials.is_empty() {
                    self.pause();
                }
                self.variables(differentials, false)?;
                if lower.is_some() || upper.is_some() || body.is_some() || !differentials.is_empty()
                {
                    let end = match op.as_str() {
                        "∑" => "end_sum",
                        "∏" => "end_prod",
                        "lim" => "end_lim",
                        "⋃" | "⋂" => "end_family",
                        _ => "end_int",
                    };
                    self.mark(end, word(end)?);
                }
            }
            Expr::Quantifier { op, binding, body } => {
                self.word(word(op)?);
                if let Expr::Binary { op, left, right } = binding.as_ref() {
                    self.binary(op, left, right, true)?;
                } else {
                    self.visit(binding)?;
                }
                if let Some(b) = body {
                    if op == "∀" && l == Locale::En {
                        self.pause();
                        self.word(word("holds")?);
                    } else if op == "∀" && l == Locale::Ru {
                        self.word(word("holds")?);
                    } else if l == Locale::Ru {
                        self.pause();
                        self.word(if op == "∄" {
                            "такого"
                        } else {
                            "такой"
                        });
                        self.pause();
                        self.word("что");
                    } else {
                        self.pause();
                        self.word(word("such")?);
                    }
                    self.visit(b)?;
                }
                self.mark("end_q", word("end_q")?);
            }
            Expr::Collection { kind, items } => {
                if *kind == CollectionKind::Interval && self.interval(items, None)? {
                    return Ok(());
                }
                let (start, end) = match kind {
                    CollectionKind::Set => ("set", "end_set"),
                    CollectionKind::Vector => ("vector", "end_vector"),
                    CollectionKind::Tuple => ("tuple", "end_tuple"),
                    CollectionKind::Interval => ("interval", "end_interval"),
                };
                let label = if start == "interval" {
                    "interval_bounds"
                } else {
                    start
                };
                self.mark(start, word(label)?);
                self.sequence(items)?;
                self.mark(end, word(end)?);
            }
            Expr::Matrix { style, rows } => {
                let system = matches!(style, MatrixStyle::System | MatrixStyle::Aligned);
                self.word(word(style.name())?);
                for (i, row) in rows.iter().enumerate() {
                    self.pause();
                    if !system {
                        self.word(&row_heading(l, i + 1)?);
                        self.pause();
                    } else if i > 0 {
                        self.word(word("next_equation")?);
                    }
                    self.sequence(row)?;
                }
                let end = if system { "end_cases" } else { "end_table" };
                self.mark(end, word(end)?);
            }
        }
        Ok(())
    }
}

pub(in crate::expression) fn fragment(job: &Job, expr: &Expr) -> Res<String> {
    let mut speaker = Speaker::new(job, false);
    speaker.visit(expr)?;
    Ok(speaker.finish())
}

pub(in crate::expression) fn say(job: &Job, expr: &Expr) -> Res<String> {
    let verbatim = matches!(expr, Expr::Text { .. })
        || matches!(expr, Expr::Identifier { name } if !named_constant(name) && job.opt("pronunciation") == Some("literal"));
    let mut speaker = Speaker::new(job, !verbatim);
    speaker.visit(expr)?;
    Ok(speaker.finish())
}

pub(in crate::expression) fn short_answer(job: &Job, words: &str) -> String {
    let mut speaker = Speaker::new(job, true);
    speaker.word(words);
    speaker.finish()
}
