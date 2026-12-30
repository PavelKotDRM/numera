//! User-interface language is separate from the locale of a numerical value.
//! The generated methods have typed arity and use only compiled format strings.
use std::cell::Cell;

include!(concat!(env!("OUT_DIR"), "/messages.rs"));

thread_local! {
    static CURRENT: Cell<UiLanguage> = const { Cell::new(UiLanguage::EnUs) };
}

/// Return the language active in this synchronous call, English by default.
pub fn tr() -> UiLanguage {
    CURRENT.get()
}

struct Restore(UiLanguage);
impl Drop for Restore {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

impl UiLanguage {
    /// Scope a synchronous operation to this language, restoring the previous
    /// value on return or unwind. Do not wrap a future. Set Request::ui_language
    /// when dispatching a request to a worker thread.
    pub fn with_current<T>(self, work: impl FnOnce() -> T) -> T {
        let _restore = Restore(CURRENT.replace(self));
        work()
    }

    /// Exact match first, then the primary language for a system locale.
    /// No such fallback is used for parsing numeric locale identifiers.
    pub fn matching(tag: &str) -> Option<Self> {
        let tag = tag.split(['.', '@']).next()?.replace('_', "-");
        let primary = tag.split('-').next()?;
        Self::ALL
            .iter()
            .copied()
            .find(|l| l.as_str().eq_ignore_ascii_case(&tag))
            .or_else(|| {
                Self::ALL.iter().copied().find(|l| {
                    l.as_str()
                        .split('-')
                        .next()
                        .is_some_and(|id| id.eq_ignore_ascii_case(primary))
                })
            })
    }
}

impl std::fmt::Display for UiLanguage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}
impl std::str::FromStr for UiLanguage {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|l| l.as_str() == s)
            .ok_or_else(|| {
                tr().available_languages(
                    Self::ALL
                        .iter()
                        .map(|l| l.as_str())
                        .collect::<Vec<_>>()
                        .join(", "),
                )
            })
    }
}
