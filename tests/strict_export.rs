//! Exercise the public strict export profile independently of the importer.
//! Grammar inventory https://www.w3.org/TR/MathML3/appendixa.html
use numera::*;
#[path = "../src/gui/samples.rs"]
mod samples;

fn valid(xml: &str) {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let root = doc.root_element();
    assert_eq!(root.tag_name().name(), "math");
    for n in doc.descendants().filter(|n| n.is_element()) {
        let c = n
            .children()
            .filter(|n| n.is_element())
            .map(|n| n.tag_name().name())
            .collect::<Vec<_>>();
        let name = n.tag_name().name();
        assert_eq!(
            n.tag_name().namespace(),
            Some("http://www.w3.org/1998/Math/MathML")
        );
        let ok = match name {
            "math" => n == root && c.len() == 1,
            "cn" => {
                matches!(
                    n.attribute("type"),
                    Some("real" | "integer" | "double" | "hexdouble")
                ) && c.is_empty()
                    && n.attribute("base").is_none()
            }
            "ci" | "cs" | "cbytes" => c.is_empty(),
            "csymbol" => {
                n.attribute("cd").is_some_and(|s| !s.is_empty())
                    && n.text().is_some_and(|s| {
                        s.starts_with(|c: char| c.is_alphabetic() || c == '_')
                            && !s.contains(char::is_whitespace)
                    })
                    && c.is_empty()
            }
            "semantics" => c.len() == 1,
            "bvar" => {
                matches!(c.as_slice(), ["ci" | "semantics"])
                    && n.parent_element().unwrap().tag_name().name() == "bind"
            }
            "bind" => c.len() >= 2 && c[1..c.len() - 1].iter().all(|&x| x == "bvar"),
            "apply" => !c.is_empty(),
            "cerror" => c.first() == Some(&"csymbol"),
            _ => false,
        };
        assert!(ok, "{name} in {xml}");
    }
}
fn strict(input: &str, kind: Kind, form: Form) -> Request {
    let mut q = Request::new(input, Locale::En, kind);
    q.form = form;
    q.context.insert("content_profile".into(), "strict".into());
    q
}
fn done(q: &Request) -> Box<Output> {
    match convert(q) {
        Ok(Outcome::Complete(a)) => a,
        other => panic!("{:?} -> {other:?}", q.input),
    }
}
#[test]
fn reference_values_survive_strict_export() {
    let mut failures = vec![];
    for line in include_str!("fixtures/content.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        let mut cols = line.split('\t');
        let (name, input, want) = (
            cols.next().unwrap(),
            cols.next().unwrap(),
            cols.next().unwrap(),
        );
        let a = done(&strict(input, Kind::Expression, Form::ContentMathml));
        valid(&a.text);
        assert!(a.rules.iter().any(|r| r == "math.strict_content_mathml"));
        assert_eq!(a.text, a.notation.unwrap().content_mathml);
        let b = done(&strict(&a.text, Kind::Expression, Form::ContentMathml));
        assert_eq!(a.ast, b.ast, "{name} strict semantic tree {}", a.text);
        assert_eq!(b.text, a.text, "{name} strict output should be stable");
        if want == "—" {
            continue;
        }
        let mut back = strict(&a.text, Kind::Expression, Form::Evaluate);
        back.syntax = Some(Syntax::ContentMathml);
        match convert(&back) {
            Ok(Outcome::Complete(out)) if out.value == want => {
                if let Some(e) = out.evaluation {
                    valid(&e.notation.content_mathml);
                }
            }
            result => failures.push(format!(
                "{name} expected {want} from {} got {:?}",
                a.text,
                result.map(|o| if let Outcome::Complete(a) = o {
                    a.value
                } else {
                    String::new()
                })
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn gallery_preserves_results_and_bindings() {
    for s in samples::SAMPLES {
        let mut q = strict(s.source, Kind::Expression, Form::Evaluate);
        q.syntax = Some(s.syntax());
        if !s.bindings.is_empty() {
            q.context.insert("bindings".into(), s.bindings.into());
        }
        let answer = done(&q);
        let xml = answer.notation.unwrap().content_mathml;
        valid(&xml);
        q.input = xml.clone().into();
        q.syntax = Some(Syntax::ContentMathml);
        let b = done(&q);
        assert_eq!(
            answer.value,
            b.value,
            "{} {xml}",
            (s.title)(UiLanguage::EnUs)
        );
        assert_eq!(b.notation.unwrap().content_mathml, xml, "{}", s.source);
    }
}
#[test]
fn strict_typed_literals() {
    for line in include_str!("fixtures/notation.tsv").lines().skip(1) {
        let mut columns = line.split('\t');
        let kind = columns.next().unwrap().parse().unwrap();
        let data = columns.next().unwrap();
        let a = done(&strict(data, kind, Form::ContentMathml));
        valid(&a.text);
        let mut q = strict(&a.text, kind, Form::ContentMathml);
        q.syntax = Some(Syntax::ContentMathml);
        let b = done(&q);
        assert_eq!(a.value, b.value, "{}", a.text);
        assert_eq!(a.text, b.text);
    }
}
#[test]
fn nested_grouping_uses_a_content_expression() {
    for src in [
        r"\boxed{(1+2)}^2",
        r"\frac{\boxed{x}}{2}",
        r"\sqrt{((2+3))}",
    ] {
        let mut q = strict(src, Kind::Expression, Form::ContentMathml);
        for profile in ["standard", "strict"] {
            q.context.insert("content_profile".into(), profile.into());
            let a = done(&q);
            assert!(!a.text.contains("<semantics"), "{}", a.text);
            assert!(a.text.contains(">identity</csymbol>"), "{}", a.text);
            let b = done(&strict(&a.text, Kind::Expression, Form::ContentMathml));
            assert_eq!(a.ast, b.ast, "{src} {}", a.text);
        }
    }
}

#[test]
fn finite_comprehensions_and_restricted_functions_use_dictionary_operators() {
    let variable = "<bvar><ci>x</ci></bvar>";
    let domain = "<domainofapplication><list><cn>1</cn><cn>2</cn><cn>2</cn><cn>3</cn></list></domainofapplication>";
    let filter = "<condition><apply><gt/><ci>x</ci><cn>1</cn></apply></condition>";
    let square = "<apply><power/><ci>x</ci><cn>2</cn></apply>";
    let restricted = format!(
        "<lambda>{variable}<domainofapplication><reals/></domainofapplication>{filter}{square}</lambda>"
    );
    for (input, symbol, expected) in [
        (
            format!("<set>{variable}{domain}{filter}{square}</set>"),
            "map",
            "{4, 9}",
        ),
        (
            format!("<list>{variable}{domain}{filter}{square}</list>"),
            "map",
            "(4, 4, 9)",
        ),
        (
            format!(
                "<list>{variable}<lowlimit><cn>1</cn></lowlimit><uplimit><cn>3</cn></uplimit>{square}</list>"
            ),
            "integer_interval",
            "(1, 4, 9)",
        ),
        (
            format!("<apply><max/>{variable}{domain}{filter}{square}</apply>"),
            "max",
            "9",
        ),
        (
            format!("<apply>{restricted}<cn>3</cn></apply>"),
            "restriction",
            "9",
        ),
        (
            format!(
                "<apply><sum/>{variable}<condition><apply><and/><apply><in/><ci>x</ci><set><cn>1</cn><cn>2</cn><cn>3</cn></set></apply><apply><gt/><ci>x</ci><cn>1</cn></apply></apply></condition>{square}</apply>"
            ),
            "suchthat",
            "13",
        ),
    ] {
        let a = done(&strict(&input, Kind::Expression, Form::Evaluate));
        let xml = a.notation.unwrap().content_mathml;
        valid(&xml);
        assert!(xml.contains(&format!(">{symbol}</csymbol>")), "{xml}");
        assert_eq!(a.value, expected, "{input}");
        let b = done(&strict(&xml, Kind::Expression, Form::Evaluate));
        assert_eq!(b.value, expected, "{xml}");
        assert_eq!(b.notation.unwrap().content_mathml, xml);
    }
    let invalid = format!("<apply>{restricted}<cn>0</cn></apply>");
    let xml = done(&strict(&invalid, Kind::Expression, Form::ContentMathml)).text;
    for input in [&invalid, &xml] {
        assert!(
            convert(&strict(input, Kind::Expression, Form::Evaluate)).is_err(),
            "{input}"
        );
    }
}

#[test]
fn named_functions_and_multiple_coordinates() {
    let bounds =
        r#"<apply><csymbol cd="interval1">oriented_interval</csymbol><cn>0</cn><cn>1</cn></apply>"#;
    let indices =
        r#"<apply><csymbol cd="interval1">integer_interval</csymbol><cn>1</cn><cn>3</cn></apply>"#;
    for (input,bindings,want) in [
        (format!(r#"<apply><csymbol cd="calculus1">defint</csymbol>{bounds}<ci>f</ci></apply>"#),"f(t)=t^2","1/3"),
        (format!(r#"<apply><csymbol cd="arith1">sum</csymbol>{indices}<ci>f</ci></apply>"#),"f(n)=n^2","14"),
        (format!(r#"<apply><csymbol cd="arith1">product</csymbol>{indices}<ci>f</ci></apply>"#),"f(n)=n+1","24"),
        (r#"<apply><csymbol cd="limit1">limit</csymbol><cn>0</cn><csymbol cd="limit1">both_sides</csymbol><csymbol cd="transc1">cos</csymbol></apply>"#.to_string(),"","1"),
        ("∂³/∂x∂y∂x{x²*y}".to_string(),"","2"),
        ("∬₀¹ x*y dx dy".to_string(),"","1/4"),
        ("∭₀¹ x*y*z dx dy dz".to_string(),"","1/8"),
    ] {
        let mut q=strict(&input,Kind::Expression,Form::Evaluate);
        if !bindings.is_empty(){q.context.insert("bindings".into(),bindings.into());}
        let a=done(&q);
        let xml=a.notation.unwrap().content_mathml;
        valid(&xml);
        assert_eq!(a.value,want,"{input}");
        assert!(!xml.contains("cd=\"numera\""),"{xml}");
        if input.starts_with('∂') {assert_eq!(xml.matches("<bvar>").count(),2);}
        q.input=xml.clone().into();
        let b=done(&q);
        assert_eq!(a.ast,b.ast,"{xml}");
        assert_eq!(b.value,want,"{xml}");
    }
}

#[test]
fn explicit_profile_applies_in_both_directions() {
    for &locale in Locale::ALL {
        let mut q = strict(r"\int_0^1\sq{x}\,dx", Kind::Expression, Form::Words);
        q.context
            .insert("macros".into(), r"\newcommand{\sq}[1]{{#1}^2}".into());
        q.syntax = Some(Syntax::Latex);
        q.locale = locale;
        let a = done(&q);
        let xml = a.notation.unwrap().content_mathml;
        valid(&xml);
        for key in ["defint", "lambda", "oriented_interval", "power"] {
            assert!(xml.contains(&format!(">{key}</csymbol>")), "{xml}");
        }
        q.direction = Direction::Parse;
        q.input = a.text.into();
        q.syntax = Some(Syntax::ContentMathml);
        assert_eq!(done(&q).text, xml);
        q.context.insert("content_profile".into(), "invalid".into());
        assert!(convert(&q).is_err());
    }
}
