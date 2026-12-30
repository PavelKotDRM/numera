use numera::*;

fn convert_math(xml: &str, form: Form) -> Box<Output> {
    let mut r = Request::new(format!("<math>{xml}</math>"), Locale::En, Kind::Expression);
    r.form = form;
    let Outcome::Complete(a) = convert(&r).unwrap_or_else(|e| panic!("{xml}: {e:?}")) else {
        unreachable!()
    };
    a
}

fn check(items: &[(&str, &str)]) {
    for &(xml, expected) in items {
        let a = convert_math(xml, Form::Evaluate);
        assert_eq!(a.value, expected, "{xml}");
        let n = a.notation.unwrap();
        for src in [&n.mathml, &n.unicode, &n.latex] {
            let mut r = Request::new(src.as_str(), Locale::En, Kind::Expression);
            r.form = Form::Evaluate;
            let Outcome::Complete(b) =
                convert(&r).unwrap_or_else(|e| panic!("{xml} as {src}: {e:?}"))
            else {
                unreachable!()
            };
            assert_eq!(a.ast, b.ast, "{xml} as {src}");
            assert_eq!(b.value, expected, "{xml} as {src}");
        }
    }
}

#[test]
fn presentation_operators() {
    check(&[
        ("<mi>π</mi><mi>π</mi><mo>&gt;</mo><mn>0</mn>", "true"),
        (
            r#"<mn>3</mn><mo>∈</mo><mi mathvariant="double-struck">R</mi>"#,
            "true",
        ),
        (
            "<msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><mrow><msup><mi>x</mi><mn>2</mn></msup><mo>⁢</mo><mi mathvariant=\"normal\">d</mi><mo>⁢</mo><mi>x</mi></mrow>",
            "1/3",
        ),
        (
            "<msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><mrow><mi>x</mi><mrow><mo>ⅆ</mo><mi>x</mi></mrow></mrow>",
            "1/2",
        ),
        (
            "<msubsup><mo>∫</mo><mn>0</mn><mn>1</mn></msubsup><msup><mi>x</mi><mn>2</mn></msup><mi>d</mi><mi>x</mi>",
            "1/3",
        ),
        (
            "<munderover><mo>∑</mo><mrow><mi>i</mi><mo>=</mo><mn>1</mn></mrow><mn>4</mn></munderover><mi>i</mi>",
            "10",
        ),
        (
            "<munder><mi>lim</mi><mrow><mi>x</mi><mo>→</mo><mn>0</mn></mrow></munder><mfrac><mrow><mi>sin</mi><mo>&#x2061;</mo><mi>x</mi></mrow><mi>x</mi></mfrac>",
            "1",
        ),
        (
            "<mfrac><mi>d</mi><mrow><mi>d</mi><mi>x</mi></mrow></mfrac><msup><mi>x</mi><mn>3</mn></msup>",
            "3*x^2",
        ),
        (
            "<mfrac><mrow><mo>∂</mo><msup><mi>x</mi><mn>2</mn></msup></mrow><mrow><mo>∂</mo><mi>x</mi></mrow></mfrac>",
            "2*x",
        ),
        (
            "<mfenced open=\"|\" close=\"|\"><mtable><mtr><mtd><mn>1</mn></mtd><mtd><mn>2</mn></mtd></mtr><mtr><mtd><mn>3</mn></mtd><mtd><mn>4</mn></mtd></mtr></mtable></mfenced>",
            "-2",
        ),
        (
            "<mo>(</mo><mfrac linethickness=\"0\"><mn>5</mn><mn>2</mn></mfrac><mo>)</mo>",
            "10",
        ),
        (
            "<mn>3</mn><mo>∈</mo><mo>{</mo><mn>2</mn><mo>,</mo><mn>3</mn><mo>}</mo>",
            "true",
        ),
        (
            "<mo>∇</mo><mrow><msup><mi>x</mi><mn>2</mn></msup><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></mrow>",
            "⟨2*x, 2*y⟩",
        ),
        ("<mn>5</mn><mo>!</mo>", "120"),
    ]);
}

#[test]
fn content_operators() {
    check(&[
        (
            "<apply><int/><bvar><ci>x</ci></bvar><lowlimit><cn>0</cn></lowlimit><uplimit><cn>1</cn></uplimit><apply><power/><ci>x</ci><cn>2</cn></apply></apply>",
            "1/3",
        ),
        (
            "<apply><diff/><bvar><ci>x</ci><degree><cn>2</cn></degree></bvar><apply><power/><ci>x</ci><cn>3</cn></apply></apply>",
            "6*x",
        ),
        (
            "<apply><partialdiff/><bvar><ci>x</ci></bvar><bvar><ci>y</ci></bvar><apply><times/><ci>x</ci><ci>y</ci></apply></apply>",
            "1",
        ),
        (
            "<apply><limit/><bvar><ci>x</ci></bvar><lowlimit><cn>0</cn></lowlimit><apply><divide/><apply><sin/><ci>x</ci></apply><ci>x</ci></apply></apply>",
            "1",
        ),
        (
            "<apply><sum/><bvar><ci>i</ci></bvar><lowlimit><cn>1</cn></lowlimit><uplimit><cn>10</cn></uplimit><ci>i</ci></apply>",
            "55",
        ),
        (
            "<apply><product/><bvar><ci>i</ci></bvar><lowlimit><cn>1</cn></lowlimit><uplimit><cn>4</cn></uplimit><ci>i</ci></apply>",
            "24",
        ),
        ("<apply><factorial/><cn>5</cn></apply>", "120"),
        (
            "<apply><csymbol cd=\"combinat1\">binomial</csymbol><cn>7</cn><cn>2</cn></apply>",
            "21",
        ),
        (
            "<apply><determinant/><matrix><matrixrow><cn>1</cn><cn>2</cn></matrixrow><matrixrow><cn>3</cn><cn>4</cn></matrixrow></matrix></apply>",
            "-2",
        ),
        (
            "<apply><in/><cn>2</cn><set><cn>1</cn><cn>2</cn></set></apply>",
            "true",
        ),
        (
            "<apply><forall/><bvar><ci>x</ci></bvar><domainofapplication><reals/></domainofapplication><apply><geq/><apply><power/><ci>x</ci><cn>2</cn></apply><cn>0</cn></apply></apply>",
            "true",
        ),
        (
            "<apply><grad/><apply><power/><ci>x</ci><cn>2</cn></apply></apply>",
            "⟨2*x⟩",
        ),
        (
            "<apply><scalarproduct/><vector><cn>1</cn><cn>2</cn></vector><vector><cn>3</cn><cn>4</cn></vector></apply>",
            "11",
        ),
        ("<apply><power/><cn>-2</cn><cn>2</cn></apply>", "4"),
        (
            "<piecewise><piece><cn>7</cn><false/></piece><otherwise><cn>11</cn></otherwise></piecewise>",
            "11",
        ),
    ]);
}

#[test]
fn skips_no_arbitrary_markup_or_qualifiers() {
    for s in [
        "<apply><plus/><cn>1</cn><mi>x</mi></apply>",
        "<apply><ci>sin</ci><script/></apply>",
        "<apply><int/><ci>x</ci><bvar><ci>t</ci></bvar></apply>",
        "<apply><plus/><cn type=\"integer\">1.2</cn><cn>2</cn></apply>",
        "<apply><int/><bvar><ci>x</ci></bvar><lowlimit><cn>1</cn></lowlimit><ci>x</ci></apply>",
        "<apply><diff/><bvar><ci>x</ci><degree><cn>9999</cn></degree></bvar><ci>x</ci></apply>",
        "<apply><csymbol cd=\"external\"><script/></csymbol><cn>2</cn></apply>",
        "<apply><plus href=\"external\"/><cn>1</cn><cn>2</cn></apply>",
        "<cn>1</cn><cn>2</cn>",
        "<mtable><mtr><mi>x</mi></mtr></mtable>",
        "<mover><mi>x</mi></mover>",
        "<mfenced open=\"&lt;script&gt;\"><mi>x</mi></mfenced>",
    ] {
        let r = Request::new(format!("<math>{s}</math>"), Locale::En, Kind::Expression);
        assert!(convert(&r).is_err(), "{s}");
    }
}
