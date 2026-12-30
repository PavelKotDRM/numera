//! Translate only complete, predefined named references to numeric XML
//! references before parsing. No DTD, nested expansion or markup insertion.
use super::*;
use std::borrow::Cow;
use std::sync::OnceLock;

fn lookup(key: &str) -> Option<&'static str> {
    static TABLE: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        include_str!("entities.tsv")
            .lines()
            .map(|line| {
                line.split_once('\t')
                    .expect("generated named character table")
            })
            .collect()
    });
    let index = table.binary_search_by_key(&key, |row| row.0).ok()?;
    Some(table[index].1)
}

pub(crate) fn expand(source: &str) -> Res<Cow<'_, str>> {
    if source.len() > limits::INPUT_BYTES {
        return Err(Fault::limit("input_bytes"));
    }
    if !source.contains('&') {
        return Ok(Cow::Borrowed(source));
    }
    let mut out = String::new();
    let mut rest = source;
    let mut start = 0;
    while let Some(n) = rest.find(['&', '<']) {
        rest = &rest[n..];
        if rest.starts_with('<') {
            let end = if rest.starts_with("<!--") {
                "-->"
            } else if rest.starts_with("<![CDATA[") {
                "]]>"
            } else if rest.starts_with("<?") {
                "?>"
            } else {
                // Let the XML parser report malformed declarations/DTDs.
                if rest.starts_with("<!") {
                    break;
                }
                rest = &rest[1..];
                continue;
            };
            let Some((_, tail)) = rest.split_once(end) else {
                break;
            };
            rest = tail;
            continue;
        }
        let offset = source.len() - rest.len();
        rest = &rest[1..];
        let len = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
        let (key, after) = rest.split_at(len);
        if key.is_empty() || matches!(key, "amp" | "lt" | "gt" | "quot" | "apos") {
            continue;
        }
        if let Some(tail) = after.strip_prefix(';')
            && let Some(value) = lookup(key)
        {
            if out.len() + offset - start + value.len() > limits::INPUT_BYTES {
                return Err(Fault::limit("input_bytes"));
            }
            out.push_str(&source[start..offset]);
            out.push_str(value);
            start = source.len() - tail.len();
            rest = tail;
        }
    }
    if start == 0 {
        return Ok(Cow::Borrowed(source));
    }
    out.push_str(&source[start..]);
    if out.len() > limits::INPUT_BYTES {
        return Err(Fault::limit("input_bytes"));
    }
    Ok(Cow::Owned(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_named_reference_is_inert_xml_character_data() {
        let mut count = 0;
        for row in include_str!("entities.tsv").lines() {
            let (key, refs) = row.split_once('\t').unwrap();
            let original = format!("<cs>&{key};</cs>");
            let xml = expand(&original).unwrap();
            let doc = document(&xml).unwrap();
            let elem = doc.root_element();
            assert!(elem.first_element_child().is_none());
            let expected = refs
                .split_terminator(';')
                .map(|code| char::from_u32(u32::from_str_radix(&code[3..], 16).unwrap()).unwrap())
                .collect::<String>();
            assert_eq!(elem.text(), Some(expected.as_str()), "{key}");
            count += 1;
        }
        assert_eq!(count, 2125);
    }
}
