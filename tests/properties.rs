use numera::*;
use proptest::prelude::*;

fn math_latex() -> impl Strategy<Value = String> {
    prop_oneof![
        "[0-9]{1,5}(\\.[0-9]{1,3})?",
        Just(r"\alpha".to_owned()),
        Just(r"\mathrm{ABC\_01}".to_owned()),
        Just("x".to_owned()),
    ]
    .prop_recursive(4, 20, 3, |term| {
        prop_oneof![
            term.clone().prop_map(|a| format!("-{a}")),
            term.clone().prop_map(|a| format!(r"\cos({a})")),
            term.clone().prop_map(|a| format!(r"\sqrt[3]{{{a}}}")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"\frac{{{a}}}{{{b}}}")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!("({a})^{{{b}}}")),
            (term.clone(), "[+*/-]", term).prop_map(|(a, op, b)| format!("({a}){op}({b})")),
        ]
    })
}

fn roundtrip(mut q: Request) {
    let a = match convert(&q).unwrap_or_else(|e| panic!("{q:?}: {e:?}")) {
        Outcome::Complete(a) => a,
        other => panic!("Unexpected clarification for {q:?} {other:?}"),
    };
    q.input = a.text.into();
    q.direction = Direction::Parse;
    match convert(&q) {
        Ok(Outcome::Complete(parsed)) => assert_eq!(parsed.value, a.value, "{q:?}"),
        Err(e) if e.code == ErrorCode::Ambiguous => {
            assert!(
                e.candidates.iter().any(|c| c.value == a.value),
                "{q:?} {e:?}"
            );
        }
        other => panic!("Failed inverse {q:?} {other:?}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::default())]

    #[test]
    fn integer_parsing(n in 0u128..10u128.pow(36),zeros in 0..5usize,sg in prop_oneof![Just("-"), Just("+"),Just("")]){
        for &l in Locale::ALL {
            if !forms(Kind::Integer,l,Direction::Parse).contains(&Form::Words){continue;}
            let val=n % 10u128.pow(limits::word_digits(l) as u32);
            let mut r=Request::new(format!("{sg}{}{val}","0".repeat(zeros)),l,Kind::Integer);
            roundtrip(r.clone());
            if l==Locale::Zh {r.context.insert("style".into(),"liang".into());}
            if l==Locale::En {r.context.insert("style".into(),"spaced".into());}
            r.mode=Mode::Value;
            roundtrip(r);
        }
    }

    #[test]
    fn exact_decimals(i in "[0-9]{1,14}",f in "[0-9]{1,19}",negative in any::<bool>()){
        let sign=if negative {"-"} else {""};
        for &l in Locale::ALL {
            let supported=forms(Kind::Decimal,l,Direction::Parse);
            if !supported.contains(&Form::Words){continue;}
            let i=&i[..i.len().min(limits::word_digits(l))];
            let mut r=Request::new(format!("{sign}{i}.{f}"),l,Kind::Decimal);
            roundtrip(r.clone());
            r.mode=Mode::Value;
            roundtrip(r.clone());
            r.mode=Mode::Source;
            if !supported.contains(&Form::Digits){continue;}
            r.form=Form::Digits;
            roundtrip(r);
        }
    }

    #[test]
    fn binary_roundtrip(bits in any::<u64>()){
        let n=f64::from_bits(bits);
        prop_assume!(n.is_finite());
        let mut r=Request::new(n,Locale::En,Kind::Decimal);
        r.form=Form::Numeric;
        let Outcome::Complete(a)=convert(&r).unwrap() else {unreachable!()};
        prop_assert_eq!(a.value.parse::<f64>().unwrap().to_bits(),bits);
    }

    #[test]
    fn typed_json_keeps_bits(f64bits in any::<u64>(), f32bits in any::<u32>()) {
        let (double, single) = (f64::from_bits(f64bits), f32::from_bits(f32bits));
        prop_assume!(double.is_finite() && single.is_finite());
        for case in [Input::from(double), Input::from(single)] {
            let q = Request::new(case, Locale::En, Kind::Decimal);
            let wire = serde_json::to_vec(&q).unwrap();
            let input = parse_request(&wire).unwrap().input;
            match input {
                Input::F64 { f64: n } => prop_assert_eq!(n.to_bits(), f64bits),
                Input::F32 { f32: n } => prop_assert_eq!(n.to_bits(), f32bits),
                _ => panic!("Lost binary input type"),
            }
        }
    }

    #[test]
    fn fractions(n in 0..9999u32,d in 2..1000u32){
        for &l in Locale::ALL {
            if !forms(Kind::Fraction,l,Direction::Parse).contains(&Form::Words){continue;}
            roundtrip(Request::new(format!("{n}/{d}"),l,Kind::Fraction));
        }
    }

    #[test]
    fn calendar(year in 1..=9999u32,month in 1..=12u32,day in 1..=28u32,h in 0..24u32,m in 0..60u32,s in 0..60u32){
        for &l in Locale::ALL {
            if forms(Kind::Date,l,Direction::Parse).contains(&Form::Words){
                roundtrip(Request::new(format!("{year:04}-{month:02}-{day:02}"),l,Kind::Date));
            }
            if !forms(Kind::Time,l,Direction::Parse).contains(&Form::Words){continue;}
            let mut r=Request::new(format!("{h:02}:{m:02}:{s:02}+03:30"),l,Kind::Time);
            roundtrip(r.clone());
            r.context.insert("clock".into(),"h12".into());
            roundtrip(r);
        }
    }

    #[test]
    fn russian_declension(n in 0..=999999u32,case in 0..6usize,gender in 0..3usize,pl in any::<bool>(),animated in any::<bool>()){
        let mut req=Request::new(n.to_string(),Locale::Ru,Kind::Ordinal);
        req.context.insert("case".into(),["nominative","genitive","dative","accusative","instrumental","prepositional"][case].into());
        if pl {req.context.insert("number".into(),"plural".into());}
        else {req.context.insert("gender".into(),["masculine","feminine","neuter"][gender].into());}
        if case==3 {req.context.insert("animacy".into(),if animated {"animate"}else{"inanimate"}.into());}
        roundtrip(req.clone());
        req.form=Form::Mixed;
        roundtrip(req);
    }

    #[test]
    fn malformed_input_does_not_panic(raw in ".{0,180}",k in 0..Kind::ALL.len(),l in 0..Locale::ALL.len(),d in any::<bool>()) {
        let mut req=Request::new(raw,Locale::ALL[l],Kind::ALL[k]);
        req.direction=if d {Direction::Parse}else{Direction::Render};
        let response=Response::from(convert(&req));
        prop_assert!(serde_json::to_vec(&response).unwrap().len()<=limits::RESPONSE_BYTES);
    }

    #[test]
    fn markup_roundtrip(source in math_latex(), l in 0..Locale::ALL.len(), value in any::<bool>()) {
        let mut req=Request::new(source,Locale::ALL[l],Kind::Expression);
        prop_assume!(forms(req.kind,req.locale,Direction::Render).contains(&Form::Words)
            && limits::word_digits(req.locale)>=5);
        if value { req.mode=Mode::Value; }
        let Outcome::Complete(a)=convert(&req).unwrap() else { unreachable!() };
        let n=a.notation.as_ref().unwrap();
        for (syntax,s) in [(Syntax::Mathml,&n.mathml),(Syntax::Latex,&n.latex)] {
            req.input=s.as_str().into();
            req.syntax=Some(syntax);
            let Outcome::Complete(b)=convert(&req).unwrap() else { unreachable!() };
            prop_assert_eq!(&a.ast, &b.ast);
            prop_assert_eq!(&a.text, &b.text);
            prop_assert_eq!(&a.notation, &b.notation);
        }
    }

    #[test]
    fn mathml_row_precedence(a in -90i32..=90, b in -90i32..=90, depth in 1usize..48) {
        let source=format!("<math><msup>{}<mn>{a}</mn><mo>+</mo><mn>{b}</mn>{}<mn>2</mn></msup></math>",
            "<mrow>".repeat(depth),"</mrow>".repeat(depth));
        let mut req=Request::new(source,Locale::En,Kind::Expression);
        req.form=Form::Evaluate;
        let Outcome::Complete(result)=convert(&req).unwrap() else { unreachable!() };
        prop_assert_eq!(&result.value, &(a+b).pow(2).to_string());
    }

    #[test]
    fn noisy_formula_does_not_panic(source in "[0-9a-z+*/().,^{}=<>π×+-]{1,200}") {
        let mut r=Request::new(source,Locale::Ru,Kind::Expression);
        r.syntax=Some(Syntax::Latex);
        let _=convert(&r);
        r.form=Form::Evaluate;
        let _=convert(&r);
    }
}
