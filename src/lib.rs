//! Exact numeric notation for Russian, US English and Simplified Chinese.
//!
//! ```
//! use numera::{render, Locale, Options, Context, Outcome};
//! let out = render(42, Locale::En, Options::default(), Context::new())?;
//! let Outcome::Complete(result) = out else { unreachable!() };
//! assert_eq!(result.text, "forty-two");
//! # Ok::<(), numera::Error>(())
//! ```
mod agreement;
mod api;
mod calendar;
mod context;
mod dictionary;
mod engine;
mod expression;
#[cfg(feature = "gui")]
pub mod gui;
#[cfg(feature = "http")]
pub mod http;
mod i18n;
mod identifier;
mod languages;
pub mod limits;
mod marking;
mod measure;
mod number;
mod numeric;
mod phone;
mod schema;
mod text;
mod words;

// Exercise the Rust examples shipped with both the source and binary archives.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../Docs/api-v1.md")]
pub struct UserGuide;

pub use api::*;
pub use context::context_fields;
pub use dictionary::{
    DictionaryEntry, DictionarySet, EntryKind, UnitForms, UnitGender, UserDictionary,
    parse_dictionaries, read_dictionaries,
};
pub use engine::forms;
pub use expression::{CollectionKind, Expr, MatrixStyle};
pub use i18n::{UiLanguage, tr};
use languages::Family;
pub use languages::Locale;
pub use measure::{UnitInfo, search_units, unit_page, units};

pub const RULES_VERSION: &str = "1.7.0";

/// Run either direction through the common request contract.
pub fn convert(request: &Request) -> Result<Outcome, Error> {
    DictionarySet::default().convert(request)
}

pub fn render(
    input: impl Into<Input>,
    locale: Locale,
    options: Options,
    context: Context,
) -> Result<RenderOutcome, Error> {
    convert(&Request::with_options(input, locale, options, context))
}

pub fn parse_words(
    text: &str,
    locale: Locale,
    options: Options,
    context: Context,
) -> Result<ParseOutcome, Error> {
    let mut req = Request::with_options(text, locale, options, context);
    req.direction = Direction::Parse;
    convert(&req)
}

pub fn read_expression(
    source: &str,
    syntax: Syntax,
    locale: Locale,
    mut options: Options,
    context: Context,
) -> Result<RenderOutcome, Error> {
    options.kind = Kind::Expression;
    options.syntax = Some(syntax);
    render(source, locale, options, context)
}

/// Decode a bounded JSON request. Semantic checks are performed by [convert].
pub fn parse_request(bytes: &[u8]) -> Result<Request, Error> {
    if bytes.len() > limits::REQUEST_BYTES {
        return Err(Error::limit("request_bytes"));
    }
    // A derived struct also accepts a positional sequence. The public JSON
    // contract requires named fields, even when the sequence has the right size.
    if bytes.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'[') {
        return Err(Error::new(
            ErrorCode::InvalidFormat,
            tr().json_object_required(),
        ));
    }
    serde_json::from_slice(bytes).map_err(|e| {
        // A bad field may precede the UI preference. Read only the tag on
        // the error path. Do not bypass duplicate or unknown field checks.
        #[derive(serde::Deserialize)]
        struct Preference {
            ui_language: Option<UiLanguage>,
        }
        let selected = if e.is_data() {
            serde_json::from_slice::<Preference>(bytes)
                .ok()
                .and_then(|p| p.ui_language)
        } else {
            None
        };
        selected
            .unwrap_or_else(tr)
            .with_current(|| api::json_error(&e))
    })
}

/// Decode one bounded JSON request with the same diagnostics in batch and HTTP modes.
pub fn convert_json(bytes: &[u8]) -> Response {
    parse_request(bytes).and_then(|req| convert(&req)).into()
}

pub fn schemas() -> serde_json::Value {
    serde_json::json!({
        "rules_version": RULES_VERSION,
        "request": schema::request(),
        "response": schemars::schema_for!(Response)
    })
}

/// Machine-readable coverage and the same context choices as the GUI.
pub fn catalog() -> serde_json::Value {
    let mut entries = Vec::new();
    for &locale in Locale::ALL {
        for &kind in Kind::ALL {
            let mut profiles = Vec::new();
            for form in forms(kind, locale, Direction::Render) {
                let reverse = forms(kind, locale, Direction::Parse).contains(&form);
                let fields = context_fields(kind, locale, form);
                profiles.push(serde_json::json!({"form":form,"parse":reverse,"fields":fields}));
            }
            if !profiles.is_empty() {
                let syntaxes = if kind.supports_notation() {
                    Syntax::ALL
                } else {
                    &[]
                };
                entries.push(serde_json::json!({"kind":kind,"locale":locale,"profiles":profiles,
                    "syntaxes":syntaxes,"examples":{"render":locale.example(kind, Direction::Render),
                    "parse":locale.example(kind,Direction::Parse)}}));
            }
        }
    }
    let languages: Vec<_> = Locale::ALL.iter().map(|locale|serde_json::json!({
        "locale":locale,"name":locale.native_name(),"word_digits":limits::word_digits(*locale)
    })).collect();
    let interfaces: Vec<_> = UiLanguage::ALL
        .iter()
        .map(|locale| {
            serde_json::json!({
                "locale":locale,"name":locale.native_name()
            })
        })
        .collect();
    let sections: Vec<_> = Section::ALL
        .iter()
        .map(|section| serde_json::json!({"section":section, "kinds":section.kinds()}))
        .collect();
    serde_json::json!({"rules_version":RULES_VERSION,"languages":languages,"ui_languages":interfaces, "sections":sections,
        "entries":entries,"limits":limits::catalog()})
}
