//! Resource limits shared by the library, user interfaces, and HTTP service.
use crate::{Error, Locale};
use std::time::{Duration, Instant};

pub const INPUT_BYTES: usize = 16_384;
pub const FORMULA_BYTES: usize = 2048;
pub const XML_NODES: u32 = 1024;
pub const XML_DEPTH: usize = 64;
pub const DIGITS: usize = 1024;
pub const RU_ORDINAL: u128 = 999_999;
pub const FLOAT_PLACES: u8 = 18;
pub const DENOMINATOR: u32 = 999;
pub const EXPONENT_DIGITS: usize = 4;
pub const CURRENCY_PLACES: usize = 2;
pub const IDENTIFIER_CHARS: usize = 32;
pub const FIELDS: usize = 16;
pub const FIELD_BYTES: usize = 128;
pub const DICTIONARIES: usize = 64;
pub const DICTIONARY_ENTRIES: usize = 4096;
pub const DICTIONARY_BYTES: usize = 2 * 1024 * 1024;
pub const READING_BYTES: usize = 512;
pub const MACRO_BYTES: usize = 8192;
pub const MACRO_DEFINITIONS: usize = 128;
pub const MACRO_EXPANSIONS: usize = 1024;
pub const MACRO_TOKENS: usize = 16_384;
pub const MACRO_DEPTH: usize = 48;
pub fn field_bytes(key: &str) -> usize {
    if key == "macros" {
        MACRO_BYTES
    } else {
        FIELD_BYTES
    }
}
pub const TOKENS: usize = 512;
pub const NODES: usize = 256;
pub const DEPTH: usize = 32;
pub const VARIANTS: usize = 8;
pub const WORKING_BYTES: usize = 8 * 1024 * 1024;
pub const REQUEST_BYTES: usize = 32 * 1024;
pub const RESPONSE_BYTES: usize = 128 * 1024;
pub const REQUEST_TIME: Duration = Duration::from_millis(250);
pub const HTTP_TIME: Duration = Duration::from_secs(5);
pub const RATE: usize = 60;
pub const RATE_WINDOW: Duration = Duration::from_secs(60);
pub const IN_FLIGHT: usize = 8;
pub const CONNECTIONS: usize = 64;
pub const IDLE_SECONDS: u64 = 60;
pub const BATCH_CALLS: usize = 16;
pub const EXPONENT: u32 = 32;
pub const COMPONENT_BITS: u64 = 4096;
pub const EVALUATION_STEPS: usize = 100_000;
pub const ITERATIONS: usize = 10_000;
pub const SYMBOLIC_NODES: usize = 512;

/// Significant integer digits for named scales in the active dictionary.
pub const fn word_digits(l: Locale) -> usize {
    l.pack().numbers.max_digits
}

pub(crate) fn catalog() -> serde_json::Value {
    let scales: std::collections::BTreeMap<_, _> = Locale::ALL
        .iter()
        .map(|&l| (l.as_str(), word_digits(l)))
        .collect();
    let mut limits = serde_json::json!({
        "input_bytes":INPUT_BYTES, "formula_bytes":FORMULA_BYTES,
        "mathml_bytes":INPUT_BYTES, "xml_nodes":XML_NODES, "xml_depth":XML_DEPTH,
        "digits":DIGITS, "identifier_chars":IDENTIFIER_CHARS,
        "word_digits":scales,
        "ru_ordinal":RU_ORDINAL, "float_places":FLOAT_PLACES, "currency_places":CURRENCY_PLACES,
        "denominator":DENOMINATOR, "exponent_digits":EXPONENT_DIGITS,
        "context_fields":FIELDS,"context_bytes":FIELD_BYTES, "tokens":TOKENS,
        "macro_bytes":MACRO_BYTES, "macro_definitions":MACRO_DEFINITIONS,
        "macro_expansions":MACRO_EXPANSIONS, "macro_tokens":MACRO_TOKENS, "macro_depth":MACRO_DEPTH,
        "nodes":NODES, "depth":DEPTH, "variants":VARIANTS,
        "working_bytes":WORKING_BYTES, "time_ms":REQUEST_TIME.as_millis(),
        "request_bytes":REQUEST_BYTES, "response_bytes":RESPONSE_BYTES,
        "http_time_ms":HTTP_TIME.as_millis(), "rate":RATE,
        "rate_window_seconds":RATE_WINDOW.as_secs(), "concurrency":IN_FLIGHT,
        "evaluation_exponent":EXPONENT,"component_bits":COMPONENT_BITS,
        "evaluation_steps":EVALUATION_STEPS,"iterations":ITERATIONS,
        "derivative_order":DEPTH,"symbolic_nodes":SYMBOLIC_NODES
    });
    limits["dictionaries"] = DICTIONARIES.into();
    limits["dictionary_entries"] = DICTIONARY_ENTRIES.into();
    limits["dictionary_bytes"] = DICTIONARY_BYTES.into();
    limits["reading_bytes"] = READING_BYTES.into();
    limits["max_connections"] = CONNECTIONS.into();
    limits["idle_seconds"] = IDLE_SECONDS.into();
    limits["batch_calls"] = BATCH_CALLS.into();
    limits
}

/// Count the serialized bytes without building a second copy of the response.
pub(crate) fn check_response(value: &impl serde::Serialize) -> Result<(), Error> {
    struct Sink(usize);
    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_sub(buf.len())
                .ok_or(std::io::ErrorKind::FileTooLarge)?;
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    serde_json::to_writer(Sink(RESPONSE_BYTES), value).map_err(|_| Error::limit("response_bytes"))
}

#[derive(Debug, Clone)]
pub(crate) struct Budget {
    start: Instant,
    remaining: usize,
}

impl Budget {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
            remaining: WORKING_BYTES,
        }
    }

    pub(crate) fn check(&self) -> Result<(), Error> {
        if self.start.elapsed() > REQUEST_TIME {
            return Err(Error::limit("time"));
        }
        Ok(())
    }

    pub(crate) fn reserve(&mut self, bytes: usize) -> Result<(), Error> {
        self.remaining = self
            .remaining
            .checked_sub(bytes)
            .ok_or_else(|| Error::limit("memory"))?;
        self.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets() {
        let mut b = Budget::new();
        b.reserve(WORKING_BYTES).unwrap();
        assert_eq!(b.reserve(1).unwrap_err().field.as_deref(), Some("memory"));
        b.start -= REQUEST_TIME + Duration::from_millis(1);
        assert_eq!(b.check().unwrap_err().field.as_deref(), Some("time"));
    }

    #[test]
    fn response_bytes_and_candidate_limit() {
        // JSON adds one double quote at either end.
        check_response(&"x".repeat(RESPONSE_BYTES - 2)).unwrap();
        let err = check_response(&"x".repeat(RESPONSE_BYTES - 1)).unwrap_err();
        assert_eq!(err.field.as_deref(), Some("response_bytes"));
        let choices = vec![crate::Candidate::new("1", "reason"); VARIANTS + 1];
        let crate::engine::Fault::Error(err) = crate::engine::Fault::ambiguous("test", choices)
        else {
            panic!()
        };
        assert_eq!(err.field.as_deref(), Some("variants"));
    }
}
