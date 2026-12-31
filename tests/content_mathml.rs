//! Content expressions through the public interface, independent of the GUI.
//! Vocabulary inventory: https://www.w3.org/TR/MathML3/appendixa.html
use numera::*;
use std::collections::BTreeSet;

const NAMES: &str = "cn semantics ci csymbol bvar apply bind share cerror cbytes cs sep domainofapplication condition uplimit lowlimit degree momentabout logbase piecewise piece otherwise reln fn declare interval inverse ident domain codomain image ln log moment lambda compose quotient divide minus power rem root factorial abs conjugate arg real imaginary floor ceiling exp max min plus times gcd lcm and or xor not implies equivalent forall exists eq gt lt geq leq neq approx factorof tendsto int diff partialdiff divergence grad curl laplacian set list union intersect cartesianproduct in notin notsubset notprsubset setdiff subset prsubset card sum product limit sin cos tan sec csc cot sinh cosh tanh sech csch coth arcsin arccos arctan arccosh arccot arccoth arccsc arccsch arcsec arcsech arcsinh arctanh mean sdev variance median mode vector matrix matrixrow determinant transpose selector vectorproduct scalarproduct outerproduct integers reals rationals naturalnumbers complexes primes emptyset exponentiale imaginaryi notanumber true false pi eulergamma infinity";

fn examples() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    include_str!("fixtures/content.tsv")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (name, rest) = l.split_once('\t').unwrap();
            let (xml, value) = rest.split_once('\t').unwrap();
            (name, xml, value)
        })
}

fn result(
    input: &str,
    locale: Locale,
    form: Form,
    direction: Direction,
) -> Result<Box<Output>, Error> {
    let mut q = Request::new(input, locale, Kind::Expression);
    q.direction = direction;
    q.form = form;
    let Outcome::Complete(a) = convert(&q)? else {
        panic!("incomplete {input}")
    };
    Ok(a)
}
fn run(xml: &str, form: Form) -> Result<Box<Output>, Error> {
    result(xml, Locale::En, form, Direction::Render)
}
fn value(xml: &str) -> String {
    run(xml, Form::Evaluate)
        .unwrap_or_else(|e| panic!("{xml} {e:?}"))
        .value
}
fn strict(input: &str) -> String {
    let mut q = Request::new(input, Locale::En, Kind::Expression);
    q.form = Form::ContentMathml;
    q.context.insert("content_profile".into(), "strict".into());
    let Outcome::Complete(a) = convert(&q).unwrap_or_else(|e| panic!("{input} {e:?}")) else {
        unreachable!()
    };
    a.text
}

#[test]
fn named_constructs_recover_the_original_tree_and_reading_in_both_profiles() {
    let rows = include_str!("fixtures/content_named_calls.tsv")
        .lines()
        .skip(1)
        .map(|row| row.split_once('\t').unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(rows.len(), 53);
    for profile in ["standard", "strict"] {
        let mut count = 0;
        for &locale in Locale::ALL {
            for &(source, canonical) in &rows {
                let mut q = Request::new(source, locale, Kind::Expression);
                q.context.insert("content_profile".into(), profile.into());
                let Outcome::Complete(a) = convert(&q).unwrap() else {
                    panic!("{source}")
                };
                assert_eq!(a.value, canonical);
                let xml = &a.notation.as_ref().unwrap().content_mathml;
                let mut read = q.clone();
                read.direction = Direction::Parse;
                read.syntax = Some(Syntax::ContentMathml);
                read.input = a.text.clone().into();
                let Outcome::Complete(spoken) = convert(&read).unwrap() else {
                    panic!("{source}")
                };
                assert_eq!(spoken.ast, a.ast, "{locale:?} {source} → {}", a.text);
                assert_eq!(&spoken.text, xml);
                q.input = xml.clone().into();
                q.syntax = Some(Syntax::ContentMathml);
                for mode in [Mode::Source, Mode::Value] {
                    q.mode = mode;
                    let Outcome::Complete(b) =
                        convert(&q).unwrap_or_else(|e| panic!("{xml}: {e:?}"))
                    else {
                        panic!("{source}")
                    };
                    assert_eq!(b.ast, a.ast, "{locale:?} {source} → {xml}");
                    assert_eq!(b.value, canonical);
                    assert_eq!(b.text, a.text);
                    assert_eq!(b.notation, a.notation);
                }
                count += 1;
            }
        }
        assert_eq!(count, 159);
    }
}

#[test]
fn nested_calls_preserve_the_head_and_the_argument_types() {
    for input in [
        "selector(x;2)",
        "x_2",
        "x_{transpose(x)}",
        "matrixBuilder(rowBuilder(x_2;y_2))",
        "apply(f_2;grad(x_2))",
        "apply(f′;x_2)",
        "apply(sin;x)",
        "apply(∇;x)",
        r#"apply(operator("grad");x_2)"#,
        r#"apply(operator("plus");x_1;x_2)"#,
        r#"apply(csymbol("test";"transpose");x)"#,
        "f_2(x_1)",
        "f′(x_2)",
        "plus(x_1;y_2;z_3)",
        "minus(x_2)",
        "divide(x_2;3)",
        "factorial(x_2)",
        "determinant(A_2)",
        "vectorproduct(x_2;y_3)",
        "eq(x_2;y_3;z_4)",
        "selector(x;degree(2))",
        "apply(f_2;bvar(x);x)",
        "moment(x_2)",
        "moment(degree(1);x_2)",
        "moment(momentabout(0);x_2)",
        "moment(degree(1);momentabout(0);x_2)",
        "moment(x;degree(4))",
        "moment(degree(x;y);x)",
    ] {
        let a = run(input, Form::Words).unwrap();
        for xml in [a.notation.unwrap().content_mathml, strict(input)] {
            let b = run(&xml, Form::Words).unwrap_or_else(|e| panic!("{xml} {e:?}"));
            assert_eq!(a.ast, b.ast, "{input} → {xml}");
            assert_eq!(a.text, b.text, "{input} → {xml}");
        }
    }
}

#[test]
fn content_classes_distinguish_spellings_without_replacing_native_validation() {
    for (xml, expected) in [
        ("<apply><selector/><ci>x</ci><cn>2</cn></apply>", "x₂"),
        ("<apply><transpose/><ci>x</ci></apply>", "x^T"),
        (
            r#"<apply class="custom numera-call extra"><transpose/><ci>x</ci></apply>"#,
            "transpose(x)",
        ),
        (
            r#"<apply class="my-numera-call"><plus/><ci>x</ci><cn>2</cn></apply>"#,
            "x+2",
        ),
        (
            r#"<apply class="numera-call"><csymbol cd="unknown">transpose</csymbol><ci>x</ci></apply>"#,
            r#"apply(csymbol("unknown"; "transpose"); x)"#,
        ),
    ] {
        assert_eq!(run(xml, Form::Words).unwrap().value, expected, "{xml}");
    }
    for xml in [
        r#"<apply class="numera-call"><selector/><ci>x</ci></apply>"#,
        r#"<apply class="numera-call"><transpose/><ci>x</ci><ci>y</ci></apply>"#,
        r#"<apply class="numera-apply"><ci/></apply>"#,
        r#"<other class="numera-operator"/>"#,
    ] {
        assert!(run(xml, Form::Words).is_err(), "{xml}");
    }
    let edited = strict("moment(x)")
        .replace(">1</cn>", ">2</cn>")
        .replace(">0</cn>", ">3</cn>");
    assert_eq!(
        run(&edited, Form::Words).unwrap().value,
        "moment(degree(2); momentabout(3); x)"
    );
}

#[test]
fn local_functions_do_not_export_as_invalid_native_calls() {
    for input in [
        "floor(x,y)",
        "quotient(x)",
        "factorof(g(x))",
        "transpose(x,y)",
        "map(x)",
        "first(x,y)",
        "subset(x)",
        "selector(x)",
        "divide(x;y;z)",
        "image(x;y;z)",
        "grad(x_2;x_2^2)",
        "diff(x_2;y_3)",
        "int(bvar(x);x^2)",
        "not(x;y)",
        "identifier(x,y)",
        "cerror(x,y)",
    ] {
        let a = run(input, Form::Words).unwrap();
        let (name, _) = input.split_once('(').unwrap();
        for xml in [a.notation.unwrap().content_mathml, strict(input)] {
            assert!(xml.contains(&format!("<ci>{name}</ci>")), "{xml}");
            let b = run(&xml, Form::Words).unwrap_or_else(|e| panic!("{xml} {e:?}"));
            assert_eq!(a.ast, b.ast, "{input} → {xml}");
            assert_eq!(a.text, b.text, "{input} → {xml}");
        }
    }
    for (input, symbol) in [("floor(x)", "<floor/>"), ("quotient(x,y)", "<quotient/>")] {
        let xml = run(input, Form::ContentMathml).unwrap().text;
        assert!(xml.contains(symbol), "{xml}");
    }
    // Explicit native operators still have to obey the input grammar.
    assert!(run("<apply><floor/><ci>x</ci><ci>y</ci></apply>", Form::Words).is_err());
}

#[test]
fn entire_content_vocabulary_and_evaluation() {
    let mut seen = BTreeSet::new();
    let mut failures = vec![];
    for (name, xml, want) in examples() {
        let doc = roxmltree::Document::parse(xml).unwrap();
        for n in doc.descendants().filter(|n| n.is_element()) {
            seen.insert(n.tag_name().name().to_owned());
        }
        assert_eq!(
            Syntax::detect(Kind::Expression, xml),
            Syntax::ContentMathml,
            "{name}"
        );
        let a = run(xml, Form::ContentMathml).unwrap_or_else(|e| panic!("{name} {e:?}"));
        assert_eq!(
            a.text,
            format!(r#"<math xmlns="http://www.w3.org/1998/Math/MathML">{xml}</math>"#)
        );
        assert_eq!(a.ast, run(&a.text, Form::Words).unwrap().ast);
        match run(xml, Form::Evaluate) {
            Ok(o) if want == o.value => {}
            Err(_) if want == "—" => {}
            res => failures.push(format!(
                "{name}: expected {want}, got {:?}",
                res.map(|o| o.value)
            )),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    seen.remove("annotation");
    assert_eq!(seen, NAMES.split_whitespace().map(str::to_string).collect());
    assert_eq!(seen.len(), 150);
}

#[test]
fn operator_objects_use_the_language_dictionary() {
    let mut failures = vec![];
    let structural = "cn semantics ci csymbol bvar apply bind share cerror cbytes cs sep domainofapplication condition uplimit lowlimit degree momentabout logbase piecewise piece otherwise reln fn declare interval lambda set list vector matrix matrixrow";
    for tag in NAMES
        .split_whitespace()
        .filter(|name| !structural.split_whitespace().any(|s| s == *name))
    {
        let xml = format!("<{tag}/>");
        let canonical = strict(&xml);
        assert_eq!(
            run(&canonical, Form::Words).unwrap().ast,
            run(&xml, Form::Words).unwrap().ast,
            "{tag} {canonical}"
        );
        for &l in Locale::ALL {
            let a = result(&xml, l, Form::Words, Direction::Render).unwrap();
            let b = result(&a.text, l, Form::Words, Direction::Parse);
            if a.text.contains('"') || !matches!(&b,Ok(out) if out.ast==a.ast) {
                failures.push(format!(
                    "{tag} {l} {} -> {:?}",
                    a.text,
                    b.map(|out| out.value).map_err(|e| e.message)
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn content_spelling_follows_the_requested_mode() {
    let src = r#"<math><cn id="qty" type="real">003.20</cn></math>"#;
    for kind in [Kind::Expression, Kind::Decimal] {
        for syntax in [Syntax::Mathml, Syntax::ContentMathml] {
            let mut r = Request::new(src, Locale::En, kind);
            r.form = Form::ContentMathml;
            r.syntax = Some(syntax);
            for mode in [Mode::Source, Mode::Value] {
                r.mode = mode;
                let Outcome::Complete(a) = convert(&r).unwrap() else {
                    panic!()
                };
                assert_eq!(a.source, src);
                assert_eq!(a.text, a.notation.unwrap().content_mathml);
                assert!(a.rules.iter().any(|rule| rule == "math.content_mathml"));
                if mode == Mode::Source {
                    assert_eq!(a.text, src);
                } else {
                    assert!(a.text.contains(">3.2</cn>"), "{}", a.text);
                }
            }
        }
    }
}

#[test]
fn conversions_keep_structure_and_speech() {
    let mut failures = Vec::new();
    for (name, xml, _) in examples() {
        for lang in [Locale::Ru, Locale::En, Locale::Zh] {
            let a = result(xml, lang, Form::Words, Direction::Render)
                .unwrap_or_else(|e| panic!("{name} {lang} {e:?}"));
            let n = a.notation.unwrap();
            for (syntax, src) in [
                ("TeX", n.latex),
                ("Presentation", n.mathml),
                ("Unicode", n.unicode),
                ("Speech", a.text),
            ] {
                let spoken = syntax == "Speech";
                if lang != Locale::En && !spoken {
                    continue;
                }
                let back = result(
                    &src,
                    lang,
                    Form::Words,
                    if spoken {
                        Direction::Parse
                    } else {
                        Direction::Render
                    },
                );
                if let Ok(ref output) = back
                    && output.ast == a.ast
                {
                    // This time the semantic XML was synthesized without access
                    // to the original Content tree or any of its attributes.
                    let generated = &output.notation.as_ref().unwrap().content_mathml;
                    let restored = run(generated, Form::Words);
                    if !matches!(&restored, Ok(out) if out.ast == a.ast) {
                        failures.push(format!(
                            "{name} {lang} {syntax}: {generated} -> {:?}",
                            restored.map(|out| out.value).map_err(|e| e.message)
                        ));
                    }
                } else {
                    failures.push(format!(
                        "{name} {lang} {syntax}: {src} -> {:?}",
                        back.map(|o| o.value).map_err(|e| e.message)
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn inert_unicode_text_and_dictionary_metadata() {
    let mut failures = vec![];
    for xml in [
        r#"<cs>  &quot; &amp; # % \ _ { } − &lt;x&gt; 𝑥 ＋ ｘ ² ５  </cs>"#,
        "<cs>10 % # \n  {2} \t $ − π ² ﹢</cs>",
        r#"<cs>\newcommand{\pi}{5} 50% \input{data}</cs>"#,
        r#"<ci>v &quot; &amp; 𝑥</ci>"#,
        r#"<csymbol cd="my.cd" cdbase="urn:local" definitionURL="https://example.test/a?b=1&amp;c=2">a + b</csymbol>"#,
        r#"<csymbol cd="my.cd" definitionURL="path#test">scale</csymbol>"#,
        r#"<cn type="my.coeff" base="12">4<sep/>a</cn>"#,
        r#"<csymbol cd="my.cd" cdbase="omdoc:private">δ</csymbol>"#,
        r#"<ci>v<mglyph alt="2"/></ci>"#,
        r#"<ci>x<msub><mi>v</mi><mn>2</mn></msub></ci>"#,
        r#"<csymbol cd="my.cd">action<msub><mi>a</mi><mn>2</mn></msub></csymbol>"#,
        r#"<csymbol cd="my.cd"><mi>x</mi></csymbol>"#,
        r#"<csymbol cd="my.cd">文<mglyph alt="字"/></csymbol>"#,
        "<matrixrow/>",
        "<ci>x_1</ci>",
        "<ci>x_i</ci>",
        "<apply><diff/><bvar><ci>x_i</ci></bvar><ci>x_i</ci></apply>",
        "<apply><int/><bvar><ci>x_1</ci></bvar><ci>x_1</ci></apply>",
        "<apply><divide/><ci>dx</ci><ci>dy</ci></apply>",
        "<apply><divide/><ci>d</ci><ci>dx</ci></apply>",
        "<apply><scalarproduct/><ci>a</ci><ci>b</ci></apply>",
        "<apply><vectorproduct/><ci>a</ci><ci>b</ci></apply>",
        "<apply><times/><ci>a</ci><ci>b</ci></apply>",
        "<apply><times/><cn>2</cn><vector><cn>1</cn><cn>2</cn></vector></apply>",
        "<matrix><matrixrow/><matrixrow/></matrix>",
        r#"<set type="multiset"/>"#,
        r#"<list order="numeric"/>"#,
        r#"<apply><csymbol cd="linalg2">matrixrow</csymbol></apply>"#,
    ] {
        for &lang in Locale::ALL {
            let a = match result(xml, lang, Form::Words, Direction::Render) {
                Ok(a) => a,
                Err(e) => {
                    failures.push(format!("{xml} {lang} {}", e.message));
                    continue;
                }
            };
            let n = a.notation.unwrap();
            for (syntax, src) in [
                (Some(Syntax::Latex), n.latex),
                (Some(Syntax::Mathml), n.mathml),
                (Some(Syntax::Unicode), n.unicode),
                (Some(Syntax::ContentMathml), strict(xml)),
                (None, a.text),
            ] {
                let mut req = Request::new(&src[..], lang, Kind::Expression);
                req.syntax = syntax;
                if syntax == Some(Syntax::Unicode) {
                    let automatic = result(&src, lang, Form::Words, Direction::Render);
                    if !matches!(&automatic,Ok(out) if out.ast==a.ast) {
                        failures.push(format!(
                            "auto {lang} {src} => {:?}",
                            automatic.map(|a| a.value).map_err(|e| e.message)
                        ));
                    }
                }
                if syntax.is_none() {
                    req.direction = Direction::Parse;
                }
                let back = convert(&req);
                if let Ok(Outcome::Complete(ref out)) = back
                    && out.ast == a.ast
                {
                    let exported = &out.notation.as_ref().unwrap().content_mathml;
                    if !matches!(run(exported,Form::Words), Ok(ref other) if other.ast == a.ast) {
                        failures.push(format!("{xml} => {exported}"));
                    }
                } else {
                    failures.push(format!(
                        "{lang} {syntax:?} {src:?} => {:?}",
                        back.map(|x| match x {
                            Outcome::Complete(o) => o.value,
                            _ => String::new(),
                        })
                        .map_err(|e| e.message)
                    ));
                }
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn content_markers_qualifiers_and_dictionaries() {
    for (xml, want) in [
        (
            r#"<math xmlns="http://www.w3.org/1998/Math/MathML"><apply><csymbol cd="arith1">plus</csymbol><cn type="integer">1</cn><cn type="rational">1<sep/>2</cn></apply></math>"#,
            "3/2",
        ),
        (
            r#"<m:math xmlns:m="http://www.w3.org/1998/Math/MathML"><m:apply><m:times/><m:cn>3</m:cn><m:cn>4</m:cn></m:apply></m:math>"#,
            "12",
        ),
        (
            r#"<math><semantics><mi>f</mi><annotation-xml encoding="MathML-Content"><apply><plus/><cn>3</cn><cn>5</cn></apply></annotation-xml></semantics></math>"#,
            "8",
        ),
        (
            r#"<apply><csymbol cd="nums1">based_integer</csymbol><cn>16</cn><cs>FF</cs></apply>"#,
            "255",
        ),
        (
            r#"<apply><csymbol cd="calculus1">defint</csymbol><apply><csymbol cd="interval1">interval_cc</csymbol><cn>0</cn><cn>1</cn></apply><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>x</ci></bvar><ci>x</ci></bind></apply>"#,
            "1/2",
        ),
        (
            r#"<apply><csymbol cd="arith1">sum</csymbol><apply><csymbol cd="interval1">integer_interval</csymbol><cn>1</cn><cn>10</cn></apply><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>i</ci></bvar><ci>i</ci></bind></apply>"#,
            "55",
        ),
        (
            r#"<apply><csymbol cd="calculus1">nthdiff</csymbol><cn>2</cn><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>x</ci></bvar><apply><csymbol cd="arith1">power</csymbol><ci>x</ci><cn>2</cn></apply></bind></apply>"#,
            "2",
        ),
        (
            r#"<apply><partialdiff/><list><cn>1</cn><cn>2</cn></list><lambda><bvar><ci>x</ci></bvar><bvar><ci>y</ci></bvar><apply><times/><ci>x</ci><ci>y</ci></apply></lambda></apply>"#,
            "1",
        ),
        (
            r#"<apply><in/><cn>3</cn><interval closure="closed-open"><cn>1</cn><cn>3</cn></interval></apply>"#,
            "false",
        ),
        (
            r#"<apply><in/><cn>3</cn><interval closure="open-closed"><cn>1</cn><cn>3</cn></interval></apply>"#,
            "true",
        ),
        (
            r#"<apply><in/><cn>1</cn><interval closure="open"><cn>1</cn><cn>3</cn></interval></apply>"#,
            "false",
        ),
        (
            r#"<set><bvar><ci>j</ci></bvar><condition><apply><in/><ci>j</ci><set><cn>1</cn><cn>2</cn></set></apply></condition><apply><times/><cn>3</cn><ci>j</ci></apply></set>"#,
            "{3, 6}",
        ),
        (
            r#"<apply><max/><bvar><ci>x</ci></bvar><domainofapplication><set><cn>1</cn><cn>3</cn></set></domainofapplication><apply><minus/><ci>x</ci></apply></apply>"#,
            "-1",
        ),
        (
            r#"<apply><int/><bvar><ci>x</ci></bvar><interval><cn>0</cn><cn>1</cn></interval><ci>x</ci></apply>"#,
            "1/2",
        ),
        (r#"<cn type="e-notation">2.25<sep/>-2</cn>"#, "9/400"),
        (r#"<cn type="integer" base="16">-ff</cn>"#, "-255"),
        (r#"<cn type="real" base="2">11.01</cn>"#, "13/4"),
        (r##"<cn>1<mglyph alt="2" src="#two"/>3</cn>"##, "123"),
        (
            r#"<cn type="rational"><mo>−</mo><mn>2</mn><sep/><mn>4</mn></cn>"#,
            "-1/2",
        ),
        (
            "<apply><determinant/><matrix><vector><cn>1</cn><cn>2</cn></vector><vector><cn>3</cn><cn>4</cn></vector></matrix></apply>",
            "-2",
        ),
        (r#"<cn type="hexdouble">3ff8000000000000</cn>"#, "1.5"),
        (r#"<cn type="double">1.2e2</cn>"#, "120"),
        (
            r#"<math><semantics><mn>9</mn><annotation-xml encoding="MathML-Content"><math><cn>9</cn></math></annotation-xml></semantics></math>"#,
            "9",
        ),
        (r#"<cn type="complex-polar">2<sep/>0</cn>"#, "2"),
    ] {
        assert_eq!(value(xml), want, "{xml}");
        let canonical = strict(xml);
        assert_eq!(value(&canonical), want, "{xml} {canonical}");
    }
}

#[test]
fn strict_functional_rewrites() {
    for (xml, want) in [
        (
            r#"<apply><csymbol cd="fns2">apply_to_list</csymbol><csymbol cd="arith1">plus</csymbol><apply><csymbol cd="list1">list</csymbol><cn>2</cn><cn>4</cn><cn>5</cn></apply></apply>"#,
            "11",
        ),
        (
            r#"<apply><csymbol cd="fns2">predicate_on_list</csymbol><csymbol cd="relation1">lt</csymbol><list><cn>1</cn><cn>3</cn><cn>2</cn></list></apply>"#,
            "false",
        ),
        (
            r#"<apply><apply><csymbol cd="calculus1">diff</csymbol><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>x</ci></bvar><apply><csymbol cd="arith1">power</csymbol><ci>x</ci><cn>3</cn></apply></bind></apply><cn>2</cn></apply>"#,
            "12",
        ),
        (
            r#"<apply><apply><csymbol cd="calculus1">partialdiffdegree</csymbol><apply><csymbol cd="list1">list</csymbol><cn>1</cn><cn>0</cn></apply><cn>1</cn><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>x</ci></bvar><bvar><ci>y</ci></bvar><apply><csymbol cd="arith1">times</csymbol><ci>x</ci><ci>y</ci></apply></bind></apply><cn>2</cn><cn>5</cn></apply>"#,
            "5",
        ),
        (
            r#"<apply><csymbol cd="calculus1">defint</csymbol><apply><csymbol cd="interval1">oriented_interval</csymbol><cn>1</cn><cn>0</cn></apply><lambda><bvar><ci>x</ci></bvar><ci>x</ci></lambda></apply>"#,
            "-1/2",
        ),
        (
            r#"<apply><csymbol cd="s_data1">moment</csymbol><cn>2</cn><cn>2</cn><list><cn>1</cn><cn>3</cn></list></apply>"#,
            "1",
        ),
        (
            r#"<apply><csymbol cd="limit1">limit</csymbol><cn>0</cn><csymbol cd="limit1">null</csymbol><bind><csymbol cd="fns1">lambda</csymbol><bvar><ci>x</ci></bvar><apply><csymbol cd="transc1">cos</csymbol><ci>x</ci></apply></bind></apply>"#,
            "1",
        ),
    ] {
        let a = run(xml, Form::Evaluate).unwrap_or_else(|e| panic!("{xml} {e:?}"));
        assert_eq!(a.value, want, "{xml}");
        assert_eq!(value(&strict(xml)), want, "{xml}");
        let n = a.notation.unwrap();
        for src in [&n.latex, &n.unicode, &n.mathml] {
            let b = run(src, Form::Evaluate).unwrap_or_else(|e| panic!("{src} {e:?}"));
            assert_eq!(b.value, want, "{src}");
            assert_eq!(value(&b.notation.unwrap().content_mathml), want)
        }
    }
}

#[test]
fn finite_bindings_functions_and_explicit_symbol_definitions() {
    let restricted = r#"<lambda><bvar><ci>x</ci></bvar><domainofapplication><reals/></domainofapplication><condition><apply><gt/><ci>x</ci><cn>0</cn></apply></condition><apply><power/><ci>x</ci><cn>2</cn></apply></lambda>"#;
    assert_eq!(
        value(&format!("<apply>{restricted}<cn>3</cn></apply>")),
        "9"
    );
    assert!(
        run(
            &format!("<apply>{restricted}<cn>-3</cn></apply>"),
            Form::Evaluate
        )
        .is_err()
    );
    let condition = "<condition><apply><and/><apply><in/><ci>x</ci><set><cn>1</cn><cn>2</cn><cn>3</cn></set></apply><apply><gt/><ci>x</ci><cn>1</cn></apply></apply></condition>";
    assert_eq!(
        value(&format!(
            "<apply><sum/><bvar><ci>x</ci></bvar>{condition}<ci>x</ci></apply>"
        )),
        "5"
    );
    let source = r#"<apply><csymbol cd="my-functions">scale</csymbol><cn>6</cn></apply>"#;
    let mut q = Request::new(source, Locale::En, Kind::Expression);
    q.form = Form::Evaluate;
    assert!(convert(&q).is_err());
    q.context.insert("bindings".into(), "scale(t)=t*7".into());
    assert!(matches!(convert(&q),Ok(Outcome::Complete(o)) if o.value=="42"));
    assert!(run(source, Form::Evaluate).is_err());
    assert_eq!(
        value(
            r#"<apply><csymbol cd="set1">map</csymbol><lambda><bvar><ci>n</ci></bvar><apply><power/><ci>n</ci><cn>2</cn></apply></lambda><set><cn>1</cn><cn>3</cn></set></apply>"#
        ),
        "{1, 9}"
    );
}

#[test]
fn inert_extensions_and_invalid_structures() {
    let unknown =
        r#"<math><apply><csymbol cd="local">plus</csymbol><cn>2</cn><cn>5</cn></apply></math>"#;
    assert_eq!(run(unknown, Form::ContentMathml).unwrap().text, unknown);
    assert!(run(unknown, Form::Evaluate).is_err());
    let bare = "<apply><int/><ci>x</ci></apply>";
    assert!(run(bare, Form::Unicode).unwrap().text.starts_with('∫'));
    for xml in [
        "<math><apply/></math>",
        "<cn/>",
        "<sep/>",
        "<bvar><ci>x</ci></bvar>",
        "<degree><cn>3</cn></degree>",
        "<matrix><matrixrow/><matrixrow><cn>1</cn></matrixrow></matrix>",
        "<cn>2<sep/>3</cn>",
        "<cn type=\"integer\">3.5</cn>",
        "<apply><divide/><cn>1</cn></apply>",
        "<ci/>",
        "<csymbol/>",
        "<cn base=\"2\">2</cn>",
        "<cn type=\"other\" base=\"100\">a</cn>",
        "<cbytes>AB==</cbytes>",
        "<cbytes>ABJ=</cbytes>",
        "<ci><mglyph/></ci>",
        "<ci><mglyph src=\"https://example.test/a\" alt=\"x\"/></ci>",
        "<semantics><ci>x</ci><cn>4</cn></semantics>",
        "<apply><int/><bvar/><ci>x</ci></apply>",
        "<apply><int/><bvar><ci>x</ci></bvar><lowlimit><cn>2</cn></lowlimit><ci>x</ci></apply>",
        "<apply><plus/><cn>1</cn><degree><cn>2</cn></degree></apply>",
        "<piecewise><piece><true/></piece></piecewise>",
        "<apply><plus/><cn id=\"a\">1</cn><cn id=\"a\">2</cn></apply>",
        "<share src=\"#missing\"/>",
        r##"<apply><plus/><cn id="x">1</cn><share src="#x" href="#x"/></apply>"##,
        r##"<semantics><ci>x</ci><annotation-xml encoding="MathML-Content"><share id="a" src="#a"/></annotation-xml></semantics>"##,
        r##"<apply><plus/><share id="a" src="#b"/><share id="b" src="#a"/></apply>"##,
        "<apply id=\"a\"><plus/><share src=\"#a\"/><cn>1</cn></apply>",
        "<share src=\"https://example.org/a\"/>",
        "<math xmlns=\"foreign\"><ci>x</ci></math>",
        "<cn onclick=\"x\">1</cn>",
        "<cn><?pi x?>1</cn>",
        "<!DOCTYPE math [<!ENTITY x '42'>]><math><cn>&x;</cn></math>",
        "<csymbol definitionURL=\"javascript:x\">p</csymbol>",
        "<cbytes>***</cbytes>",
        "<cerror><cn>1</cn></cerror>",
    ] {
        assert!(run(xml, Form::Words).is_err(), "{xml}")
    }
}

#[test]
fn named_references_are_data_in_both_dialects() {
    let input = "<math><apply><plus/><ci>&alpha;</ci><cn>2</cn></apply></math>";
    assert_eq!(
        Syntax::detect(Kind::Expression, input),
        Syntax::ContentMathml
    );
    let a = run(input, Form::ContentMathml).unwrap();
    assert_eq!(a.source, input);
    assert_eq!(a.text, input.replace("&alpha;", "&#x3B1;"));
    assert_eq!(run(input, Form::Latex).unwrap().text, r"\alpha+2");
    let escaped =
        r#"<cs>&lt;&amp;alpha;&gt; &NotEqualTilde; <![CDATA[&alpha;]]><!-- &alpha; --></cs>"#;
    let a = run(escaped, Form::ContentMathml).unwrap();
    assert!(a.text.contains("<![CDATA[&alpha;]]><!-- &alpha; -->"));
    assert!(matches!(a.ast,Some(Expr::Text{text}) if text=="<&alpha;> ≂\u{338} &alpha;"));
    for xml in [
        "<cs>&unknown;</cs>",
        "<cs>&missing</cs>",
        "<ci>&alpha</ci>",
        "<!DOCTYPE math [<!ENTITY alpha 'X'>]><math><ci>&alpha;</ci></math>",
    ] {
        assert!(run(xml, Form::Words).is_err(), "{xml}");
    }
}

#[test]
fn shared_expressions_are_acyclic_and_bounded() {
    let forward =
        r##"<apply><times/><share src="#x"/><cn xml:id="x">4</cn><share src="#x"/></apply>"##;
    assert_eq!(value(forward), "64");
    let mut xml = String::from(r#"<list><cn id="x0">1</cn>"#);
    for i in 1..25 {
        let last = i - 1;
        xml.push_str(&format!(
            r##"<apply id="x{i}"><plus/><share src="#x{last}"/><share src="#x{last}"/></apply>"##
        ));
    }
    xml.push_str("</list>");
    assert_eq!(
        run(&xml, Form::Words).unwrap_err().code,
        ErrorCode::LimitExceeded
    );
}
