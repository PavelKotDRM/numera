use super::*;

fn frame(ctx: &egui::Context, app: &mut Desktop, width: f32, events: Vec<Event>) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 744.))),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw, |ui| app.draw(ui));
    out.textures_delta.clear();
    out
}

fn has_label(out: &FullOutput, label: &str) -> Option<Pos2> {
    out.shapes.iter().find_map(|s| match &s.shape {
        Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
        _ => None,
    })
}

fn click(ctx: &egui::Context, app: &mut Desktop, label: &str) -> FullOutput {
    let before = frame(ctx, app, 1110., vec![]);
    let pos = has_label(&before, label).unwrap_or_else(|| panic!("Missing label {label}"));
    let event = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(ctx, app, 1110., vec![Event::PointerMoved(pos), event(true)]);
    frame(ctx, app, 1110., vec![event(false)])
}

#[test]
fn desktop_locales_and_all_examples() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    for &locale in Locale::ALL {
        app.request.locale = locale;
        for &d in Direction::ALL {
            app.request.direction = d;
            for &kind in Kind::ALL {
                if forms(kind, locale, d).is_empty() {
                    continue;
                }
                app.sample(kind);
                assert!(app.result.is_ok(), "{:?} {:?}", app.request, app.result);
                assert_eq!(app.result, convert(&app.request));
                let out = frame(&ctx, &mut app, 1110., vec![]);
                assert!(!out.shapes.is_empty());
            }
        }
    }
}

#[test]
fn direction_fallback_keeps_the_interface_language() {
    let mut app = Desktop::new(Request::new("007", Locale::Demo, Kind::Code));
    app.set_ui_language(UiLanguage::ZhCn);
    let original = app.request.clone();
    app.change_direction(Direction::Parse);
    assert_eq!(app.request.ui_language, Some(UiLanguage::ZhCn));
    assert_ne!(app.request.kind, Kind::Code);
    assert!(app.result.is_ok());
    app.change_direction(Direction::Render);
    assert_eq!(app.request, original);
}

#[test]
fn input_clarification_and_copy() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::new(Request::new("4", Locale::Ru, Kind::Ordinal));
    app.set_ui_language(UiLanguage::RuRu);
    let out = frame(&ctx, &mut app, 1110., vec![]);
    assert!(has_label(&out, "Уточните контекст").is_some());
    app.pending.insert("case".into(), "dative".into());
    app.pending.insert("gender".into(), "masculine".into());
    click(&ctx, &mut app, "Применить");
    assert_eq!(app.result, convert(&app.request));
    let out = frame(&ctx, &mut app, 1110., vec![]);
    assert!(has_label(&out, "четвёртому").is_some());
    let copied = click(&ctx, &mut app, "Скопировать");
    assert!(
        copied
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,OutputCommand::CopyText(s) if s=="четвёртому"))
    );
    app.request.locale = Locale::Zh;
    app.sample(Kind::Ordinal);
    app.change_direction(Direction::Parse);
    assert_eq!(app.request.input, Input::from("第四"));
    assert!(matches!(app.result,Ok(Outcome::Complete(ref a)) if a.value=="4"));
    app.sample(Kind::Date);
    assert!(matches!(app.result,Ok(Outcome::Complete(ref a)) if a.value=="2024-05-01"));
}

#[test]
fn themes_and_narrow_width() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    for pref in [
        ThemePreference::Light,
        ThemePreference::Dark,
        ThemePreference::System,
    ] {
        assert_eq!(theme::preference(Some(theme::key(pref))), pref);
        ctx.set_theme(pref);
        for width in [520., 750., 960., 1110.] {
            let frame = frame(&ctx, &mut app, width, vec![]);
            assert!(has_label(&frame, "Numera").is_some());
            for s in &frame.shapes {
                if let Shape::Text(t) = &s.shape {
                    let r = t.visual_bounding_rect();
                    assert!(
                        r.right() <= width + 2.,
                        "{width} {:?} {r:?}",
                        t.galley.text()
                    );
                }
            }
        }
        if pref != ThemePreference::System {
            assert_eq!(
                ctx.global_style().visuals.dark_mode,
                pref == ThemePreference::Dark
            );
        }
    }
}

#[test]
fn json_editor_respects_typed_values_and_preserves_input_on_error() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    app.set_ui_language(UiLanguage::RuRu);
    let original = app.request.clone();
    click(&ctx, &mut app, "JSON");
    app.draft.as_mut().unwrap().text = "{".into();
    frame(&ctx, &mut app, 1110., vec![]);
    click(&ctx, &mut app, "Открыть запрос");
    assert!(app.draft.as_ref().unwrap().error.is_some());
    assert_eq!(app.request, original);
    click(&ctx, &mut app, "Пример с округлением");
    let json = app.draft.as_ref().unwrap().text.clone();
    let wanted = crate::convert_json(json.as_bytes());
    frame(&ctx, &mut app, 1110., vec![]);
    click(&ctx, &mut app, "Открыть запрос");
    assert!(app.draft.is_none());
    assert_eq!(crate::Response::from(app.result.clone()), wanted);
    assert!(matches!(app.request.input, Input::F64 { .. }));
    let original = app.request.clone();
    app.change_direction(Direction::Parse);
    assert!(matches!(app.result, Ok(Outcome::Complete(ref a)) if a.value=="1.12"));
    app.change_direction(Direction::Render);
    assert_eq!(app.request, original);
}

#[test]
fn direction_switch_preserves_original_latex_until_edited() {
    let mut req = Request::new(r"\sqrt{x^2+1}", Locale::Ru, Kind::Expression);
    req.syntax = Some(Syntax::Latex);
    let mut app = Desktop::new(req.clone());
    app.change_direction(Direction::Parse);
    assert!(app.result.is_err());
    app.change_direction(Direction::Render);
    assert_eq!(app.request, req);
    app.change_direction(Direction::Parse);
    app.request.input = "два плюс три".into();
    app.refresh();
    app.change_direction(Direction::Render);
    assert_eq!(app.request.input, Input::from("2+3"));
}

#[test]
fn ordinal_example_uses_the_shown_form() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    app.set_ui_language(UiLanguage::RuRu);
    click(&ctx, &mut app, "4-й");
    assert_eq!(app.request.form, Form::Mixed);
    assert!(matches!(app.result, Ok(Outcome::NeedsContext { .. })));
    app.pending.insert("case".into(), "nominative".into());
    app.pending.insert("gender".into(), "masculine".into());
    click(&ctx, &mut app, "Применить");
    assert!(matches!(app.result, Ok(Outcome::Complete(ref data)) if data.text == "4-й"));
}

#[test]
fn language_and_syntax_changes_preserve_input_and_reading() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    let raw = Input::from(r"\[ \dfrac{x^{2}+1}{2} \]");
    app.request.input = raw.clone();
    app.refresh();
    let Ok(Outcome::Complete(a)) = app.result.clone() else {
        panic!()
    };
    let n = a.notation.unwrap();
    let out = frame(&ctx, &mut app, 1110., vec![]);
    assert!(has_label(&out, "x").is_some());
    click(&ctx, &mut app, "MathML");
    assert_eq!(app.request.input, Input::from(n.mathml.clone()));
    let Ok(Outcome::Complete(b)) = app.result.clone() else {
        panic!()
    };
    assert_eq!(a.ast, b.ast);
    for &language in UiLanguage::ALL {
        app.set_ui_language(language);
        assert_eq!(app.request.locale, Locale::Ru);
        assert_eq!(app.request.input, Input::from(n.mathml.clone()));
        assert!(matches!(&app.result, Ok(Outcome::Complete(data)) if data.text == a.text));
        for mode in [ThemePreference::Light, ThemePreference::Dark] {
            ctx.set_theme(mode);
            for w in [520., 670., 990., 1110.] {
                let out = frame(&ctx, &mut app, w, vec![]);
                assert!(has_label(&out, language.help()).is_some(), "{language} {w}");
                assert!(has_label(&out, language.input_notation()).is_some());
                if w == 1110. {
                    let footer = has_label(&out, language.offline()).expect("Footer in view");
                    assert!(footer.y < 724., "{language} {footer:?}");
                }
                for shape in &out.shapes {
                    if let Shape::Text(t) = &shape.shape {
                        let r = t.visual_bounding_rect();
                        assert!(
                            r.right() <= w + 2.,
                            "{language} {w} {r:?} {:?}",
                            t.galley.text()
                        );
                    }
                }
            }
        }
    }
    app.switch_syntax(Syntax::Latex);
    assert_eq!(app.request.input, raw);
    app.switch_syntax(Syntax::Mathml);
    app.request.input = "<math><mn>3</mn></math>".into();
    app.switch_syntax(Syntax::Latex);
    assert_eq!(app.request.input, Input::from("3"));
}

#[test]
fn copy_both_formats_and_preserve_invalid_drafts() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    let Ok(Outcome::Complete(a)) = app.result.clone() else {
        panic!()
    };
    let n = a.notation.unwrap();
    for (label, expected) in [("LaTeX", n.latex), ("MathML", n.mathml)] {
        let out = frame(&ctx, &mut app, 1110., vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                Shape::Text(t)
                    if t.galley.text() == label && t.visual_bounding_rect().center().x > 555. =>
                {
                    Some(t.visual_bounding_rect().center())
                }
                _ => None,
            })
            .unwrap();
        let event = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &ctx,
            &mut app,
            1110.,
            vec![Event::PointerMoved(pos), event(true)],
        );
        let result = frame(&ctx, &mut app, 1110., vec![event(false)]);
        assert!(
            result
                .platform_output
                .commands
                .iter()
                .any(|c| matches!(c,OutputCommand::CopyText(s) if *s==expected))
        );
    }
    app.request.input = r"\frac{".into();
    app.switch_syntax(Syntax::Mathml);
    assert_eq!(app.request.input, Input::from(r"\frac{"));
    assert!(app.result.is_err());
    app.sample(Kind::Fraction);
    app.switch_syntax(Syntax::Latex);
    assert_eq!(app.request.input, Input::from(r"\frac{3}{4}"));
    app.change_direction(Direction::Parse);
    app.switch_syntax(Syntax::Mathml);
    assert!(matches!(app.result,Ok(Outcome::Complete(ref a)) if a.text.contains("<mfrac>")));
}
