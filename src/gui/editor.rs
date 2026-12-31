use super::*;
use crate::FieldRequest;

pub(super) fn field_input(ui: &mut Ui, ctx: &mut Fields, field: &FieldRequest, id: &str) -> bool {
    let p = colors(ui);
    let key = field.field.as_str();
    let default = if key == "content_profile" {
        "standard"
    } else {
        ""
    };
    let mut value = ctx.get(key).cloned().unwrap_or_else(|| default.into());
    let old = value.clone();
    ui.label(bold(labels::label(key), 14., p.muted))
        .on_hover_text(&field.reason);
    if key == "macros" {
        ui.add(
            TextEdit::multiline(&mut value)
                .id_salt((id, key))
                .font(FontId::monospace(15.))
                .desired_rows(2)
                .char_limit(limits::MACRO_BYTES + 1)
                .desired_width(f32::INFINITY)
                .hint_text(field.examples.first().cloned().unwrap_or_default()),
        );
    } else if field.allowed.is_empty() {
        ui.add(
            TextEdit::singleline(&mut value)
                .id_salt((id, key))
                .char_limit(limits::FIELD_BYTES + 1)
                .desired_width(f32::INFINITY)
                .hint_text(field.examples.first().cloned().unwrap_or_default()),
        );
    } else {
        ComboBox::from_id_salt((id, key))
            .width(ui.available_width())
            .selected_text(if value.is_empty() {
                crate::tr().choose()
            } else {
                labels::label(&value)
            })
            .show_ui(ui, |ui| {
                if default.is_empty() {
                    ui.selectable_value(&mut value, String::new(), crate::tr().unspecified());
                }
                for opt in &field.allowed {
                    ui.selectable_value(&mut value, opt.clone(), labels::label(opt));
                }
            });
    }
    if value == old {
        return false;
    }
    if value == default {
        ctx.remove(key);
    } else {
        ctx.insert(key.into(), value.clone());
    }
    if key == "case" && value != "accusative" {
        ctx.remove("animacy");
    }
    if key == "number" && value == "plural" {
        ctx.remove("gender");
    }
    true
}

impl Desktop {
    fn kind_picker(&mut self, ui: &mut Ui, kinds: &[Kind]) {
        let t = crate::tr();
        let p = colors(ui);
        let q = &mut self.request;
        if q.kind == Kind::Code {
            ui.label(bold(t.field_purpose(), 14., p.muted));
            let mut phone = labels::phone(q);
            let width = ((ui.available_width() - 12.) / 2.).min(110.);
            if segment(
                ui,
                &mut phone,
                &[(false, t.option_code()), (true, t.option_phone())],
                width,
            ) {
                let default_input = matches!(&q.input, Input::Text(s) if s.is_empty() || s == labels::request_example(q));
                if phone {
                    q.context.insert("purpose".into(), "phone".into());
                } else {
                    q.context.remove("purpose");
                }
                if default_input {
                    q.input = labels::request_example(q).into();
                }
                ui.ctx().request_repaint();
            }
            return;
        }
        let mut kind = q.kind;
        ui.label(bold(t.input_type_label(), 14., p.muted));
        ComboBox::from_id_salt("kind")
            .width(ui.available_width())
            .height(380.)
            .selected_text(labels::kind(kind))
            .show_ui(ui, |ui| {
                for &k in kinds {
                    ui.selectable_value(&mut kind, k, labels::kind(k));
                }
            });
        if kind != q.kind {
            self.goto_kind(kind);
            ui.ctx().request_repaint();
        }
    }

    fn form_picker(&mut self, ui: &mut Ui) {
        let t = crate::tr();
        let q = &mut self.request;
        let choices = forms(q.kind, q.locale, q.direction);
        if choices.len() < 2 {
            return;
        }
        let old_form = q.form;
        let phone = labels::phone(q);
        let old_example = labels::request_example(q);
        if q.kind == Kind::Marking {
            let p = colors(ui);
            ui.horizontal_wrapped(|ui| {
                ui.label(bold(t.reading(), 14., p.muted));
                segment(
                    ui,
                    &mut q.form,
                    &[
                        (Form::Words, t.grouped_numbers()),
                        (Form::Digits, t.form_digits()),
                    ],
                    110.,
                );
            });
        } else {
            let title = if phone && q.direction == Direction::Render {
                t.phone_reading()
            } else if q.direction == Direction::Parse {
                t.input_form()
            } else {
                t.output_form()
            };
            ui.label(bold(title, 14., colors(ui).muted));
            let grouped = phone && q.locale == Locale::Ru;
            let label = |form| {
                if grouped && form == Form::Words {
                    t.grouped_numbers()
                } else {
                    labels::form(form)
                }
            };
            ComboBox::from_id_salt("form")
                .width(ui.available_width())
                .height(380.)
                .selected_text(label(q.form))
                .show_ui(ui, |ui| {
                    for f in choices {
                        ui.selectable_value(&mut q.form, f, label(f));
                    }
                });
        }
        if old_form != q.form {
            if phone
                && q.direction == Direction::Parse
                && matches!(&q.input, Input::Text(s) if s == old_example)
            {
                q.input = labels::request_example(q).into();
            }
            if matches!(q.form, Form::Ordinal | Form::Mixed) {
                q.syntax = None;
            }
            let valid = context_fields(q.kind, q.locale, q.form);
            q.context
                .retain(|key, _| valid.iter().any(|f| f.field == *key));
        }
    }

    fn selectors(&mut self, ui: &mut Ui) {
        let q = &self.request;
        let kinds: Vec<_> = q
            .kind
            .section()
            .kinds()
            .iter()
            .copied()
            .filter(|&k| !forms(k, q.locale, q.direction).is_empty())
            .collect();
        let purpose = q.kind == Kind::Code
            && context_fields(q.kind, q.locale, q.form)
                .iter()
                .any(|f| f.field == "purpose");
        if kinds.len() < 2 && !purpose {
            self.form_picker(ui);
        } else if forms(q.kind, q.locale, q.direction).len() < 2 {
            self.kind_picker(ui, &kinds);
        } else {
            ui.columns(2, |cols| {
                self.kind_picker(&mut cols[0], &kinds);
                self.form_picker(&mut cols[1]);
            });
        }
    }

    fn advanced(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let q = &mut self.request;
        let mut fields = context_fields(q.kind, q.locale, q.form);
        fields.retain(|f| f.field != "purpose");
        if fields.is_empty() {
            return;
        }
        let caption = if self.settings {
            crate::tr().hide_context()
        } else if q.context.is_empty() {
            crate::tr().set_context()
        } else {
            crate::tr().edit_context()
        };
        ui.horizontal(|ui| {
            if link(ui, caption) {
                self.settings = !self.settings;
            }
            if !q.context.is_empty() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link(ui, crate::tr().reset()) {
                        q.context.clear();
                    }
                });
            }
        });
        if self.settings {
            let (macros, rest): (Vec<_>, Vec<_>) = fields.iter().partition(|f| f.field == "macros");
            for pair in rest.chunks(2) {
                ui.columns(2, |cols| {
                    for (field, ui) in pair.iter().zip(cols) {
                        field_input(ui, &mut q.context, field, "context");
                    }
                });
            }
            for field in macros {
                field_input(ui, &mut q.context, field, "context");
            }
        } else if !q.context.is_empty() {
            let values = q
                .context
                .iter()
                .map(|(k, v)| {
                    if k == "macros" {
                        labels::label(k).to_string()
                    } else {
                        format!("{} · {}", labels::label(k), labels::label(v))
                    }
                })
                .collect::<Vec<_>>()
                .join("   ");
            ui.label(text(values, 13., p.muted));
        }
    }

    pub(super) fn editor(&mut self, ui: &mut Ui, min: f32) -> f32 {
        let p = colors(ui);
        let width = ui.available_width();
        let card = surface(p, p.panel);
        let margin = card.total_margin().sum();
        let response = card.show(ui, |ui| {
            ui.set_width((width - margin.x).max(200.));
            ui.set_min_height(min);
            ui.spacing_mut().item_spacing = vec2(12., 5.);
            let q = &mut self.request;
            let reverse = q.direction == Direction::Parse;
            ui.horizontal(|ui| {
                ui.label(bold(
                    if reverse {
                        crate::tr().input_words()
                    } else {
                        crate::tr().input_notation()
                    },
                    19.,
                    p.ink,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link(ui, crate::tr().clear()) {
                        q.input = String::new().into();
                        q.float = None;
                    }
                    if link(ui, "JSON") {
                        self.draft = Some(json::Draft::from_request(q));
                    }
                });
            });
            ui.add_space(4.);
            self.selectors(ui);
            let q = &mut self.request;
            let reverse = q.direction == Direction::Parse;
            let markup = q.kind.supports_notation()
                && matches!(q.input, Input::Text(_))
                && !matches!(q.form, Form::Ordinal | Form::Mixed);
            let current = Self::active_syntax(q);
            if markup && !(reverse && q.form == Form::Evaluate) {
                let mut syntax = current;
                ui.horizontal(|ui| {
                    if ui.available_width() >= 427. {
                        ui.label(bold(
                            if reverse {
                                crate::tr().output_label()
                            } else {
                                crate::tr().notation_label()
                            },
                            14.,
                            p.muted,
                        ));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().button_padding.x = 6.;
                            segment(
                                ui,
                                &mut syntax,
                                &[
                                    (Syntax::Latex, "LaTeX"),
                                    (Syntax::Mathml, "MathML"),
                                    (Syntax::ContentMathml, "Content"),
                                    (Syntax::Unicode, "Unicode"),
                                    (Syntax::Text, crate::tr().text_label()),
                                ],
                                60.,
                            );
                        });
                    });
                });
                if syntax != current {
                    self.switch_syntax(syntax);
                    ui.ctx().request_repaint();
                }
            }
            let q = &mut self.request;
            let source_syntax = Self::active_syntax(q);
            let xml = markup && !reverse && source_syntax.xml();
            let tex = markup && !reverse && source_syntax == Syntax::Latex;
            let example = if xml && source_syntax == Syntax::ContentMathml {
                "<math><apply><plus/><cn>2</cn><cn>3</cn></apply></math>"
            } else if xml {
                "<math><mn>2</mn><mo>+</mo><mn>3</mn></math>"
            } else if q.kind == Kind::Expression && !reverse && !tex {
                "sqrt(x^2+1)"
            } else {
                labels::request_example(q)
            };
            let long_text = matches!(q.kind, Kind::Text | Kind::Marking);
            if let Input::Text(raw) = &mut q.input {
                let font = if xml {
                    FontId::monospace(15.)
                } else if tex {
                    FontId::monospace(if raw.chars().count() > 40 { 17. } else { 22. })
                } else {
                    FontId::proportional(if raw.chars().count() > 40 || reverse {
                        19.
                    } else {
                        29.
                    })
                };
                let border = Frame::new()
                    .inner_margin(14)
                    .corner_radius(10)
                    .fill(p.paper)
                    .stroke(Stroke::new(1., p.line));
                border.show(ui, |ui| {
                    let width = ui.available_width();
                    ui.set_width(width);
                    ScrollArea::vertical()
                        .id_salt(("source_area", q.kind, q.direction))
                        .auto_shrink([false, false])
                        .max_height(if long_text {
                            165.
                        } else if xml {
                            82.
                        } else {
                            75.
                        })
                        .show(ui, |ui| {
                            let response = ui.add(
                                TextEdit::multiline(raw)
                                    .id_salt(("raw", q.kind, q.direction))
                                    .desired_width(width)
                                    .desired_rows(if long_text || xml { 4 } else { 2 })
                                    .hint_text(crate::tr().example_hint(example))
                                    .font(font)
                                    .text_color(p.ink)
                                    .frame(Frame::NONE)
                                    .char_limit(limits::INPUT_BYTES + 1),
                            );
                            if response.changed()
                                && markup
                                && !reverse
                                && ui.input(|i| {
                                    i.events.iter().any(|e| matches!(e, Event::Paste(_)))
                                })
                            {
                                q.syntax = None;
                            }
                        });
                });
            } else {
                json::typed_input(ui, q);
            }
            ui.add_space(5.);
            if !matches!(
                q.kind,
                Kind::Time
                    | Kind::Date
                    | Kind::Identifier
                    | Kind::Code
                    | Kind::Ordinal
                    | Kind::Marking
            ) {
                ui.horizontal(|ui| {
                    ui.label(bold(crate::tr().reading(), 14., p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.horizontal(|ui| {
                            segment(
                                ui,
                                &mut q.mode,
                                &[
                                    (Mode::Source, crate::tr().as_written()),
                                    (Mode::Value, crate::tr().as_value()),
                                ],
                                104.,
                            );
                        });
                    });
                });
                ui.label(text(
                    if q.mode == Mode::Source {
                        crate::tr().zeros_kept()
                    } else {
                        crate::tr().zeros_removed()
                    },
                    14.,
                    p.muted,
                ));
            }
            if q.kind == Kind::Identifier
                && !reverse
                && !xml
                && matches!(&q.input, Input::Text(s) if crate::expression::index_spelling(s))
            {
                if link(ui, crate::tr().open_as_subscript()) {
                    let mut next = q.clone();
                    next.kind = Kind::Expression;
                    self.open_request(next);
                    ui.ctx().request_repaint();
                    return;
                }
            } else if matches!(
                q.kind,
                Kind::Date | Kind::Time | Kind::Identifier | Kind::Ordinal
            ) {
                ui.label(text(crate::tr().example_input(example), 15., p.muted));
            }
            if q.kind == Kind::Code {
                let phone = labels::phone(q);
                let hint = if reverse {
                    crate::tr().example_input(example)
                } else if phone {
                    labels::phone_hint(q)
                } else {
                    crate::tr().code_hint().into()
                };
                ui.label(text(hint, 15., p.muted));
            }
            if q.kind == Kind::Text {
                ui.label(text(crate::tr().text_hint(), 15., p.muted));
            }
            if q.kind == Kind::Marking {
                ui.label(text(crate::tr().marking_hint(), 15., p.muted));
            }
            if !q.dictionaries.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(text(crate::tr().dict_inline(), 14., p.muted));
                    if link(ui, crate::tr().dict_local()) {
                        q.dictionaries.clear();
                    }
                });
            }
            self.advanced(ui);
        });
        response.response.rect.height() - margin.y
    }
}
