//! Build the offline example page with the same expressions as the desktop.
//! cargo run --locked --no-default-features --example gallery [-- --check]
use numera::{Form, Kind, Locale, Outcome, Request, Syntax, UiLanguage, convert};
use std::fmt::Write;
use std::path::Path;

#[path = "../src/gui/samples.rs"]
mod samples;
use samples::Sample;

const LANGS: [(UiLanguage, Locale, &str); 3] = [
    (UiLanguage::RuRu, Locale::Ru, "ru"),
    (UiLanguage::EnUs, Locale::En, "en"),
    (UiLanguage::ZhCn, Locale::Zh, "zh"),
];
type Label = fn(UiLanguage) -> &'static str;
const TOPICS: [Label; 5] = [
    UiLanguage::gallery_calculus,
    UiLanguage::gallery_ops,
    UiLanguage::gallery_algebra,
    UiLanguage::gallery_sets,
    UiLanguage::gallery_formats,
];

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn localized(f: impl Fn(UiLanguage, Locale) -> String) -> String {
    LANGS
        .into_iter()
        .map(|(ui, l, lang)| format!(r#"<span lang="{lang}">{}</span>"#, escape(&f(ui, l))))
        .collect()
}
fn label(key: Label) -> String {
    localized(|ui, _| key(ui).into())
}
fn render(s: &Sample, l: Locale, form: Form, strict: bool) -> Box<numera::Output> {
    let mut q = Request::new(s.source, l, Kind::Expression);
    q.form = form;
    q.syntax = Some(s.syntax());
    if strict {
        q.context.insert("content_profile".into(), "strict".into());
    }
    if form == Form::Evaluate && !s.bindings.is_empty() {
        q.context.insert("bindings".into(), s.bindings.into());
    }
    let Outcome::Complete(a) = convert(&q).unwrap_or_else(|e| panic!("{} {l} {e}", s.source))
    else {
        unreachable!()
    };
    a
}

// This view uses typographical spacing. The copyable XML below always
// retains the original operators for conversion back into a syntax tree.
fn display(xml: &str, approximate: bool) -> String {
    let doc = roxmltree::Document::parse(xml).expect("generated Presentation MathML");
    let mut m = xml.to_string();
    let mut marks = Vec::new();
    for op in doc.descendants().filter(|x| x.has_tag_name("mo")) {
        if matches!(op.text(), Some("×" | "∗"))
            && let Some(l) = op.prev_sibling_element()
            && let Some(r) = op.next_sibling_element()
            && matches!(l.tag_name().name(), "mn" | "mi" | "msup" | "msub")
            && (r.has_tag_name("mi")
                || matches!(r.tag_name().name(), "msub" | "msup")
                    && r.first_element_child()
                        .is_some_and(|x| x.has_tag_name("mi")))
        {
            marks.push(op.range());
        }
    }
    for mark in marks.into_iter().rev() {
        m.replace_range(mark, "<mo>&#x2062;</mo>");
    }
    if approximate {
        m.insert_str(m.find('>').unwrap() + 1, "<mrow><mo>≈</mo>");
        m.insert_str(m.rfind("</math>").unwrap(), "</mrow>");
    }
    m.replacen("<math ", "<math display=\"block\" ", 1).replace(
        "<mo>ⅆ</mo>",
        "<mspace width=\"0.16em\"></mspace><mi mathvariant=\"normal\">d</mi>",
    )
}

fn card(s: &Sample, idx: usize) -> String {
    let calc = render(s, Locale::Ru, Form::Evaluate, false);
    let eval = calc.evaluation.unwrap();
    let n = calc.notation.unwrap();
    let expr = display(&n.mathml, false);
    let title = label(s.title);
    let answer = display(&eval.notation.mathml, eval.approximate);
    let strict = render(s, Locale::Ru, Form::ContentMathml, true).text;
    let read = localized(|_, l| render(s, l, Form::Words, false).text);
    let more = localized(|_, l| {
        match l {
            Locale::Ru => "Чтение и запись",
            Locale::En => "Reading and notation",
            _ => "读法与写法",
        }
        .into()
    });
    let original = localized(|_, l| {
        match l {
            Locale::Ru => "Исходник",
            Locale::En => "Input",
            _ => "原始输入",
        }
        .into()
    });
    let bindings = if s.bindings.is_empty() {
        String::new()
    } else {
        format!(
            "<p class=\"binding\">{} <code>{}</code></p>",
            label(UiLanguage::field_bindings),
            escape(s.bindings)
        )
    };
    let mut codes = String::new();
    for (i, (name, code)) in [
        (original, s.source),
        ("LaTeX".into(), &n.latex),
        ("MathML".into(), &n.mathml),
        ("Content MathML".into(), &n.content_mathml),
        ("Strict Content MathML".into(), &strict),
        ("Unicode".into(), &n.unicode),
    ]
    .into_iter()
    .enumerate()
    {
        write!(codes,r#"<div class="snippet" data-format="{i}"><strong>{name}</strong><pre tabindex="0"><code>{}</code></pre></div>"#,escape(code)).unwrap();
    }
    format!(
        r#"<article id="example-{idx}">
<h3><small>{idx:02}</small>{title}</h3>
<div class="formula">{expr}</div>
<div class="answer"><span>{}</span><div>{answer}</div></div>
<details><summary>{more}</summary><p class="reading">{read}</p>{bindings}
<div class="tools"><select aria-label="Format"></select><button class="copy">{}</button></div>
<div class="snippets">{codes}</div></details>
</article>"#,
        label(UiLanguage::computed_answer),
        label(UiLanguage::copy)
    )
}

fn page() -> String {
    let mut menu = String::new();
    let mut cards = String::new();
    for (i, topic) in TOPICS.into_iter().enumerate() {
        let title = label(topic);
        write!(menu, r##"<a href="#topic-{i}">{title}</a>"##).unwrap();
        writeln!(
            cards,
            r#"<section id="topic-{i}"><h2>{title}</h2><div class="grid">"#
        )
        .unwrap();
        for j in i * 6..i * 6 + 6 {
            writeln!(cards, "{}", card(&samples::SAMPLES[j], j + 1)).unwrap();
        }
        writeln!(cards, "</div></section>").unwrap();
    }
    include_str!("gallery.html")
        .replace("\r\n", "\n")
        .replace("{{title}}", &label(UiLanguage::gallery_title))
        .replace("{{menu}}", &menu)
        .replace("{{cards}}", &cards)
        .replace("{{copied}}", &label(UiLanguage::copied))
        .replace("{{version}}", env!("CARGO_PKG_VERSION"))
}
fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Docs/examples.html");
    let html = page();
    if std::env::args().nth(1).as_deref() == Some("--check") {
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n")
                == html,
            "Regenerate Docs/examples.html with cargo run --example gallery"
        );
    } else {
        std::fs::write(&path, html).unwrap();
    }
    println!("{} formulas in {}", samples::SAMPLES.len(), path.display());
}
