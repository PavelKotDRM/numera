//! Reviewed readings are independent of the dictionaries in src/. Each
//! additional language gets its own column in the fixture, keyed by wire tag.
use numera::*;
use std::collections::BTreeSet;

const SOURCES: &str = include_str!("../../Docs/sources-v1.md");

fn validate_references(keys: &str) {
    assert!(!keys.trim().is_empty());
    for key in keys.split_whitespace() {
        assert!(
            SOURCES.contains(&format!("| {key} |")),
            "Unknown source {key}"
        );
    }
}

pub fn cases() -> Vec<(Request, &'static str, &'static str)> {
    let mut cases = Vec::new();
    let mut lines = include_str!("../fixtures/golden.tsv").lines();
    let columns: Vec<_> = lines.next().unwrap().split('\t').collect();
    let locales: Vec<Locale> = columns[4..columns.len() - 1]
        .iter()
        .map(|tag| tag.parse().unwrap())
        .collect();
    assert_eq!(
        locales.len(),
        Locale::ALL.len(),
        "Add one fixture column per language"
    );
    assert_eq!(
        locales.iter().collect::<BTreeSet<_>>(),
        Locale::ALL.iter().collect()
    );
    for row in lines {
        let c = row.split('\t').collect::<Vec<_>>();
        assert_eq!(c.len(), columns.len(), "{row}");
        validate_references(c.last().unwrap());
        let kind = c[0].parse().unwrap();
        let form = c[1].parse().unwrap();
        for (&locale, &text) in locales.iter().zip(&c[4..]) {
            if text == "—" {
                continue;
            }
            let mut r = Request::new(c[2], locale, kind);
            r.form = form;
            if locale == Locale::Ru
                && (kind == Kind::Ordinal || matches!(form, Form::Ordinal | Form::Mixed))
            {
                r.context.insert("profile".into(), "citation".into());
            }
            if forms(kind, locale, Direction::Render).contains(&form) {
                cases.push((r.clone(), text, c[3]));
            }
            if form != Form::Evaluate && forms(kind, locale, Direction::Parse).contains(&form) {
                let mut reverse = r.clone();
                reverse.direction = Direction::Parse;
                reverse.input = text.into();
                cases.push((reverse, c[3], c[3]));
            }
            if form == Form::Words
                && forms(kind, locale, Direction::Render).contains(&Form::Numeric)
            {
                r.form = Form::Numeric;
                r.context.clear();
                cases.push((r, c[3], c[3]));
            }
        }
    }
    let mut spoken = include_str!("../fixtures/spoken_eval.tsv").lines();
    let header = spoken.next().unwrap().split('\t').collect::<Vec<_>>();
    for row in spoken {
        let c = row.split('\t').collect::<Vec<_>>();
        assert_eq!(header.len(), c.len());
        validate_references(c.last().unwrap());
        for i in 1..header.len() - 1 {
            let mut req = Request::new(c[i], header[i].parse().unwrap(), Kind::Expression);
            req.direction = Direction::Parse;
            req.form = Form::Evaluate;
            cases.push((req, c[0], c[0]));
        }
    }
    for row in include_str!("../fixtures/notation.tsv").lines().skip(1) {
        let c = row.split('\t').collect::<Vec<_>>();
        assert_eq!(c.len(), 7);
        validate_references(c[6]);
        let kind = c[0].parse().unwrap();
        for &locale in Locale::ALL {
            for (form, input, expected) in [
                (Form::Latex, c[3], c[2]),
                (Form::Mathml, c[2], c[3]),
                (Form::Unicode, c[2], c[4]),
                (Form::ContentMathml, c[2], c[5]),
                (Form::Latex, c[5], c[2]),
            ] {
                if forms(kind, locale, Direction::Render).contains(&form) {
                    let mut req = Request::new(input, locale, kind);
                    req.form = form;
                    cases.push((req, expected, c[1]));
                }
            }
        }
    }
    cases
}
