use numera::*;
use proptest::prelude::*;

fn math_latex() -> impl Strategy<Value = String> {
    prop_oneof![
        "[0-9]{1,5}(\\.[0-9]{1,3})?",
        Just(r"\alpha".to_owned()),
        Just(r"\Gamma".to_owned()),
        Just(r"\infty".to_owned()),
        Just(r"f''(x)".to_owned()),
        Just(r"x_{k+1}".to_owned()),
        Just(r"x^{-2}".to_owned()),
        Just("-0".to_owned()),
        Just(r"x_{i,j}".to_owned()),
        Just(r"\log_{2}(x)".to_owned()),
        Just(r"1\leq x<10".to_owned()),
        Just(r"\forall i\in\{1,2\}:i>0".to_owned()),
        Just(r"\mathrm{ABC\_01}".to_owned()),
        Just("x".to_owned()),
    ]
    .prop_recursive(4, 20, 3, |term| {
        prop_oneof![
            term.clone().prop_map(|a| format!("-{a}")),
            term.clone().prop_map(|a| format!(r"\cos({a})")),
            term.clone().prop_map(|a| format!(r"\sqrt[3]{{{a}}}")),
            term.clone()
                .prop_map(|a| format!(r"\sum_{{k=1}}^{{n}}{{{a}}}")),
            term.clone().prop_map(|a| format!(r"\int_0^1{{{a}}}\,dx")),
            term.clone()
                .prop_map(|a| format!(r"\frac{{d}}{{dx}}{{{a}}}")),
            term.clone().prop_map(|a| format!(r"\vec{{{a}}}")),
            term.clone().prop_map(|a| format!(r"\nabla{{{a}}}")),
            term.clone()
                .prop_map(|a| format!(r"\lim_{{x\to 0^+}}{{{a}}}")),
            term.clone()
                .prop_map(|a| format!(r"\frac{{\partial^2}}{{\partial x\partial y}}{{{a}}}")),
            term.clone()
                .prop_map(|a| format!(r"\iint_0^1{{{a}}}\,dx\,dy")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"f({a}, {b})")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"\{{{a}, {b}\}}")),
            term.clone().prop_map(|a| format!("({a})!")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"\binom{{{a}}}{{{b}}}")),
            (term.clone(), term.clone())
                .prop_map(|(a, b)| format!(r"\begin{{pmatrix}}{a}&{b}\end{{pmatrix}}")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"\langle {a}, {b}\rangle")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!(r"\frac{{{a}}}{{{b}}}")),
            (term.clone(), term.clone()).prop_map(|(a, b)| format!("({a})^{{{b}}}")),
            (term.clone(), "[+*/-]", term).prop_map(|(a, op, b)| format!("({a}){op}({b})")),
        ]
    })
}

fn content_expression() -> impl Strategy<Value = String> {
    prop_oneof![
        (-30..=30i32).prop_map(|n|format!("<cn>{n}</cn>")),
        proptest::sample::select(vec![
            "<ci>x</ci>", "<ci>n</ci>", "<ci>Y</ci>", "<pi/>",
            "<cn type=\"rational\">2<sep/>3</cn>",
            "<apply><csymbol cd=\"my.cd\">foo</csymbol><ci>x</ci></apply>",
            "<apply><csymbol cd=\"transc1\">log</csymbol><cn>2</cn><ci>x</ci></apply>",
            "<apply><int/><bvar><ci>x</ci></bvar><ci>x</ci></apply>",
            "<apply><diff/><bvar><ci>t</ci></bvar><ci>x</ci></apply>",
            "<apply><forall/><bvar><ci>x</ci></bvar><true/></apply>",
            "<apply><factorial/><cn>3</cn></apply>",
            "<apply><minus/><ci>t</ci></apply>",
        ]).prop_map(str::to_string)
    ].prop_recursive(3, 12, 2, |x| {
        prop_oneof![
            (proptest::sample::select(vec!["abs","sin","root","minus","factorial","ceiling","conjugate","mean","cosh"]),x.clone())
                .prop_map(|(op,a)|format!("<apply><{op}/>{a}</apply>")),
            (proptest::sample::select(vec!["plus","minus","times","divide","power","lt","eq","gcd","xor","implies"]),x.clone(),x.clone())
                .prop_map(|(op,a,b)|format!("<apply><{op}/>{a}{b}</apply>")),
            (x.clone(),x.clone()).prop_map(|(a,b)|format!("<list>{a}{b}</list>")),
            x.clone().prop_map(|a|format!("<apply><root/><degree><cn>3</cn></degree>{a}</apply>")),
            x.clone().prop_map(|a|format!("<apply><sum/><bvar><ci>n</ci></bvar><lowlimit><cn>1</cn></lowlimit><uplimit><cn>3</cn></uplimit>{a}</apply>")),
            x.prop_map(|a|format!("<lambda><bvar><ci>x</ci></bvar>{a}</lambda>"))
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
    fn phones_preserve_every_digit(
        prefix in proptest::sample::select(vec!["+7 ", "8 ", "+1 ", "+86 ", "+375 ", ""]),
        area in "[0-9]{2,4}", number in "[0-9]{4,8}", ext in "[0-9]{0,5}",
        locale in 0..3usize, digits in any::<bool>(), compact in any::<bool>()
    ) {
        let mut input = if compact {format!("{}{area}{number}", prefix.trim())}
            else {format!("{prefix}({area}) {number}")};
        let mut value = format!("{}{area}{number}",prefix.trim());
        if !ext.is_empty() {
            input.push_str(&format!(", ext. {ext}"));
            value.push_str(&format!(";ext={ext}"));
        }
        let mut q=Request::new(input,Locale::ALL[locale],Kind::Code);
        q.context.insert("purpose".into(),"phone".into());
        if digits {q.form=Form::Digits}
        let Outcome::Complete(a) = convert(&q).unwrap() else { panic!() };
        prop_assert_eq!(&a.value,&value);
        q.direction=Direction::Parse;
        for text in std::iter::once(a.text).chain(a.alternatives.into_iter().map(|a| a.text)) {
            q.input=text.into();
            let Outcome::Complete(parsed)=convert(&q).unwrap() else {panic!()};
            prop_assert_eq!(&parsed.value,&value);
        }
    }

    #[test]
    fn prose_preserves_calendar_fields_and_phone_boundaries(
        year in 1..=9999u32, month in 1..=12u32, day in 1..=28u32,
        h in 0..24u32, m in 0..60u32, sec in 0..60u32, locale in 0..3usize,
        area in "[0-9]{3}", local in "[0-9]{3}", end in "[0-9]{2}", ext in "[0-9]{1,5}",
    ) {
        let l=Locale::ALL[locale];
        let date=format!("{year:04}-{month:02}-{day:02}");
        let time=format!("{h:02}:{m:02}:{sec:02}");
        let phone=format!("+7 ({area}) {local}-00-{end} ext. {ext}");
        let mut q=Request::new(&phone[..],l,Kind::Code);
        q.context.insert("purpose".into(),"phone".into());
        let parts=[Request::new(&date[..],l,Kind::Date),Request::new(&time[..],l,Kind::Time),q];
        let spoken=parts.map(|q|{
            let Outcome::Complete(a)=convert(&q).unwrap() else {panic!()};
            a.text
        });
        let input=format!("{date} · {time} · {phone}");
        let Outcome::Complete(a)=convert(&Request::new(&input[..],l,Kind::Text)).unwrap() else {panic!()};
        prop_assert_eq!(a.value,input);
        prop_assert_eq!(a.text,spoken.join(" · "));
    }

    #[test]
    fn marking_fields_are_cardinal(a in "[0-9]{1,8}", b in "[0-9]{1,8}", c in "[0-9]{1,4}",
        dash in proptest::sample::select(vec!["-","–","—","−","‑","_"]), l in 0..3usize) {
        let locale=Locale::ALL[l];
        let input=format!("ВП{a}{dash}{b}М{c}");
        let read=|s:&str,kind| {
            let Outcome::Complete(a) = convert(&Request::new(s,locale,kind)).unwrap() else {panic!()};
            a.text
        };
        let expected=format!("ВП {} {} М {}",read(&a,Kind::Integer),read(&b,Kind::Integer),read(&c,Kind::Integer));
        prop_assert_eq!(read(&input,Kind::Marking),expected);
        prop_assert_eq!(read(&input,Kind::Text),input);
    }

    #[test]
    fn dictionary_templates_are_scoped_by_kind(a in "[0-9]{1,6}", b in "[0-9]{1,5}",
        symbol in proptest::sample::select(vec!["α","β","Γ","δ","ϑ","ω","𝜑","Δ"]),
        dash in proptest::sample::select(vec!["-","–","—","−","‑"]), l in 0..3usize) {
        let locale=Locale::ALL[l];
        let mut d=UserDictionary::new("Series");
        d.entries.push(DictionaryEntry::new("РТ{1}-{2}К{3}",EntryKind::Pattern,
            "{3}|{2}|{1}","{1}|{3}|{2}","{2}|{1}|{3}"));
        let set=DictionarySet::compile(&[d]).unwrap();
        let input=format!("РТ{a}{dash}{b}К{symbol}");
        let read=|s:&str,kind| {
            let Outcome::Complete(a)=set.convert(&Request::new(s,locale,kind)).unwrap() else {panic!()};
            a.text
        };
        let (x,y,z)=(read(&a,Kind::Integer),read(&b,Kind::Integer),read(symbol,Kind::Text));
        let expected=match locale {
            Locale::Ru=>format!("{z}|{y}|{x}"),
            Locale::En=>format!("{x}|{z}|{y}"),
            _=>format!("{y}|{x}|{z}"),
        };
        prop_assert_eq!(read(&input,Kind::Marking),expected);
        prop_assert_eq!(read(&input,Kind::Text),input);
    }

    #[test]
    fn angles_keep_their_reading_and_value(n in -9999i32..=9999, l in 0..3usize,
        label in proptest::sample::select(vec!["α","β","γ","δ","π","ω"])) {
        let source=format!("{label}={n}°");
        let locale=Locale::ALL[l];
        let mut q=Request::new(source,locale,Kind::Expression);
        let Outcome::Complete(math)=convert(&q).unwrap() else {panic!()};
        q.kind=Kind::Text;
        let Outcome::Complete(prose)=convert(&q).unwrap() else {panic!()};
        let stop = if locale == Locale::Zh { '。' } else { '.' };
        prop_assert_eq!(Some(prose.text.as_str()), math.text.strip_suffix(stop));
        q.kind=Kind::Expression;
        q.input=math.text.into();
        q.direction=Direction::Parse;
        let Outcome::Complete(back)=convert(&q).unwrap_or_else(|e|panic!("{q:?}: {e:?}")) else {panic!()};
        prop_assert_eq!(math.ast,back.ast);
    }

    #[test]
    fn unit_context_keeps_the_quantity(i in any::<usize>(), amount in "[0-9]{1,7}", l in 0..3usize,
        tail in proptest::sample::select(vec!["",".0",".123",".001",".50"]), neg in any::<bool>()) {
        let locale=Locale::ALL[l];
        let u = units(locale).nth(i % units(locale).len()).unwrap();
        let sign=if neg {"-"} else {""};
        let raw=format!("{sign}{amount}{tail} {}",u.code);
        let mut q=Request::new(raw.as_str(),locale,Kind::Unit);
        let Outcome::Complete(a)=convert(&q).unwrap() else {panic!()};
        prop_assert_eq!(&a.value,&raw);
        q.context=a.applied_context;
        q.input=a.text.into();
        q.direction=Direction::Parse;
        let Outcome::Complete(b)=convert(&q).unwrap() else {panic!()};
        prop_assert_eq!(b.value,raw);
    }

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
        for (syntax,s) in [(Syntax::Mathml,&n.mathml),(Syntax::Latex,&n.latex),(Syntax::Unicode,&n.unicode),(Syntax::ContentMathml,&n.content_mathml)] {
            req.input=s.as_str().into();
            req.syntax=Some(syntax);
            let Outcome::Complete(b)=convert(&req).unwrap() else { unreachable!() };
            prop_assert_eq!(&a.ast, &b.ast);
            prop_assert_eq!(&a.text, &b.text);
            prop_assert_eq!(&a.notation, &b.notation);
        }
        req.direction=Direction::Parse;
        req.input=a.text.as_str().into();
        let Outcome::Complete(b)=convert(&req).unwrap() else { unreachable!() };
        prop_assert_eq!(&a.ast,&b.ast);
    }

    #[test]
    fn spoken_formula_preserves_mixed_decimal_spellings(
        whole in "[0-9]{1,5}", fraction in "[0-9]{1,7}", sign in prop::sample::select(vec!["", "-", "+"]),
        context in 0..5usize,
    ) {
        let comma = format!("{sign}{whole},{fraction}");
        let point = format!("{sign}{whole}.{fraction}");
        let src = match context {
            0 => format!("({comma})+({point})"),
            1 => format!("x≤{comma}∧y>{point}"),
            2 => format!("f({comma};{point})"),
            3 => format!(r"\frac{{{comma}}}{{{point}}}"),
            _ => format!(r"\begin{{pmatrix}}{point}&{comma}\end{{pmatrix}}"),
        };
        let mut req = Request::new(src, Locale::Ru, Kind::Expression);
        let Outcome::Complete(a) = convert(&req).unwrap() else { unreachable!() };
        req.input = a.text.clone().into();
        req.direction = Direction::Parse;
        let Outcome::Complete(b) = convert(&req).unwrap_or_else(|e| panic!("{req:?}: {e:?}")) else { unreachable!() };
        prop_assert_eq!(&a.ast, &b.ast, "{}", a.text);
        let n = b.notation.unwrap();
        for separator in [",", "."] {
            let mn = format!("<mn>{whole}{separator}{fraction}</mn>");
            prop_assert_eq!(n.mathml.matches(&mn).count(), 1, "{}: {}", a.source, n.mathml);
        }
        req.direction = Direction::Render;
        for (syntax, text) in [
            (Syntax::Text, b.value),
            (Syntax::Latex, n.latex),
            (Syntax::Unicode, n.unicode),
            (Syntax::Mathml, n.mathml),
            (Syntax::ContentMathml, n.content_mathml),
        ] {
            req.syntax = Some(syntax);
            req.input = text.into();
            let Outcome::Complete(c) = convert(&req).unwrap_or_else(|e|panic!("{req:?}: {e:?}")) else { unreachable!() };
            prop_assert_eq!(&a.ast, &c.ast, "{:?}", req);
        }
    }

    #[test]
    fn semantic_interchange(xml in content_expression(), l in 0..3usize) {
        let locale=[Locale::Ru,Locale::En,Locale::Zh][l];
        let mut r = Request::new(xml, locale, Kind::Expression);
        r.mode=Mode::Value;
        let Outcome::Complete(a) = convert(&r).unwrap() else { unreachable!() };
        let n = a.notation.unwrap();
        r.context.insert("content_profile".into(),"strict".into());
        let Outcome::Complete(strict) = convert(&r).unwrap() else { unreachable!() };
        let strict_xml=strict.notation.unwrap().content_mathml;
        r.context.clear();
        for (syntax, source) in [
            (Some(Syntax::ContentMathml), n.content_mathml),
            (Some(Syntax::ContentMathml), strict_xml),
            (Some(Syntax::Mathml), n.mathml),
            (Some(Syntax::Latex), n.latex),
            (Some(Syntax::Unicode), n.unicode),
            (None, a.text),
        ] {
            r.input = source.into();
            r.direction = if syntax.is_some() {Direction::Render} else {Direction::Parse};
            r.syntax = syntax;
            let Outcome::Complete(b) = convert(&r).unwrap_or_else(|e|panic!("{r:?} => {e:?}")) else { unreachable!() };
            prop_assert_eq!(&a.ast,&b.ast,"{:?}",r);
        }
    }

    #[test]
    fn macro_expansion_is_local(a in 0..40i64, b in 0..40i64, power in 1..=4u32, l in 0..3usize) {
        let src = format!(r"\pow{{{a}+{b}}}+\pow[2]{{{b}}}");
        let mut r = Request::new(src,[Locale::Ru,Locale::En,Locale::Zh][l],Kind::Expression);
        r.context.insert("macros".into(),format!(r"\newcommand{{\pow}}[2][{power}]{{(#2)^{{#1}}}}"));
        r.form=Form::Evaluate;
        let Outcome::Complete(a1) = convert(&r).unwrap() else { unreachable!() };
        prop_assert_eq!(a1.value, ((a+b).pow(power)+b*b).to_string());
        r.context.clear();
        prop_assert!(convert(&r).is_err());
        r.input = a1.notation.unwrap().content_mathml.into();
        let Outcome::Complete(b1) = convert(&r).unwrap() else { unreachable!() };
        prop_assert_eq!(a1.ast, b1.ast);
    }

    #[test]
    fn polynomial_oracles(a in 1i64..=15,b in 1i64..=15,c in 1i64..=15,n in 1i64..=12,l in 0..3usize) {
        let p=format!("{}*x^2+{}*x+{c}",3*a,2*b);
        for (src,want) in [
            (format!("∫_0^{n}{{{p}}} dx"),a*n*n*n+b*n*n+c*n),
            (format!("d/dx{{{p}}}"),6*a*n+2*b),
            (format!("∑_{{x=1}}^{{{n}}}{{{p}}}"),(1..=n).map(|k|3*a*k*k+2*b*k+c).sum()),
            (format!("det([{a},{b};{c},{n}])"),a*n-b*c),
        ] {
            let mut r=Request::new(src,[Locale::Ru,Locale::En,Locale::Zh][l],Kind::Expression);
            r.form=Form::Evaluate;
            r.context.insert("bindings".into(),format!("x={n}"));
            let Outcome::Complete(v)=convert(&r).unwrap() else{unreachable!()};
            prop_assert_eq!(&v.text,&want.to_string(),"{:?}",r.input);
            prop_assert!(!v.evaluation.unwrap().approximate);
        }
    }

    #[test]
    fn integer_quantifiers(a in -8i64..=8, b in -15i64..=15, c in -15i64..=15,
        natural in any::<bool>(), relation in 0..6usize, quantifier in 0..4usize)
    {
        let rel = ["<", "≤", ">", "≥", "=", "≠"][relation];
        let quant = ["∀","∃","∄","∃!"][quantifier];
        let set = if natural { "ℕ" } else { "ℤ" };
        let src = format!("{quant}x∈{set}:({a})*x²+({b})*x+({c}){rel}0");
        // All real roots for these integer coefficients lie in [-16, 16].
        // Include two more points on either side to count non-unique tails.
        let start = if natural { 1 } else { -18 };
        let count = (start..=18).filter(|&x| {
            let v = a*x*x+b*x+c;
            match relation { 0=>v<0,1=>v<=0,2=>v>0,3=>v>=0,4=>v==0,_=>v!=0 }
        }).count();
        let wanted = [count == (19-start) as usize,count > 0,count == 0,count == 1][quantifier];
        let mut r = Request::new(src, Locale::Ru,Kind::Expression);
        r.form = Form::Evaluate;
        let Outcome::Complete(v) = convert(&r).unwrap() else { unreachable!() };
        prop_assert_eq!(v.value, wanted.to_string(), "{:?}",r.input);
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
    fn noisy_formula_does_not_panic(source in "[0-9a-z+*/().,^{}=<>π×_∫∑∂′!∇∞∪∩∀≥∈²₁⃗⟩⟨½∛𝑥𝛼+-]{1,200}") {
        let mut r=Request::new(source,Locale::Ru,Kind::Expression);
        r.syntax=Some(Syntax::Latex);
        let _=convert(&r);
        r.form=Form::Evaluate;
        let _=convert(&r);
    }
}
