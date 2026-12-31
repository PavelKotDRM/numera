use crate::{limits::Budget, *};

pub(crate) type Res<T> = Result<T, Fault>;

#[derive(Debug)]
pub(crate) enum Fault {
    Error(Error),
    Ask(Vec<FieldRequest>),
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        Self::Error(error)
    }
}
impl Fault {
    pub fn format(message: impl Into<String>) -> Self {
        Error::new(ErrorCode::InvalidFormat, message).into()
    }
    pub fn unsupported(message: impl Into<String>) -> Self {
        Error::new(ErrorCode::Unsupported, message).into()
    }
    pub fn conflict(field: &str, message: impl Into<String>) -> Self {
        Error::new(ErrorCode::Conflict, message).at(field).into()
    }
    pub fn invalid(field: &str, message: impl Into<String>) -> Self {
        Error::new(ErrorCode::InvalidContext, message)
            .at(field)
            .into()
    }
    pub fn limit(resource: &str) -> Self {
        Error::limit(resource).into()
    }
    pub fn ambiguous(message: &str, candidates: Vec<Candidate>) -> Self {
        if candidates.len() > limits::VARIANTS {
            return Self::limit("variants");
        }
        let mut err = Error::new(ErrorCode::Ambiguous, message);
        err.candidates = candidates;
        err.into()
    }
    pub fn undefined(message: &str) -> Self {
        Error::new(ErrorCode::Undefined, message).into()
    }
}

#[derive(Default)]
pub(crate) struct Answer {
    pub value: String,
    pub text: String,
    pub ast: Option<Expr>,
    pub notation: Option<Notation>,
    pub content_mathml: Option<String>,
    pub evaluation: Option<Evaluation>,
    pub alternatives: Vec<Alternative>,
    pub rules: Vec<String>,
}

impl Answer {
    pub fn new(value: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            text: text.into(),
            ..Self::default()
        }
    }
    pub fn value(value: impl Into<String>) -> Self {
        let v = value.into();
        Self::new(v.clone(), v)
    }
    pub fn alt(&mut self, label: &str, text: impl Into<String>) {
        let text = text.into();
        if self.text != text && !self.alternatives.iter().any(|a| a.text == text) {
            self.alternatives.push(Alternative {
                label: label.to_owned(),
                text,
            });
        }
    }
    pub fn rule(&mut self, name: &str) {
        self.rules.push(name.to_owned());
    }
}

pub(crate) struct Job {
    pub lang: Locale,
    pub kind: Kind,
    pub form: Form,
    pub mode: Mode,
    pub syntax: Syntax,
    pub reverse: bool,
    pub ctx: Context,
    pub budget: Budget,
    pub dictionaries: DictionarySet,
    dictionary_used: std::cell::Cell<bool>,
}

impl Job {
    // The expression tree is discarded before the next prose span.
    // Its temporary storage shares the outer ceiling and deadline.
    pub(crate) fn inline_math(&self) -> Self {
        Self {
            lang: self.lang,
            kind: Kind::Expression,
            form: Form::Words,
            mode: self.mode,
            syntax: Syntax::Latex,
            reverse: false,
            ctx: Context::new(),
            budget: self.budget.clone(),
            dictionaries: DictionarySet::default(),
            dictionary_used: std::cell::Cell::new(false),
        }
    }

    pub fn dictionary_reading<'a>(&self, entry: &'a DictionaryEntry) -> &'a str {
        self.dictionary_used.set(true);
        entry.reading(self.lang)
    }

    pub fn used_custom_unit(&self) {
        self.dictionary_used.set(true);
    }

    pub fn opt(&self, key: &str) -> Option<&str> {
        self.ctx.get(key).map(|s| s.as_str())
    }
    pub fn set(&mut self, key: &str, value: &str) -> Res<()> {
        if self.opt(key).is_some_and(|s| s != value) {
            return Err(Fault::conflict(
                key,
                crate::tr().context_value_conflict(key, value),
            ));
        }
        self.ctx.insert(key.into(), value.into());
        Ok(())
    }
    pub fn style(&self, style: &str) -> bool {
        self.opt("style") == Some(style)
    }

    fn run(&mut self, source: &str) -> Res<Answer> {
        if source.len() > limits::INPUT_BYTES {
            return Err(Fault::limit("input_bytes"));
        }
        let xml = !self.reverse && self.syntax.xml();
        if self.kind == Kind::Expression
            && !self.reverse
            && !xml
            && source.len() > limits::FORMULA_BYTES
            && !(self.syntax == Syntax::Latex && expression::has_declarations(source))
        {
            return Err(Fault::limit("formula_bytes"));
        }
        if source.trim().is_empty() {
            return Err(Fault::format(crate::tr().empty_input()));
        }
        if source.chars().any(|c| c.is_control() && !c.is_whitespace()) {
            return Err(Fault::format(crate::tr().invalid_control()));
        }
        context::validate(self)?;
        // Conservative bounds for Unicode expansion, token storage and working copies.
        self.budget.reserve(64 * 1024 + source.len() * 64)?;
        // XML names and attributes are not mathematical text. Only normalize
        // checked lexical elements after the XML parser has separated them.
        let cleaned = if xml {
            self.budget.reserve(limits::XML_NODES as usize * 512)?;
            expression::named_references(source.trim())?.into_owned()
        } else if matches!(self.kind, Kind::Text | Kind::Marking) {
            source.to_owned()
        } else if self.kind == Kind::Expression {
            expression::normalize_math(source)
        } else {
            normalize_input(source)
        };
        let typed = self.kind != Kind::Expression
            && !self.reverse
            && (xml || (self.syntax == Syntax::Latex && cleaned.contains(['\\', '$', '{', '}'])));
        let (decoded, content) = if typed {
            expression::typed::decode(self, &cleaned)?
        } else {
            (cleaned, None)
        };
        let form = self.form;
        if form.notation().is_some() && self.kind != Kind::Expression {
            self.form = Form::Numeric;
        }
        let answer = (self.lang.pack().rules.convert)(self, &decoded);
        self.form = form;
        let mut a = answer?;
        if self.dictionary_used.get() {
            a.rule("dictionary.user");
        }
        if typed {
            a.rule(match self.syntax {
                _ if content.is_some() => "math.content_mathml",
                Syntax::ContentMathml => "math.content_mathml",
                Syntax::Mathml => "math.mathml",
                _ => "math.latex",
            });
            if self.mode == Mode::Source {
                a.content_mathml = content;
            }
            if self.syntax == Syntax::Latex
                && (self.opt("macros").is_some() || expression::has_declarations(source))
            {
                a.rule("math.latex_macros")
            }
        }
        let strict = self.opt("content_profile") == Some("strict");
        a.notation = expression::notation::for_answer(self.kind, &a, strict)?;
        if strict {
            a.rule("math.strict_content_mathml");
        }
        if (self.reverse && self.form != Form::Evaluate) || self.form == Form::Numeric {
            a.text.clone_from(&a.value);
            a.alternatives.clear();
        }
        let target = if self.reverse && self.form != Form::Evaluate {
            Some(self.syntax)
        } else {
            self.form.notation()
        };
        if let (Some(notation), Some(syntax)) = (&a.notation, target) {
            match syntax {
                Syntax::Latex => a.text.clone_from(&notation.latex),
                Syntax::Mathml => a.text.clone_from(&notation.mathml),
                Syntax::ContentMathml => a.text.clone_from(&notation.content_mathml),
                Syntax::Unicode => a.text.clone_from(&notation.unicode),
                Syntax::Text => {}
            }
            if syntax != Syntax::Text {
                a.alternatives.clear();
                a.rule(&format!("output.{syntax}"));
            }
        }
        if a.alternatives.len() > limits::VARIANTS {
            return Err(Fault::limit("variants"));
        }
        self.budget.check()?;
        Ok(a)
    }
}

pub(crate) fn normalize_input(source: &str) -> String {
    normalize_formula(source).replace('⁄', "/")
}

pub(crate) fn normalize_formula(source: &str) -> String {
    source.trim().chars().map(normalize_char).collect()
}

pub(crate) fn normalize_char(c: char) -> char {
    match c {
        '０'..='９' => (b'0' + (c as u32 - '０' as u32) as u8) as char,
        '−' | '－' => '-',
        '＋' => '+',
        '％' => '%',
        '∶' => ':',
        '　' => ' ',
        _ => expression::math_letter(c),
    }
}

fn input_string(req: &Request) -> Result<String, Error> {
    let bad = |msg| Error::new(ErrorCode::InvalidFormat, msg);
    if req.direction == Direction::Parse && !matches!(&req.input, Input::Text(_)) {
        return Err(bad(crate::tr().reverse_string()));
    }
    if req.float.is_some() && !matches!(&req.input, Input::F32 { .. } | Input::F64 { .. }) {
        return Err(Error::new(ErrorCode::InvalidContext, crate::tr().float_applies()).at("float"));
    }
    if req.direction == Direction::Render
        && !matches!(
            req.kind,
            Kind::Decimal | Kind::Unit | Kind::Currency | Kind::Percent
        )
        && matches!(&req.input, Input::F32 { .. } | Input::F64 { .. })
    {
        return Err(bad(crate::tr().float_kinds()));
    }
    macro_rules! binary {
        ($n:expr) => {{
            if !$n.is_finite() {
                return Err(bad(crate::tr().finite_only()));
            }
            match req.float.unwrap_or(FloatPolicy::Shortest) {
                FloatPolicy::Shortest => $n.to_string(),
                FloatPolicy::Fixed { places } if places <= limits::FLOAT_PLACES => {
                    format!("{:.*}", usize::from(places), $n)
                }
                _ => return Err(Error::limit("float_places")),
            }
        }};
    }
    Ok(match &req.input {
        Input::Text(s) => {
            if s.len() > limits::INPUT_BYTES {
                return Err(Error::limit("input_bytes"));
            }
            s.clone()
        }
        Input::Integer(n) => n.to_string(),
        Input::F32 { f32: n } => binary!(n),
        Input::F64 { f64: n } => binary!(n),
    })
}

pub(crate) fn convert(request: &Request, defaults: &DictionarySet) -> Result<Outcome, Error> {
    let budget = Budget::new();
    if request.context.len() > limits::FIELDS {
        return Err(Error::limit("context_fields"));
    }
    if request
        .context
        .iter()
        .any(|(k, v)| k.len() > limits::FIELD_BYTES || v.len() > limits::field_bytes(k))
    {
        return Err(Error::limit("context_bytes"));
    }
    let source = input_string(request)?;
    let markup =
        request.kind.supports_notation() && !matches!(request.form, Form::Ordinal | Form::Mixed);
    if request.syntax.is_some() && !markup {
        return Err(
            Error::new(ErrorCode::InvalidContext, crate::tr().syntax_for_math()).at("syntax"),
        );
    }
    let reverse = request.direction == Direction::Parse;
    if !forms(request.kind, request.locale, request.direction).contains(&request.form) {
        return Err(Error::new(
            ErrorCode::Unsupported,
            crate::tr().unsupported_form(
                request.form,
                request.kind,
                request.locale,
                request.direction,
            ),
        )
        .at("form"));
    }
    let mut job = Job {
        lang: request.locale,
        kind: request.kind,
        form: request.form,
        mode: request.mode,
        syntax: request.syntax.unwrap_or_else(|| {
            if reverse || !markup {
                Syntax::Text
            } else {
                Syntax::detect(request.kind, &source)
            }
        }),
        reverse,
        ctx: request.context.clone(),
        dictionaries: if request.dictionaries.is_empty() {
            defaults.clone()
        } else {
            DictionarySet::compile(&request.dictionaries)?
        },
        dictionary_used: std::cell::Cell::new(false),
        budget,
    };
    if job.kind == Kind::Integer && matches!(job.form, Form::Ordinal | Form::Mixed) {
        job.kind = Kind::Ordinal;
        if job.form == Form::Ordinal {
            job.form = Form::Words;
        }
    }
    let rules_version = RULES_VERSION.to_owned();
    let mut normalized = source.clone();
    if job.kind == Kind::Percent && !matches!(request.input, Input::Text(_)) {
        normalized.push('%');
    }
    let outcome = match job.run(&normalized) {
        Ok(mut a) => {
            let mut rules = vec![
                format!("{}.{}.{}", job.lang, job.kind, job.form),
                format!("mode.{}", job.mode),
            ];
            if matches!(request.input, Input::F32 { .. } | Input::F64 { .. }) {
                rules.push(match request.float.unwrap_or(FloatPolicy::Shortest) {
                    FloatPolicy::Shortest => "float.shortest".into(),
                    FloatPolicy::Fixed { places } => format!("float.half_even.{places}"),
                });
            }
            rules.append(&mut a.rules);
            Outcome::Complete(Box::new(Output {
                source,
                text: a.text,
                value: a.value,
                ast: a.ast,
                notation: a.notation,
                evaluation: a.evaluation,
                alternatives: a.alternatives,
                applied_context: job.ctx,
                rules,
                rules_version,
            }))
        }
        Err(Fault::Ask(fields)) => Outcome::NeedsContext {
            fields,
            applied_context: job.ctx,
            rules_version,
        },
        Err(Fault::Error(e)) => return Err(e),
    };
    limits::check_response(&outcome)?;
    job.budget.check()?;
    Ok(outcome)
}

/// Shared implementations which depend only on a language's vocabulary and
/// number callbacks. Packs can intercept any of these in their own dispatch.
pub(crate) fn shared_dispatch(job: &mut Job, source: &str) -> Res<Answer> {
    use Kind::*;
    match job.kind {
        Integer | Decimal | Ratio | Power | Scientific | Code => numeric::convert(job, source),
        Text => text::convert(job, source),
        Marking => marking::convert(job, source),
        Identifier => identifier::convert(job, source),
        Expression => expression::convert(job, source),
        _ => Err(Fault::unsupported(crate::tr().no_rule(job.lang, job.kind))),
    }
}

pub(crate) fn standard_dispatch(job: &mut Job, source: &str) -> Res<Answer> {
    use Kind::*;
    match job.kind {
        Ordinal | Fraction | MixedFraction | Percent => numeric::convert(job, source),
        Date | Time => calendar::convert(job, source),
        Currency | Unit => measure::convert(job, source),
        _ => shared_dispatch(job, source),
    }
}

/// Supported output forms, in UI order. The same list gates every interface.
pub fn forms(kind: Kind, lang: Locale, direction: Direction) -> Vec<Form> {
    (lang.pack().rules.forms)(kind, lang, direction)
}

pub(crate) fn standard_forms(kind: Kind, lang: Locale, direction: Direction) -> Vec<Form> {
    use Form::*;
    if matches!(kind, Kind::Text | Kind::Marking) {
        return match (kind, direction) {
            (Kind::Text, Direction::Render) => vec![Words],
            (Kind::Marking, Direction::Render) => vec![Words, Digits],
            _ => Vec::new(),
        };
    }
    let mut out = vec![Words];
    match kind {
        Kind::Integer => {
            out.extend([Ordinal, Mixed, Digits]);
            if lang == Locale::Ru {
                out.push(Collective);
            }
        }
        Kind::Decimal | Kind::Code => out.push(Digits),
        Kind::Ordinal => out.push(Mixed),
        Kind::Expression => out.push(Evaluate),
        _ => {}
    }
    if !matches!(kind, Kind::Identifier | Kind::Expression) && direction == Direction::Render {
        out.push(Numeric);
    }
    if kind.supports_notation() && direction == Direction::Render {
        out.extend([Latex, Mathml, Unicode, ContentMathml]);
    }
    out
}
