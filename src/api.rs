use crate::{RULES_VERSION, expression::Expr};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! names {
    ($(#[$attr:meta])* $ty:ident { $($(#[$variant:meta])* $item:ident => $name:literal),+ $(,)? }) => {
        $(#[$attr])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
        pub enum $ty { $($(#[$variant])* #[serde(rename = $name)] $item),+ }
        impl $ty {
            pub const ALL: &'static [Self] = &[$(Self::$item),+];
            pub const fn as_str(self) -> &'static str { match self { $(Self::$item => $name),+ } }
        }
        impl std::fmt::Display for $ty {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(self.as_str()) }
        }
        impl std::str::FromStr for $ty {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $($name => Ok(Self::$item),)+
                    _ => Err(format!("{}: {}", stringify!($ty), Self::ALL.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", "))),
                }
            }
        }
    };
}

use crate::Locale;
names!(#[derive(Default)] Kind {
    #[default] Integer => "integer", Decimal => "decimal", Ordinal => "ordinal", Fraction => "fraction",
    MixedFraction => "mixed_fraction", Percent => "percent", Ratio => "ratio", Power => "power",
    Scientific => "scientific", Date => "date", Time => "time", Currency => "currency", Unit => "unit",
    Code => "code", Text => "text", Marking => "marking", Identifier => "identifier", Expression => "expression",
});
names!(
    /// Task groups for navigation. The request's kind determines its section.
    Section {
        Text => "text", Markings => "markings", Numbers => "numbers",
        Measurements => "measurements", Calendar => "calendar",
        Codes => "codes", Mathematics => "mathematics",
    }
);

impl Section {
    /// Input types in display order. The first is the default for this section.
    pub const fn kinds(self) -> &'static [Kind] {
        use Kind::*;
        match self {
            Self::Text => &[Text],
            Self::Markings => &[Marking],
            Self::Numbers => &[
                Integer,
                Decimal,
                Ordinal,
                Fraction,
                MixedFraction,
                Ratio,
                Power,
                Scientific,
            ],
            Self::Measurements => &[Unit, Currency, Percent],
            Self::Calendar => &[Date, Time],
            Self::Codes => &[Code],
            Self::Mathematics => &[Expression, Identifier],
        }
    }
}
names!(#[derive(Default)] Form {
    #[default] Words => "words", Ordinal => "ordinal", Collective => "collective", Mixed => "mixed",
    Digits => "digits", Numeric => "numeric", Evaluate => "evaluate",
    Latex => "latex", Mathml => "mathml", Unicode => "unicode", ContentMathml => "content_mathml",
});
names!(#[derive(Default)] Mode { #[default] Source => "source", Value => "value" });
names!(#[derive(Default)] Direction { #[default] Render => "render", Parse => "parse" });
names!(Syntax { Latex => "latex", Mathml => "mathml", Unicode => "unicode", Text => "text", ContentMathml => "content_mathml" });

impl Syntax {
    pub const fn xml(self) -> bool {
        matches!(self, Self::Mathml | Self::ContentMathml)
    }
}

impl Kind {
    pub fn section(self) -> Section {
        Section::ALL
            .iter()
            .copied()
            .find(|s| s.kinds().contains(&self))
            .expect("each kind belongs to one section")
    }

    /// Classes with dedicated LaTeX, MathML and Unicode grammars.
    pub const fn supports_notation(self) -> bool {
        matches!(
            self,
            Self::Integer
                | Self::Decimal
                | Self::Fraction
                | Self::MixedFraction
                | Self::Percent
                | Self::Ratio
                | Self::Power
                | Self::Scientific
                | Self::Identifier
                | Self::Expression
        )
    }
}

impl Form {
    pub const fn notation(self) -> Option<Syntax> {
        match self {
            Self::Latex => Some(Syntax::Latex),
            Self::Mathml => Some(Syntax::Mathml),
            Self::ContentMathml => Some(Syntax::ContentMathml),
            Self::Unicode => Some(Syntax::Unicode),
            _ => None,
        }
    }
}

/// Interoperable representations of the same parsed value or expression.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Notation {
    pub latex: String,
    pub mathml: String,
    /// Semantic MathML, independent of the presentation in 'mathml'.
    #[serde(default)]
    pub content_mathml: String,
    #[serde(default)]
    pub unicode: String,
}
names!(ErrorCode {
    InvalidFormat => "invalid_format", Conflict => "context_conflict", InvalidContext => "invalid_context",
    Unsupported => "unsupported", Ambiguous => "ambiguous", LimitExceeded => "limit_exceeded",
    Undefined => "undefined", Unauthorized => "unauthorized", Internal => "internal",
});

/// Context keys are checked against the locale, requested form, and class.
pub type Context = BTreeMap<String, String>;

// serde's standard map visitor silently replaces an earlier key. A request
// containing two different grammatical cases must never be treated that way.
fn context_unique<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Context, D::Error> {
    struct Unique;
    impl<'de> serde::de::Visitor<'de> for Unique {
        type Value = Context;
        fn expecting(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            fmt.write_str(crate::tr().context_object())
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Context, A::Error> {
            let mut out = Context::new();
            while let Some((key, value)) = map.next_entry::<String, String>()? {
                if out.insert(key.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!("duplicate-context:{key}")));
                }
            }
            Ok(out)
        }
    }
    d.deserialize_map(Unique)
}

pub fn parse_context(s: &str) -> Result<Context, Error> {
    #[derive(Deserialize)]
    struct Fields(#[serde(deserialize_with = "context_unique")] Context);
    if s.len() > crate::limits::REQUEST_BYTES {
        return Err(Error::limit("request_bytes"));
    }
    serde_json::from_str::<Fields>(s)
        .map(|f| f.0)
        .map_err(|e| json_error(&e))
}

pub(crate) fn json_error(error: &serde_json::Error) -> Error {
    let ui = crate::tr();
    let s = error.to_string();
    let raw = s
        .strip_suffix(&format!(
            " at line {} column {}",
            error.line(),
            error.column()
        ))
        .unwrap_or(&s);
    let mut code = ErrorCode::InvalidFormat;
    let mut message = ui.json_error(error.line(), error.column());
    // Serde exposes the location and category but only a display string for
    // field names. Keep a localized fallback for changes to that wording.
    let quoted = |prefix| {
        raw.strip_prefix(prefix)
            .and_then(|s| s.split_once('`').map(|(key, _)| key))
    };
    let detail = if let Some(key) = raw.strip_prefix("duplicate-context:") {
        code = ErrorCode::Conflict;
        ui.duplicate_context(key)
    } else if let Some(key) = quoted("missing field `") {
        ui.json_missing(key)
    } else if let Some(key) = quoted("unknown field `") {
        ui.json_unknown(key)
    } else if let Some(key) = quoted("duplicate field `") {
        ui.json_duplicate(key)
    } else if let Some(value) = quoted("unknown variant `") {
        ui.json_variant(value)
    } else if error.is_eof() {
        ui.json_incomplete().to_owned()
    } else if !error.is_data() {
        String::new()
    } else if crate::UiLanguage::ALL
        .iter()
        .any(|l| raw == l.integer_as_string())
    {
        ui.integer_as_string().to_owned()
    } else if crate::UiLanguage::ALL
        .iter()
        .any(|l| raw == l.missing_float())
    {
        ui.missing_float().to_owned()
    } else if crate::UiLanguage::ALL.iter().any(|l| raw == l.one_type()) {
        ui.one_type().to_owned()
    } else {
        ui.json_wrong_type().to_owned()
    };
    if !detail.is_empty() {
        message.push_str(". ");
        message.extend(detail.chars().take(400));
    }
    Error::new(code, message)
}

/// Strings preserve the input's spelling. Binary floats do not.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Input {
    Text(String),
    Integer(i64),
    F32 { f32: f32 },
    F64 { f64: f64 },
}

// An untagged serde enum buffers JSON floats as f64. Reading f32 directly
// from its token avoids double rounding close to a midpoint.
impl<'de> Deserialize<'de> for Input {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        struct InputVisitor;
        impl<'de> serde::de::Visitor<'de> for InputVisitor {
            type Value = Input;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(crate::tr().input_type())
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Input, E> {
                Ok(Input::from(s))
            }
            fn visit_string<E: serde::de::Error>(self, s: String) -> Result<Input, E> {
                Ok(Input::Text(s))
            }
            fn visit_i64<E: serde::de::Error>(self, n: i64) -> Result<Input, E> {
                Ok(Input::Integer(n))
            }
            fn visit_u64<E: serde::de::Error>(self, n: u64) -> Result<Input, E> {
                i64::try_from(n)
                    .map(Input::Integer)
                    .map_err(|_| E::custom(crate::tr().integer_as_string()))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Input, A::Error> {
                let key = map
                    .next_key::<String>()?
                    .ok_or_else(|| A::Error::custom(crate::tr().missing_float()))?;
                let value = match key.as_str() {
                    "f32" => Input::from(map.next_value::<f32>()?),
                    "f64" => Input::from(map.next_value::<f64>()?),
                    _ => return Err(A::Error::unknown_field(&key, &["f32", "f64"])),
                };
                if map.next_key::<serde::de::IgnoredAny>()?.is_some() {
                    return Err(A::Error::custom(crate::tr().one_type()));
                }
                Ok(value)
            }
        }
        d.deserialize_any(InputVisitor)
    }
}

impl From<&str> for Input {
    fn from(s: &str) -> Self {
        Self::Text(s.to_owned())
    }
}
impl From<String> for Input {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl From<f32> for Input {
    fn from(f32: f32) -> Self {
        Self::F32 { f32 }
    }
}
impl From<f64> for Input {
    fn from(f64: f64) -> Self {
        Self::F64 { f64 }
    }
}
impl From<i64> for Input {
    fn from(n: i64) -> Self {
        Self::Integer(n)
    }
}
impl From<i32> for Input {
    fn from(n: i32) -> Self {
        Self::Integer(n.into())
    }
}
impl From<num_bigint::BigInt> for Input {
    fn from(n: num_bigint::BigInt) -> Self {
        Self::Text(n.to_string())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "policy", rename_all = "snake_case", deny_unknown_fields)]
pub enum FloatPolicy {
    Shortest,
    /// Round halfway cases to the even last digit.
    Fixed {
        #[schemars(range(max = 18))]
        places: u8,
    },
}

// A tagged serde unit variant can silently ignore extra properties. Decode
// "shortest" as an empty object so the wire format matches its JSON Schema.
impl<'de> Deserialize<'de> for FloatPolicy {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(tag = "policy", rename_all = "snake_case", deny_unknown_fields)]
        enum Wire {
            Shortest {},
            Fixed { places: u8 },
        }
        Ok(match Wire::deserialize(d)? {
            Wire::Shortest {} => Self::Shortest,
            Wire::Fixed { places } => Self::Fixed { places },
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub ui_language: Option<crate::UiLanguage>,
    pub kind: Kind,
    pub form: Form,
    pub mode: Mode,
    pub syntax: Option<Syntax>,
    pub float: Option<FloatPolicy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub input: Input,
    pub locale: Locale,
    /// Language for diagnostic text and clarification labels, independent of the reading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_language: Option<crate::UiLanguage>,
    pub kind: Kind,
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub form: Form,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syntax: Option<Syntax>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub float: Option<FloatPolicy>,
    #[serde(default, deserialize_with = "context_unique")]
    #[schemars(with = "Context")]
    pub context: Context,
    /// Local to this request. A nonempty list takes precedence over any
    /// dictionaries configured by the caller. Never included in the answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 64))]
    pub dictionaries: Vec<crate::UserDictionary>,
}

impl Request {
    pub fn new(input: impl Into<Input>, locale: Locale, kind: Kind) -> Self {
        Self::with_options(
            input,
            locale,
            Options {
                kind,
                ..Default::default()
            },
            Context::new(),
        )
    }

    pub fn with_options(
        input: impl Into<Input>,
        locale: Locale,
        options: Options,
        context: Context,
    ) -> Self {
        Self {
            input: input.into(),
            locale,
            ui_language: options.ui_language,
            kind: options.kind,
            direction: Direction::Render,
            form: options.form,
            mode: options.mode,
            syntax: options.syntax,
            float: options.float,
            context,
            dictionaries: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Alternative {
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Candidate {
    pub value: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Context::is_empty")]
    pub context: Context,
}

impl Candidate {
    pub(crate) fn new(value: impl Into<String>, reason: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            reason: reason.into(),
            context: Context::new(),
        }
    }

    pub(crate) fn with(mut self, key: &str, value: &str) -> Self {
        self.context.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FieldRequest {
    pub field: String,
    pub reason: String,
    pub allowed: Vec<String>,
    pub examples: Vec<String>,
}

/// A separate presentation of a computed answer. The top-level tree and
/// notation continue to describe the input, even during evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Evaluation {
    pub approximate: bool,
    pub ast: Expr,
    pub notation: Notation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Output {
    pub text: String,
    pub value: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ast: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notation: Option<Notation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluation: Option<Evaluation>,
    pub alternatives: Vec<Alternative>,
    pub applied_context: Context,
    pub rules: Vec<String>,
    pub rules_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
#[must_use]
pub enum Outcome {
    Complete(Box<Output>),
    NeedsContext {
        fields: Vec<FieldRequest>,
        applied_context: Context,
        rules_version: String,
    },
}

pub type RenderOutcome = Outcome;
pub type ParseOutcome = Outcome;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Error {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub candidates: Vec<Candidate>,
    pub rules_version: String,
}

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            field: None,
            candidates: Vec::new(),
            rules_version: RULES_VERSION.into(),
        }
    }

    pub fn at(mut self, field: &str) -> Self {
        self.field = Some(field.into());
        self
    }

    pub fn limit(resource: &str) -> Self {
        Self::new(
            ErrorCode::LimitExceeded,
            crate::tr().resource_limit(resource),
        )
        .at(resource)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}

/// JSON on the wire is a tagged outcome or a machine-readable error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Response {
    Outcome(Outcome),
    Failure { status: ErrorStatus, error: Error },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum ErrorStatus {
    #[serde(rename = "error")]
    Error,
}

impl From<Result<Outcome, Error>> for Response {
    fn from(value: Result<Outcome, Error>) -> Self {
        match value {
            Ok(outcome) => Self::Outcome(outcome),
            Err(error) => Self::Failure {
                status: ErrorStatus::Error,
                error,
            },
        }
    }
}
