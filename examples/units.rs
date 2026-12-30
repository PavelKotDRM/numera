//! Generate the offline three-language dictionary from the same API as the GUI.
//! cargo run --locked --no-default-features --example units [-- --check]
use numera::{Kind, Locale, Outcome, Request, convert, units};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct Record {
    code: &'static str,
    aliases: &'static [String],
    context_aliases: &'static [String],
    okei: &'static [String],
    names: [&'static str; 3],
    examples: [String; 3],
}

fn example(locale: Locale, code: &str) -> String {
    let q = Request::new(format!("2 {code}"), locale, Kind::Unit);
    let Ok(Outcome::Complete(output)) = convert(&q) else {
        panic!("Invalid example for {code} in {locale}")
    };
    output.text
}

fn main() {
    let locales = [Locale::Ru, Locale::En, Locale::Zh];
    let mut localized = locales.map(units);
    let mut records = Vec::new();
    for unit in units(Locale::Ru) {
        records.push(Record {
            code: unit.code,
            aliases: unit.aliases,
            context_aliases: unit.context_aliases,
            okei: unit.okei,
            names: localized.each_mut().map(|entries| {
                let next = entries.next().unwrap();
                assert_eq!(next.code, unit.code);
                next.name
            }),
            examples: locales.map(|l| example(l, unit.code)),
        });
    }
    let count: usize = records.iter().map(|u| 1 + u.aliases.len()).sum();
    let codes: usize = records.iter().map(|u| u.okei.len()).sum();
    let json = serde_json::to_string(&records)
        .unwrap()
        .replace('<', r"\u003c");
    let page = include_str!("units.html")
        .replace("\r\n", "\n")
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
        .replace("{{count}}", &count.to_string())
        .replace("{{codes}}", &codes.to_string())
        .replace("{{records}}", &json);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Docs/units.html");
    if std::env::args().nth(1).as_deref() == Some("--check") {
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n")
                == page,
            "Regenerate Docs/units.html with cargo run --example units"
        );
    } else {
        std::fs::write(&path, page).unwrap();
    }
    println!(
        "{} entries, {count} spellings, {codes} OKEI codes in {}",
        records.len(),
        path.display()
    );
}
