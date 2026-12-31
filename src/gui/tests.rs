use super::*;

// Exercise a wide proportional face even on hosts which lack DejaVu Sans
// Bold. The test uses egui's own bundled font and needs no external files.
#[test]
fn wide_notation_and_phone_controls_keep_the_workspace_margins() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut fonts = FontDefinitions::default();
    let regular = fonts.families[&FontFamily::Proportional].clone();
    let mut wide = fonts.font_data[&regular[0]].as_ref().clone();
    wide.tweak.scale = 1.28;
    fonts.font_data.insert("wide".into(), wide.into());
    let mut strong = regular.clone();
    strong.insert(0, "wide".into());
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), strong);
    for family in ["math", "math_italic"] {
        fonts
            .families
            .insert(FontFamily::Name(family.into()), regular.clone());
    }
    ctx.set_fonts(fonts);
    for (ui, locale) in [
        (UiLanguage::RuRu, Locale::Ru),
        (UiLanguage::EnUs, Locale::En),
        (UiLanguage::ZhCn, Locale::Zh),
    ] {
        let mut app = Desktop::new(Request::new("42", locale, Kind::Integer));
        app.set_ui_language(ui);
        for kind in [Kind::Integer, Kind::Expression, Kind::Code] {
            app.goto_kind(kind);
            if kind == Kind::Code {
                app.open_request(app.phone_request());
            }
            for width in [920., 922., 924., 928., 960., 992., 1048., 1110.] {
                let out = frame(&ctx, &mut app, width, vec![]);
                let footer = ui.rules_label(RULES_VERSION);
                let mut visible = false;
                for shape in &out.shapes {
                    if let Shape::Text(t) = &shape.shape {
                        let label = t.galley.text();
                        let r = t.visual_bounding_rect();
                        if label == footer {
                            visible = true;
                            // Both the left and right margins are 36 points on
                            // these viewports. Allow for glyph overhang.
                            assert!(r.right() <= width - 33., "{ui} {width} {kind} footer {r:?}");
                        }
                        if [
                            "LaTeX",
                            "MathML",
                            "Content",
                            "Unicode",
                            ui.text_label(),
                            ui.option_phone(),
                            ui.option_code(),
                        ]
                        .contains(&label)
                        {
                            assert!(
                                r.left() >= 34. && r.right() <= width - 33.,
                                "{ui} {width} {kind} {label} {r:?}"
                            );
                        }
                    }
                }
                if width >= 922. {
                    assert!(visible, "missing {ui} {width} {kind} footer");
                }
            }
        }
    }
}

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
    // The title bar can display the same language as the reading selector.
    let target = if Locale::ALL.iter().any(|l| l.native_name() == label) {
        before.shapes.iter().rev().find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
            _ => None,
        })
    } else {
        has_label(&before, label)
    };
    let pos = target.unwrap_or_else(|| panic!("Missing label {label}"));
    let event = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(ctx, app, 1110., vec![Event::PointerMoved(pos), event(true)]);
    frame(ctx, app, 1110., vec![event(false)])
}

#[cfg(feature = "http")]
#[test]
fn server_workspace_preserves_drafts_and_masks_credentials_in_every_language() {
    let token = "private-test-value-for-gui-redaction";
    for &language in UiLanguage::ALL {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = Desktop::new(Request::new("x+1,20", Locale::Ru, Kind::Expression));
        app.set_ui_language(language);
        let draft = app.request.clone();
        app.server = Some(Box::new(server::Panel::new(
            crate::http::Settings::default(),
            Some(token.into()),
        )));
        click(&ctx, &mut app, language.server_title());
        assert!(app.server_open);
        click(&ctx, &mut app, language.help());
        let help = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&help, language.server_help_start()).is_some());
        assert!(has_label(&help, language.help_start()).is_none());
        assert!(
            !help
                .shapes
                .iter()
                .any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text().contains(token)))
        );
        app.help = false;
        frame(&ctx, &mut app, 1110., vec![]);
        for page in [
            language.server_security(),
            language.server_limits(),
            language.server_network(),
        ] {
            click(&ctx, &mut app, page);
            for width in [520., 660., 840., 1110.] {
                let out = frame(&ctx, &mut app, width, vec![]);
                assert!(has_label(&out, language.server_start()).is_some());
                if page == language.server_network() && width >= 840. {
                    let http = has_label(&out, "127.0.0.1:8787").unwrap();
                    let tcp = has_label(&out, "127.0.0.1:8788").unwrap();
                    assert!(
                        (http.x - tcp.x).abs() < 3.,
                        "misaligned addresses in {language}"
                    );
                }
                for shape in out.shapes {
                    if let Shape::Text(t) = shape.shape {
                        assert!(!t.galley.text().contains(token));
                        if t.galley.text().is_empty() {
                            continue;
                        }
                        let r = t.visual_bounding_rect();
                        assert!(
                            r.right() <= width + 2. && r.left() >= -2.,
                            "{language} {page} {width} {r:?} {:?}",
                            t.galley.text()
                        );
                    }
                }
            }
        }
        click(&ctx, &mut app, language.server_back());
        assert!(!app.server_open);
        assert_eq!(app.request, draft);
    }
}

#[test]
fn navigation_preserves_text_settings_and_the_last_type_in_each_section() {
    for (ui, locale) in [
        (UiLanguage::RuRu, Locale::Ru),
        (UiLanguage::EnUs, Locale::En),
        (UiLanguage::ZhCn, Locale::Zh),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = Desktop::new(Request::new("ВП14-12М2", locale, Kind::Text));
        app.set_ui_language(ui);
        assert!(matches!(&app.result,Ok(Outcome::Complete(x)) if x.text=="ВП14-12М2"));
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.from_words()).is_none());
        assert!(has_label(&out, ui.input_type_label()).is_none());
        click(&ctx, &mut app, ui.kind_marking());
        assert_eq!(app.request.kind, Kind::Marking);
        app.request.input = "ВП14-12М2".into();
        app.refresh();
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.from_words()).is_none());
        assert!(has_label(&out, ui.grouped_numbers()).is_some());
        assert!(has_label(&out, ui.formula_examples()).is_none());
        assert!(has_label(&out, ui.unit_dictionary()).is_none());
        click(&ctx, &mut app, ui.form_digits());
        assert_eq!(app.request.form, Form::Digits);
        let marking = app.request.clone();
        click(&ctx, &mut app, ui.section_numbers());
        assert_eq!(app.request.kind, Kind::Integer);
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.from_words()).is_some());
        click(&ctx, &mut app, "2:3");
        app.request.input = "5:8".into();
        app.refresh();
        let ratio = app.request.clone();
        assert_eq!(ratio.kind, Kind::Ratio);
        click(&ctx, &mut app, ui.section_codes());
        assert_eq!(app.request.kind, Kind::Code);
        click(
            &ctx,
            &mut app,
            labels::phone_example(locale, Direction::Render, Form::Words),
        );
        assert_eq!(app.request.context["purpose"], "phone");
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.option_phone()).is_some());
        assert!(has_label(&out, ui.dict_title()).is_none());
        click(&ctx, &mut app, ui.section_measurements());
        assert_eq!(app.request.kind, Kind::Unit);
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.unit_dictionary()).is_some());
        assert!(has_label(&out, ui.dict_title()).is_some());
        click(&ctx, &mut app, ui.section_calendar());
        assert_eq!(app.request.kind, Kind::Date);
        click(&ctx, &mut app, "09:30:45");
        assert_eq!(app.request.kind, Kind::Time);
        click(&ctx, &mut app, ui.section_math());
        assert_eq!(app.request.kind, Kind::Expression);
        let out = frame(&ctx, &mut app, 1110., vec![]);
        assert!(has_label(&out, ui.formula_examples()).is_some());
        assert!(has_label(&out, ui.unit_dictionary()).is_none());
        click(&ctx, &mut app, ui.section_numbers());
        assert_eq!(app.request, ratio);
        click(&ctx, &mut app, ui.kind_marking());
        assert_eq!(app.request, marking);
        click(&ctx, &mut app, ui.kind_text());
        assert_eq!(app.request.kind, Kind::Text);
        assert!(matches!(&app.result,Ok(Outcome::Complete(x)) if x.text=="ВП14-12М2"));
        click(&ctx, &mut app, ui.section_calendar());
        assert_eq!(app.request.kind, Kind::Time);
        assert_eq!(app.request.input, Input::from("09:30:45"));
    }
}

#[test]
fn draft_restoration_covers_notation_direction_validation_and_interface_changes() {
    let src = r"\newcommand{\sq}[1]{{#1}^2}\sq{7}";
    let mut app = Desktop::new(Request::new(src, Locale::En, Kind::Expression));
    app.request.form = Form::Evaluate;
    app.settings = true;
    app.switch_syntax(Syntax::ContentMathml);
    app.show_answer = true;
    app.goto_kind(Kind::Identifier);
    app.request.input = "x_3".into();
    app.goto_section(Section::Markings);
    app.change_locale(Locale::Ru);
    app.request.input = "РТ14-2".into();
    app.goto_section(Section::Mathematics);
    assert_eq!(app.request.input, Input::from("x_3"));
    app.goto_kind(Kind::Expression);
    assert_eq!(app.request.locale, Locale::En);
    assert!(app.show_answer && app.settings);
    assert_eq!(app.request.syntax, Some(Syntax::ContentMathml));
    app.switch_syntax(Syntax::Latex);
    assert_eq!(app.request.input, Input::from(src));
    app.change_direction(Direction::Parse);
    let reverse = app.request.clone();
    app.goto_section(Section::Text);
    assert_eq!(app.request.direction, Direction::Render);
    app.goto_section(Section::Mathematics);
    assert_eq!(app.request, reverse);
    app.goto_section(Section::Markings);
    assert_eq!(app.request.locale, Locale::Ru);
    assert_eq!(app.request.input, Input::from("РТ14-2"));
    app.set_ui_language(UiLanguage::ZhCn);
    app.goto_section(Section::Mathematics);
    app.change_direction(Direction::Render);
    assert_eq!(app.request.ui_language, Some(UiLanguage::ZhCn));
    assert_eq!(app.request.input, Input::from(src));
    app.request.input = r"\frac{".into();
    app.goto_section(Section::Numbers);
    app.goto_kind(Kind::Ordinal);
    app.pending.insert("case".into(), "dative".into());
    app.goto_section(Section::Mathematics);
    assert!(app.result.is_err());
    assert_eq!(app.request.input, Input::from(r"\frac{"));
    app.goto_section(Section::Numbers);
    assert_eq!(app.pending["case"], "dative");
}

#[test]
fn phone_controls_preserve_user_input_in_all_languages_and_directions() {
    for (ui, l) in [
        (UiLanguage::RuRu, Locale::Ru),
        (UiLanguage::EnUs, Locale::En),
        (UiLanguage::ZhCn, Locale::Zh),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = Desktop::new(Request::new("007", l, Kind::Code));
        app.set_ui_language(ui);
        click(&ctx, &mut app, ui.option_phone());
        assert!(labels::phone(&app.request));
        assert_eq!(
            app.request.input,
            Input::from(labels::phone_example(l, Direction::Render, Form::Words))
        );
        assert!(
            matches!(&app.result, Ok(Outcome::Complete(a)) if a.text==labels::phone_example(l, Direction::Parse,Form::Words))
        );
        click(&ctx, &mut app, ui.option_code());
        assert!(!labels::phone(&app.request));
        assert_eq!(app.request.input, Input::from("007"));
        app.request.input = "012-03-04".into();
        app.refresh();
        click(&ctx, &mut app, ui.option_phone());
        assert_eq!(app.request.input, Input::from("012-03-04"));
        for form in [Form::Words, Form::Digits, Form::Numeric] {
            app.request.form = form;
            app.refresh();
            for other in [Locale::Ru, Locale::En, Locale::Zh, l] {
                app.change_locale(other);
                let expected = match other {
                    Locale::Ru => ui.phone_groups_hint(),
                    Locale::Zh => ui.phone_one_hint(),
                    _ => ui.phone_zero_hint(),
                };
                let hint = ui.with_current(|| labels::phone_hint(&app.request));
                assert_eq!(hint.contains(expected), form == Form::Words);
            }
            app.change_direction(Direction::Parse);
            assert!(labels::phone(&app.request));
            let sample = app.phone_request();
            assert!(app.quick_examples().contains(&sample));
            for other in [Locale::Zh, Locale::En, Locale::Ru, l] {
                app.change_locale(other);
                assert!(
                    matches!(&app.result, Ok(Outcome::Complete(a)) if a.value=="0120304"),
                    "{:?} {:?}",
                    app.request,
                    app.result
                );
                if other == Locale::Ru && form == Form::Digits {
                    assert_eq!(
                        app.request.input,
                        Input::from("ноль один два ноль три ноль четыре")
                    );
                }
            }
            app.change_direction(Direction::Render);
            assert_eq!(app.request.input, Input::from("012-03-04"));
            assert_eq!(app.request.form, form);
            assert!(labels::phone(&app.request));
        }
        app.goto_section(Section::Numbers);
        app.goto_section(Section::Codes);
        assert!(labels::phone(&app.request));
        assert_eq!(app.request.input, Input::from("012-03-04"));
    }
}

#[test]
fn quick_examples_and_navigation_fit_all_three_interfaces() {
    for (ui, locale) in [
        (UiLanguage::RuRu, Locale::Ru),
        (UiLanguage::EnUs, Locale::En),
        (UiLanguage::ZhCn, Locale::Zh),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = Desktop::new(Request::new("α=30°", locale, Kind::Text));
        app.set_ui_language(ui);
        for &s in Section::ALL {
            app.goto_section(s);
            for &k in s.kinds() {
                app.goto_kind(k);
                for width in [520., 660., 840., 924., 960., 1110.] {
                    let out = frame(&ctx, &mut app, width, vec![]);
                    for &target in Section::ALL {
                        let label = ui.with_current(|| labels::section(target));
                        let pos = has_label(&out, label)
                            .unwrap_or_else(|| panic!("{ui} {width} {label}"));
                        assert!(pos.y < 155., "{ui} {k} {width} {label}");
                    }
                    for shape in &out.shapes {
                        if let Shape::Text(t) = &shape.shape {
                            let r = t.visual_bounding_rect();
                            assert!(
                                r.right() <= width + 2.,
                                "{ui} {k} {width} {r:?} {:?}",
                                t.galley.text()
                            );
                        }
                    }
                }
            }
            for &direction in Direction::ALL {
                if forms(app.request.kind, locale, direction).is_empty() {
                    continue;
                }
                app.change_direction(direction);
                for q in app.quick_examples() {
                    assert_eq!(q.kind.section(), s);
                    assert_eq!(q.direction, direction);
                    let _ = convert(&q).unwrap_or_else(|e| panic!("{q:?}: {e:?}"));
                }
            }
            app.change_direction(Direction::Render);
        }
    }
}

#[test]
fn subscript_example_and_identifier_action_open_a_formula_without_losing_the_name() {
    for (ui, locale) in [
        (UiLanguage::RuRu, Locale::Ru),
        (UiLanguage::EnUs, Locale::En),
        (UiLanguage::ZhCn, Locale::Zh),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut q = Request::new("x_2", locale, Kind::Identifier);
        q.ui_language = Some(ui);
        q.syntax = Some(Syntax::Latex);
        q.context.insert("pronunciation".into(), "letters".into());
        let mut app = Desktop::new(q.clone());
        let examples = app.quick_examples();
        let mut indexed = examples.iter().filter(|q| q.input == Input::from("x_2"));
        let sample = indexed.next().unwrap();
        assert!(indexed.next().is_none());
        assert_eq!(sample.kind, Kind::Expression);
        assert_eq!(sample.syntax, Some(Syntax::Latex));
        let Ok(Outcome::Complete(want)) = convert(sample) else {
            panic!("{sample:?}");
        };
        assert_eq!(want.value, "x₂");
        click(&ctx, &mut app, ui.open_as_subscript());
        assert_eq!(app.request.kind, Kind::Expression);
        assert_eq!(app.request.input, q.input);
        assert_eq!(app.request.context, q.context);
        assert_eq!(app.request.syntax, q.syntax);
        assert!(matches!(&app.result, Ok(Outcome::Complete(output))
            if output.ast == want.ast && output.text == want.text));
        app.goto_kind(Kind::Identifier);
        assert_eq!(app.request, q);
        for literal in ["user_id", r"\mathrm{x\_2}"] {
            app.request.input = literal.into();
            app.refresh();
            let view = frame(&ctx, &mut app, 1110., vec![]);
            assert!(has_label(&view, ui.open_as_subscript()).is_none());
        }
        let name = examples
            .iter()
            .find(|q| q.kind == Kind::Identifier)
            .unwrap();
        assert_eq!(name.input, Input::from("user_id"));
        assert!(matches!(convert(name), Ok(Outcome::Complete(out))
            if out.text == labels::example(Kind::Identifier, locale, Direction::Parse)));
    }
}

#[test]
fn subscript_preview_and_notation_switch_keep_the_index_below_the_base() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    for (input, plain) in [("x_2", "x₂"), ("x_{2}^{3}", "x₂³"), ("x^3_2", "x₂³")] {
        let mut req = Request::new(input, Locale::Ru, Kind::Expression);
        req.syntax = Some(Syntax::Latex);
        let mut app = Desktop::new(req);
        for syntax in [
            Syntax::Latex,
            Syntax::Unicode,
            Syntax::ContentMathml,
            Syntax::Mathml,
            Syntax::Text,
        ] {
            app.switch_syntax(syntax);
            let Ok(Outcome::Complete(output)) = &app.result else {
                panic!("{input} → {syntax:?}");
            };
            if syntax == Syntax::Unicode {
                assert_eq!(app.request.input, Input::from(plain));
            }
            let mut out = ctx.run_ui(RawInput::default(), |ui| {
                preview::show(ui, Kind::Expression, output, false);
            });
            out.textures_delta.clear();
            let x = has_label(&out, "x").unwrap();
            let lower = has_label(&out, "2").unwrap();
            assert!(lower.x > x.x && lower.y > x.y, "{syntax:?} {x:?} {lower:?}");
            if input.contains('3') {
                let upper = has_label(&out, "3").unwrap();
                assert!(upper.x > x.x && upper.y < x.y, "{syntax:?} {x:?} {upper:?}");
            }
        }
        app.switch_syntax(Syntax::Latex);
        assert_eq!(app.request.input, Input::from(input));
        app.change_direction(Direction::Parse);
        app.switch_syntax(Syntax::Unicode);
        assert!(matches!(&app.result, Ok(Outcome::Complete(output)) if output.text == plain));
    }
}

#[test]
fn numeric_example_glyphs_fit_their_clip_rect() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    for (kind, source) in [
        (Kind::Scientific, "1.20e-3"),
        (Kind::Scientific, "12.345e-24"),
        (Kind::Fraction, "3/4"),
        (Kind::MixedFraction, "2 1/2"),
    ] {
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let _ = preview::sample_button(ui, source, kind, false);
        });
        out.textures_delta.clear();
        let mut count = 0;
        for shape in &out.shapes {
            if let Shape::Text(t) = &shape.shape {
                let area = shape.clip_rect.expand(1.);
                let glyph = t.visual_bounding_rect();
                assert!(
                    area.contains_rect(glyph),
                    "{kind} {source} {area:?} {glyph:?} {:?}",
                    t.galley.text()
                );
                count += 1;
            }
        }
        assert!(count >= 2, "{kind}");
    }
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
fn dictionary_editor_is_localized_and_refreshes_open_text() {
    for (ui, locale, expected) in [
        (UiLanguage::RuRu, Locale::Ru, "отдел технического контроля"),
        (UiLanguage::EnUs, Locale::En, "quality control department"),
        (UiLanguage::ZhCn, Locale::Zh, "质量控制部"),
    ] {
        let ctx = egui::Context::default();
        theme::install(&ctx);
        let mut app = Desktop::new(Request::new("ОТК", locale, Kind::Text));
        app.set_ui_language(ui);
        let settle = |a: &mut Desktop| {
            frame(&ctx, a, 1110., vec![]);
            frame(&ctx, a, 1110., vec![])
        };
        let press = |a: &mut Desktop, s: &str| {
            settle(a);
            click(&ctx, a, s);
            settle(a)
        };
        press(&mut app, ui.dict_title());
        press(&mut app, ui.dict_new());
        frame(&ctx, &mut app, 1110., vec![Event::Text("Test".into())]);
        let out = press(&mut app, ui.dict_create());
        assert!(has_label(&out, ui.dict_add()).is_some(), "{ui}");
        press(&mut app, ui.dict_add());
        press(&mut app, ui.dict_fill());
        let out = press(&mut app, ui.dict_preview());
        for value in [
            "отдел технического контроля",
            "quality control department",
            "质量控制部",
        ] {
            assert!(has_label(&out, value).is_some(), "{ui} {value}");
        }
        press(&mut app, ui.dict_save());
        assert!(
            matches!(&app.result, Ok(Outcome::Complete(x)) if x.text==expected),
            "{ui} {:?}",
            app.result
        );
        assert!(
            !json::Draft::from_request(&app.request)
                .text
                .contains("Test")
        );
        press(&mut app, ui.dict_enabled());
        assert!(matches!(&app.result, Ok(Outcome::Complete(x)) if x.text=="ОТК"));
        press(&mut app, ui.dict_enabled());
        press(&mut app, ui.dict_edit());
        press(&mut app, ui.dict_delete());
        press(&mut app, ui.dict_delete());
        assert!(matches!(&app.result, Ok(Outcome::Complete(x)) if x.text=="ОТК"));
        assert_eq!(app.request.input, Input::from("ОТК"));
    }
}

#[test]
fn technical_text_and_unit_lookup_preserve_the_number_and_original_letters() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    app.set_ui_language(UiLanguage::RuRu);
    app.sample(Kind::Marking);
    for (l, reading) in [
        (Locale::Ru, "ВП четырнадцать двенадцать М два"),
        (Locale::Zh, "ВП 十四 十二 М 二"),
        (Locale::En, "ВП fourteen twelve М two"),
    ] {
        app.change_locale(l);
        let Ok(Outcome::Complete(output)) = &app.result else {
            panic!()
        };
        assert_eq!(output.text, reading);
        assert_eq!(output.value, "ВП14-12М2");
    }
    app.sample(Kind::Unit);
    app.request.input = "002.50 km/h".into();
    app.refresh();
    click(&ctx, &mut app, UiLanguage::RuRu.unit_dictionary());
    frame(&ctx, &mut app, 1110., vec![]);
    let out = frame(
        &ctx,
        &mut app,
        1110.,
        vec![Event::Text("киловатт".to_owned())],
    );
    assert!(has_label(&out, "kilowatt").is_some());
    click(&ctx, &mut app, "kW");
    assert_eq!(app.request.input, Input::from("002.50 kW"));
    assert!(matches!(&app.result, Ok(Outcome::Complete(x)) if x.value=="002.50 kW"));
    app.change_direction(Direction::Parse);
    app.select_unit("Ω");
    assert_eq!(app.request.input, Input::from("two ohms"));
    assert!(matches!(&app.result, Ok(Outcome::Complete(x)) if x.value=="2 Ω"));
}

#[test]
fn formula_examples_keep_the_source_when_reading_and_evaluating() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    for (locale, ui) in [
        (Locale::Ru, UiLanguage::RuRu),
        (Locale::En, UiLanguage::EnUs),
        (Locale::Zh, UiLanguage::ZhCn),
    ] {
        let mut app = Desktop::new(Request::new("1", locale, Kind::Expression));
        app.set_ui_language(ui);
        app.request.form = Form::Evaluate;
        for &syntax in Syntax::ALL {
            app.switch_syntax(syntax);
            for sample in gallery::SAMPLES {
                let (src, bindings) = (sample.source, sample.bindings);
                app.formula_sample(src, bindings);
                let expected = app.result.clone();
                let Ok(Outcome::Complete(a)) = &expected else {
                    panic!("{src} {syntax} {expected:?}")
                };
                assert_eq!(app.request.syntax, Some(syntax));
                assert_eq!(app.request.locale, locale);
                assert_eq!(app.request.ui_language, Some(ui));
                app.change_direction(Direction::Parse);
                let Ok(Outcome::Complete(b)) = &app.result else {
                    panic!("{src} {syntax} {:?} {:?}", app.request, app.result)
                };
                assert_eq!(a.ast, b.ast, "{src} {syntax}");
                assert_eq!(a.text, b.text, "{src} {syntax}");
                app.change_direction(Direction::Render);
                assert_eq!(app.result, expected);
                if syntax == Syntax::Unicode {
                    for width in [520., 1110.] {
                        let out = frame(&ctx, &mut app, width, vec![]);
                        assert!(has_label(&out, ui.input_notation()).is_some());
                        if width == 1110. {
                            assert!(
                                has_label(&out, ui.formula_examples()).is_some(),
                                "{src} {locale}"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn gallery_cards_fit_and_keep_the_original_macro_or_xml() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    for &language in UiLanguage::ALL {
        let mut app = Desktop::default();
        app.goto_section(Section::Mathematics);
        app.set_ui_language(language);
        frame(&ctx, &mut app, 1110., vec![]);
        click(&ctx, &mut app, language.formula_examples());
        assert!(app.gallery_open);
        for width in [520., 796., 1110.] {
            for group in 0..5 {
                app.gallery_group = group;
                frame(&ctx, &mut app, width, vec![]);
                let out = frame(&ctx, &mut app, width, vec![]);
                let samples = &gallery::SAMPLES[group * 6..group * 6 + 6];
                for sample in samples {
                    let name = (sample.title)(language);
                    let Some(pos) = has_label(&out, name) else {
                        assert!(width < 600., "{language} {width} {name}");
                        continue;
                    };
                    assert!(pos.x > 0. && pos.x < width, "{name} {pos:?}");
                    if width >= 796. {
                        // The last formula and both limits must fit above the
                        // scroll clip, even on the first opening of a tab.
                        let area = out
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                Shape::Text(t) if t.galley.text() == name => Some(s.clip_rect),
                                _ => None,
                            })
                            .unwrap();
                        assert!(
                            area.contains(pos + vec2(0., 104.)),
                            "{width} {name} {pos:?} {area:?}"
                        );
                    }
                }
            }
        }
        let original = gallery::SAMPLES[24].source;
        click(&ctx, &mut app, language.gallery_macro());
        assert!(!app.gallery_open);
        assert_eq!(app.request.input, original.into());
        app.switch_syntax(Syntax::ContentMathml);
        app.request.form = Form::Evaluate;
        app.request.locale = Locale::En;
        app.refresh();
        assert!(matches!(&app.result, Ok(Outcome::Complete(a)) if a.value=="49"));
        app.switch_syntax(Syntax::Latex);
        assert_eq!(app.request.input, original.into());
        click(&ctx, &mut app, language.formula_examples());
        frame(&ctx, &mut app, 1110., vec![]);
        click(&ctx, &mut app, language.gallery_strict());
        assert_eq!(app.request.input, gallery::SAMPLES[28].source.into());
        assert_eq!(app.request.syntax, Some(Syntax::ContentMathml));
        assert!(matches!(&app.result, Ok(Outcome::Complete(a)) if a.value=="5"));
    }
}

#[test]
fn profile_changes_invalidate_only_derived_content() {
    let src = r"\newcommand{\sq}[1]{{#1}^2}\int_0^1\sq{x}\,dx";
    let mut q = Request::new(src, Locale::Ru, Kind::Expression);
    q.form = Form::Evaluate;
    q.syntax = Some(Syntax::Latex);
    let mut app = Desktop::new(q);
    app.switch_syntax(Syntax::ContentMathml);
    assert!(matches!(&app.request.input,Input::Text(s) if s.contains("<int/>")));
    app.switch_syntax(Syntax::Unicode);
    app.request
        .context
        .insert("content_profile".into(), "strict".into());
    app.switch_syntax(Syntax::ContentMathml);
    assert!(matches!(&app.request.input,Input::Text(s) if s.contains(">defint</csymbol>")));
    assert!(
        matches!(&app.result, Ok(Outcome::Complete(a)) if a.value=="1/3" && a.evaluation.as_ref().unwrap().notation.content_mathml.contains(">divide</csymbol>"))
    );
    app.switch_syntax(Syntax::Latex);
    assert_eq!(app.request.input, src.into());
    app.formula_sample(gallery::SAMPLES[24].source, "");
    app.switch_syntax(Syntax::ContentMathml);
    assert!(matches!(&app.request.input,Input::Text(s) if s.contains(">power</csymbol>")));
    app.change_direction(Direction::Parse);
    app.change_direction(Direction::Render);
    assert_eq!(app.request.context["content_profile"], "strict");
}

#[test]
fn unavailable_direction_does_not_change_the_current_task() {
    let mut app = Desktop::new(Request::new("007", Locale::Demo, Kind::Code));
    app.set_ui_language(UiLanguage::ZhCn);
    let original = app.request.clone();
    app.change_direction(Direction::Parse);
    assert_eq!(app.request.ui_language, Some(UiLanguage::ZhCn));
    assert_eq!(app.request, original);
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
    app.goto_section(Section::Mathematics);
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
    assert!(matches!(&app.result,Ok(Outcome::Complete(data)) if data.text==r"\sqrt{x^{2}+1}"));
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
    click(&ctx, &mut app, "Числа");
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
    app.goto_section(Section::Mathematics);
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
fn each_reading_language_keeps_the_value_of_the_other_languages_examples() {
    for &locale in Locale::ALL {
        let start = Desktop::new(Request::new("0", locale, Kind::Integer));
        for &kind in Kind::ALL {
            if forms(kind, locale, Direction::Render).is_empty() {
                continue;
            }
            let mut q = start.example_request(kind);
            if locale == Locale::Ru && kind == Kind::Ordinal {
                q.context.insert("case".into(), "dative".into());
                q.context.insert("gender".into(), "feminine".into());
            }
            let Ok(Outcome::Complete(source)) = convert(&q) else {
                panic!("{q:?}")
            };
            let mut app = Desktop::new(q.clone());
            for other in [Locale::Ru, Locale::En, Locale::Zh, locale] {
                app.change_locale(other);
                if other == Locale::Ru && kind == Kind::Ordinal && locale != Locale::Ru {
                    assert!(matches!(app.result, Ok(Outcome::NeedsContext { .. })));
                    app.request
                        .context
                        .insert("profile".into(), "citation".into());
                    app.refresh();
                }
                assert!(
                    matches!(&app.result, Ok(Outcome::Complete(out)) if out.value == source.value),
                    "{locale} {kind} {:?} → {:?} {:?}",
                    q.input,
                    app.request,
                    app.result
                );
            }
            assert_eq!(app.request, q);
        }
    }
}

#[test]
fn reading_language_preserves_numeric_values_and_spelling() {
    for (l, kind, raw, canonical) in [
        (Locale::Ru, Kind::Decimal, "1,234", "1.234"),
        (Locale::Ru, Kind::Decimal, "+001,20", "+001.20"),
        (Locale::En, Kind::Integer, "1,234", "1234"),
        (Locale::Ru, Kind::Currency, "1 250,45 ₽", "1250.45 RUB"),
        (Locale::En, Kind::Currency, "$1,250.45", "1250.45 USD"),
        (Locale::Zh, Kind::Currency, "¥1250.45", "1250.45 CNY"),
        (Locale::Ru, Kind::Percent, "-1,5%", "-1.5%"),
        (Locale::Ru, Kind::Scientific, "1,20e-3", "1.20e-3"),
        (Locale::Ru, Kind::Unit, "1,5 kg", "1.5 kg"),
        (Locale::Ru, Kind::Time, "8:05", "08:05"),
        (Locale::En, Kind::Date, "2024-02-29", "2024-02-29"),
        (Locale::Zh, Kind::Ratio, "21:22", "21:22"),
    ] {
        let mut app = Desktop::new(Request::new(raw, l, kind));
        for dir in [Direction::Render, Direction::Parse] {
            app.change_direction(dir);
            for other in [Locale::Ru, Locale::En, Locale::Zh, l] {
                app.change_locale(other);
                assert!(
                    matches!(&app.result, Ok(Outcome::Complete(x)) if x.value==canonical),
                    "{dir:?} {l} {raw} {:?} {:?}",
                    app.request,
                    app.result
                );
            }
        }
        app.change_direction(Direction::Render);
        assert_eq!(app.request.input, Input::from(raw));
    }
}

#[test]
fn language_keeps_the_clock_and_currency_fields_but_forgets_edited_spellings() {
    for (kind, raw, fields, expected) in [
        (
            Kind::Time,
            "14:05",
            vec![("clock", "h12"), ("timezone", "+03:00")],
            "14:05+03:00",
        ),
        (
            Kind::Currency,
            "0,05",
            vec![("currency", "EUR")],
            "0.05 EUR",
        ),
        (
            Kind::Date,
            "03/04/2025",
            vec![("date_order", "mdy")],
            "2025-03-04",
        ),
    ] {
        let mut q = Request::new(raw, Locale::Ru, kind);
        for (k, v) in fields {
            q.context.insert(k.into(), v.into());
        }
        let mut app = Desktop::new(q.clone());
        app.change_direction(Direction::Parse);
        for l in [Locale::En, Locale::Zh, Locale::Ru] {
            app.change_locale(l);
            assert_eq!(app.request.context, q.context);
            assert!(
                matches!(&app.result,Ok(Outcome::Complete(x)) if x.value==expected),
                "{:?} {:?}",
                app.request,
                app.result
            );
        }
        app.change_direction(Direction::Render);
        assert_eq!(app.request, q);
    }
    let mut app = Desktop::new(Request::new("1,234", Locale::Ru, Kind::Decimal));
    app.change_locale(Locale::En);
    app.goto_section(Section::Codes);
    app.goto_section(Section::Numbers);
    app.change_locale(Locale::Ru);
    assert_eq!(app.request.input, Input::from("1,234"));
    app.change_locale(Locale::En);
    app.request.input = "42.50".into();
    app.change_locale(Locale::Ru);
    assert_eq!(app.request.input, Input::from("42.50"));
    app.change_direction(Direction::Parse);
    app.request.input = "незавершённый текст".into();
    app.change_locale(Locale::En);
    assert_eq!(app.request.input, Input::from("незавершённый текст"));
}

#[test]
fn reading_language_changes_keep_the_formula_and_bindings() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::new(Request::new("1", Locale::Ru, Kind::Expression));
    app.formula_sample("f′(2)", "f(t)=t^3");
    let original = app.request.clone();
    app.change_direction(Direction::Parse);
    for locale in [Locale::Zh, Locale::En, Locale::Ru] {
        let last = app.request.input.clone();
        click(&ctx, &mut app, locale.native_name());
        assert_eq!(app.request.locale, locale);
        assert_ne!(app.request.input, last);
        assert_eq!(app.request.context, original.context);
        assert!(matches!(&app.result, Ok(Outcome::Complete(data)) if data.value == "12"));
    }
    app.change_direction(Direction::Render);
    assert_eq!(app.request, original);
    app.change_locale(Locale::En);
    assert_eq!(app.request.context, original.context);
    app.change_direction(Direction::Parse);
    app.request.input = "a custom draft".into();
    app.change_locale(Locale::Zh);
    assert_eq!(app.request.input, Input::from("a custom draft"));
}

#[test]
fn preview_and_copy_computed_answers() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    app.goto_section(Section::Mathematics);
    app.set_ui_language(UiLanguage::RuRu);
    app.request.form = Form::Evaluate;
    app.formula_sample("∫₀¹ x² dx", "");
    let Ok(Outcome::Complete(a)) = app.result.clone() else {
        panic!()
    };
    let e = a.evaluation.unwrap();
    assert_eq!(e.notation.latex, r"\frac{1}{3}");
    click(&ctx, &mut app, "Ответ");
    assert!(app.show_answer);
    let copied = click(&ctx, &mut app, "Скопировать чтение");
    assert!(
        copied
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,OutputCommand::CopyText(s) if Some(s)==e.words.as_ref()))
    );
    let out = frame(&ctx, &mut app, 1110., vec![]);
    let pos = out
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            Shape::Text(t)
                if t.galley.text() == "LaTeX" && t.visual_bounding_rect().center().x > 555. =>
            {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        })
        .unwrap();
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        &ctx,
        &mut app,
        1110.,
        vec![Event::PointerMoved(pos), button(true)],
    );
    let copied = frame(&ctx, &mut app, 1110., vec![button(false)]);
    assert!(
        copied
            .platform_output
            .commands
            .iter()
            .any(|c| matches!(c,OutputCommand::CopyText(s) if *s==e.notation.latex))
    );
}

#[test]
fn copy_four_formats_and_preserve_invalid_drafts() {
    let ctx = egui::Context::default();
    theme::install(&ctx);
    let mut app = Desktop::default();
    app.goto_section(Section::Mathematics);
    let Ok(Outcome::Complete(a)) = app.result.clone() else {
        panic!()
    };
    let n = a.notation.unwrap();
    for (label, expected) in [
        ("LaTeX", n.latex),
        ("MathML", n.mathml),
        ("Unicode", n.unicode),
        ("Content", n.content_mathml),
    ] {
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

#[test]
fn switching_direction_reuses_exact_unit_boundaries() {
    for (l, s, canonical) in [
        (Locale::Zh, "2 км", "2 km"),
        (Locale::Zh, "2000 m", "2000 m"),
        (Locale::Ru, "5 кВт/см²", "5 kW/cm²"),
        (Locale::En, "2 µA/mm²", "2 µA/mm²"),
    ] {
        let mut app = Desktop::new(Request::new(s, l, Kind::Unit));
        app.change_direction(Direction::Parse);
        assert!(
            matches!(&app.result, Ok(Outcome::Complete(x)) if x.value==canonical),
            "{l} {s} {:?}",
            app.result
        );
        app.change_direction(Direction::Render);
        assert_eq!(app.request.input, Input::from(s));
    }
}
