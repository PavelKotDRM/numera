//! Generate typed, compile-checked accessors from all locale catalogs.
//! The English catalog defines the keys. Each replacement has a numbered
//! slot so other languages can reorder it without rearranging Rust code.
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    fs, io,
    path::PathBuf,
};

type Catalog = BTreeMap<String, String>;

fn parse(text: &str, tag: &str) -> Catalog {
    let mut map = Catalog::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once(" = ")
            .unwrap_or_else(|| panic!("{tag} line {} needs key = value", i + 1));
        assert!(
            key.starts_with(|c: char| c.is_ascii_lowercase())
                && key
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{tag}: invalid key {key}"
        );
        assert!(!value.trim().is_empty(), "{tag}: empty {key}");
        assert!(
            map.insert(key.to_owned(), value.replace(r"\n", "\n"))
                .is_none(),
            "{tag}: duplicate {key}"
        );
    }
    map
}

fn slots(value: &str, key: &str) -> BTreeSet<usize> {
    let mut rest = value;
    let mut slots = BTreeSet::new();
    while let Some((head, tail)) = rest.split_once('{') {
        assert!(!head.contains('}'), "{key}: unmatched brace");
        let (n, suffix) = tail
            .split_once('}')
            .unwrap_or_else(|| panic!("{key}: unmatched brace"));
        let i = n
            .parse::<usize>()
            .unwrap_or_else(|_| panic!("{key}: expected a numbered placeholder"));
        assert!(i < 16, "{key}: placeholder index out of range");
        slots.insert(i);
        rest = suffix;
    }
    assert!(!rest.contains('}'), "{key}: unmatched brace");
    slots
}

pub fn generate() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build_support/messages.rs");
    println!("cargo:rerun-if-changed=locales");
    let mut languages = BTreeMap::new();
    let mut variants = BTreeSet::new();
    for file in fs::read_dir("locales")? {
        let path = file?.path();
        if path.extension().and_then(|s| s.to_str()) != Some("lang") {
            continue;
        }
        let tag = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("Use UTF-8 catalog names");
        assert!(
            tag.split('-').all(|part| (1..=8).contains(&part.len())
                && part.bytes().all(|b| b.is_ascii_alphanumeric()))
                && tag.as_bytes()[0].is_ascii_alphabetic(),
            "Invalid catalog name {tag}"
        );
        let variant = tag
            .split('-')
            .map(|part| format!("{}{}", part[..1].to_uppercase(), part[1..].to_lowercase()))
            .collect::<String>();
        assert!(
            variants.insert(variant.clone()),
            "Duplicate language variant {variant}"
        );
        languages.insert(
            tag.to_string(),
            (variant, parse(&fs::read_to_string(&path)?, tag)),
        );
    }
    let base = &languages
        .get("en-US")
        .expect("Missing locales/en-US.lang")
        .1;
    assert!(base.contains_key("native_name"));
    for (tag, (_, map)) in &languages {
        for key in map.keys() {
            assert!(base.contains_key(key), "{tag}: unexpected key {key}");
        }
        for (key, value) in base {
            let other = map
                .get(key)
                .unwrap_or_else(|| panic!("{tag}: missing key {key}"));
            assert_eq!(
                slots(value, key),
                slots(other, key),
                "{tag}: placeholders for {key}"
            );
        }
    }

    let mut out = String::from(
        "#[derive(Debug,Clone,Copy,PartialEq,Eq,Default,Hash,serde::Serialize,serde::Deserialize,schemars::JsonSchema)]\npub enum UiLanguage {\n",
    );
    for (tag, (variant, _)) in &languages {
        if tag == "en-US" {
            out.push_str("#[default]\n");
        }
        writeln!(out, "#[serde(rename={tag:?})] {variant},").unwrap();
    }
    out.push_str("}\nimpl UiLanguage {\npub const ALL:&'static [Self] = &[");
    for (v, _) in languages.values() {
        write!(out, "Self::{v},").unwrap();
    }
    out.push_str("];\npub const fn as_str(self)->&'static str { match self {\n");
    for (tag, (v, _)) in &languages {
        writeln!(out, "Self::{v}=>{tag:?},").unwrap();
    }
    out.push_str("}}\n");

    for (key, value) in base {
        let args = slots(value, key);
        assert!(
            args.iter().copied().eq(0..args.len()),
            "{key}: number placeholders from zero"
        );
        let kind = if args.is_empty() {
            "&'static str"
        } else {
            "String"
        };
        write!(out, "pub fn {key}(self").unwrap();
        for n in &args {
            write!(out, ", a{n}:impl std::fmt::Display").unwrap();
        }
        writeln!(out, ")-> {kind} {{ match self {{").unwrap();
        for (v, strings) in languages.values() {
            let text = &strings[key];
            write!(out, "Self::{v}=>").unwrap();
            if args.is_empty() {
                writeln!(out, "{text:?},").unwrap();
            } else {
                write!(out, "format!({text:?}").unwrap();
                for n in &args {
                    write!(out, ",a{n}").unwrap();
                }
                out.push_str("),\n");
            }
        }
        out.push_str("}}\n");
    }
    out.push_str("}\n");
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR missing"));
    fs::write(dir.join("messages.rs"), out)
}
