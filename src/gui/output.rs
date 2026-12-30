use super::*;
use crate::{ErrorCode, Output};

fn action(label: &str) -> Button<'static> {
    Button::new(bold(label, 16., WHITE))
        .fill(ACTION)
        .stroke(Stroke::NONE)
        .corner_radius(10)
        .min_size(vec2(165., 42.))
}

impl Desktop {
    fn title(&mut self, ui: &mut Ui, name: &str, dark: bool) {
        let p = colors(ui);
        ui.horizontal(|ui| {
            ui.label(bold(name, 19., if dark { WHITE } else { p.ink }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let color = if dark { SOFT } else { p.accent };
                if ui
                    .add(Button::new(bold(crate::tr().details(), 14., color)).frame(false))
                    .on_hover_text(crate::tr().details_hint())
                    .clicked()
                {
                    self.details = true;
                }
            });
        });
    }

    fn result_card(&mut self, ui: &mut Ui, data: &Output, min: f32) {
        let p = colors(ui);
        self.title(ui, crate::tr().result(), true);
        ui.add_space(5.);
        let y = ui.cursor().min.y;
        if let Some(evaluation) = &data.evaluation {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                for (value, label) in [
                    (false, crate::tr().source_formula()),
                    (true, crate::tr().computed_answer()),
                ] {
                    let active = self.show_answer == value;
                    let button =
                        Button::new(bold(label, 14., if active { p.result } else { SOFT }))
                            .fill(if active {
                                MINT
                            } else {
                                Color32::from_white_alpha(12)
                            })
                            .stroke(Stroke::NONE)
                            .corner_radius(8)
                            .min_size(vec2(90., 28.));
                    if ui.add(button).clicked() {
                        self.show_answer = value;
                        self.copied = None;
                    }
                }
                if let Some(words) = &evaluation.words {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = crate::tr().copy_reading();
                        let short = if ui.available_width() < 155. {
                            "⧉"
                        } else {
                            label
                        };
                        if ui
                            .add(Button::new(text(short, 14., MINT)).frame(false))
                            .on_hover_text(label)
                            .clicked()
                        {
                            ui.ctx().copy_text(words.clone());
                        }
                    });
                }
            });
        }
        let chosen = data.evaluation.as_ref().filter(|_| self.show_answer);
        let notation = chosen.map(|v| &v.notation).or(data.notation.as_ref());
        let preview_height =
            ui.cursor().min.y - y + preview::show(ui, self.request.kind, data, self.show_answer);
        let code = self.request.form.notation().is_some()
            || self.request.direction == Direction::Parse
                && self.request.form != Form::Evaluate
                && self.request.syntax.is_some_and(|s| s != Syntax::Text);
        let height = (min - 107. - preview_height).max(100.);
        ScrollArea::vertical()
            .id_salt("output")
            .auto_shrink([false, false])
            .max_height(height)
            .show(ui, |ui| {
                let len = data.text.chars().count();
                let size: f32 = if len > 160 {
                    18.
                } else if len > 55
                    || len > 27
                        && matches!(
                            self.request.kind,
                            Kind::Marking | Kind::Text | Kind::Code | Kind::Unit
                        )
                {
                    24.
                } else {
                    29.
                };
                let result = if code {
                    text(&data.text, 16., WHITE).monospace()
                } else {
                    bold(
                        &data.text,
                        if preview_height > 0. {
                            size.min(22.)
                        } else {
                            size
                        },
                        WHITE,
                    )
                };
                ui.add(Label::new(result).wrap().selectable(true));
                if let Some(words) = data.evaluation.as_ref().and_then(|v| v.words.as_deref()) {
                    ui.add(Label::new(text(words, 16., SOFT)).wrap().selectable(true));
                }
                for alt in &data.alternatives {
                    ui.add_space(10.);
                    ui.add(Label::new(text(&alt.label, 14., SOFT)).wrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            Label::new(text(&alt.text, 17., WHITE))
                                .wrap()
                                .selectable(true),
                        );
                        if ui
                            .add(
                                Button::new(text(crate::tr().copy_variant(), 13., MINT))
                                    .frame(false),
                            )
                            .clicked()
                        {
                            ui.ctx().copy_text(alt.text.clone());
                        }
                    });
                }
            });
        ui.add_space(8.);
        let now = ui.input(|i| i.time);
        let copied = self.copied.is_some_and(|t| t + 1.6 > now);
        let compact = ui.available_width() < 582.;
        let narrow = ui.available_width() < 423.;
        ui.horizontal(|ui| {
            if compact {
                ui.spacing_mut().button_padding.x = 6.;
                ui.spacing_mut().item_spacing.x = 6.;
            }
            let copied_main = copied && self.copied_syntax.is_none();
            let b = Button::new(bold(
                if copied_main {
                    crate::tr().copied()
                } else {
                    crate::tr().copy()
                },
                if narrow { 14. } else { 16. },
                p.result,
            ))
            .fill(if copied_main { MINT } else { WHITE })
            .stroke(Stroke::NONE)
            .min_size(vec2(
                if narrow {
                    72.
                } else if compact {
                    100.
                } else {
                    136.
                },
                42.,
            ))
            .corner_radius(10);
            if ui
                .add(b)
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                ui.ctx().copy_text(data.text.clone());
                self.copied = Some(now);
                self.copied_syntax = None;
                ui.ctx().request_repaint_after_secs(1.7);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(n) = notation {
                    ui.spacing_mut().item_spacing.x = if narrow { 3. } else { 6. };
                    if narrow {
                        ui.spacing_mut().button_padding.x = 3.;
                    }
                    for (syntax, name, source) in [
                        (Syntax::Unicode, "Unicode", &n.unicode),
                        (Syntax::ContentMathml, "Content", &n.content_mathml),
                        (Syntax::Mathml, "MathML", &n.mathml),
                        (Syntax::Latex, "LaTeX", &n.latex),
                    ] {
                        let done = copied && self.copied_syntax == Some(syntax);
                        let b = if done {
                            Button::new(bold("✓", 14., p.result))
                        } else if compact {
                            Button::new(bold(name, if narrow { 12. } else { 14. }, WHITE))
                        } else {
                            Button::new((copy_icon(), bold(name, 14., WHITE))).gap(6.)
                        };
                        let b = b
                            .min_size(vec2(
                                if narrow {
                                    50.
                                } else if compact {
                                    68.
                                } else {
                                    99.
                                },
                                40.,
                            ))
                            .corner_radius(10)
                            .fill(if done {
                                MINT
                            } else {
                                Color32::from_white_alpha(12)
                            })
                            .stroke(Stroke::new(1., Color32::from_white_alpha(70)));
                        if ui
                            .push_id(("copy", syntax), |ui| ui.add(b))
                            .inner
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(crate::tr().copy_notation(
                                if syntax == Syntax::ContentMathml {
                                    "Content MathML"
                                } else {
                                    name
                                },
                            ))
                            .clicked()
                        {
                            ui.ctx().copy_text(source.clone());
                            self.copied = Some(now);
                            self.copied_syntax = Some(syntax);
                            ui.ctx().request_repaint_after_secs(1.7);
                        }
                    }
                } else {
                    ui.label(text(self.request.locale.as_str(), 14., SOFT));
                }
            });
        });
    }

    fn clarification(&mut self, ui: &mut Ui, fields: &[crate::FieldRequest]) {
        let p = colors(ui);
        self.title(ui, crate::tr().clarify(), false);
        for f in fields {
            ui.label(text(&f.reason, 15., p.muted));
            editor::field_input(ui, &mut self.pending, f, "ask");
        }
        ui.add_space(8.);
        let ready = fields.iter().all(|f| self.pending.contains_key(&f.field));
        if ui.add_enabled(ready, action(crate::tr().apply())).clicked() {
            self.request.context.append(&mut self.pending);
            self.refresh();
            ui.ctx().request_repaint();
        }
    }

    fn diagnostic(&mut self, ui: &mut Ui, error: &Error) {
        let p = colors(ui);
        let ambiguous = error.code == ErrorCode::Ambiguous;
        self.title(
            ui,
            if ambiguous {
                crate::tr().candidates()
            } else {
                crate::tr().check_input()
            },
            false,
        );
        ui.add_space(6.);
        ui.label(text(
            &error.message,
            17.,
            if ambiguous { p.ink } else { p.alert },
        ));
        for c in &error.candidates {
            ui.add_space(6.);
            ui.label(text(&c.reason, 14., p.muted));
            if ui.add(action(&c.value)).clicked() {
                if c.context.is_empty() {
                    self.request.input = c.value.clone().into();
                    self.request.direction = Direction::Render;
                } else {
                    self.request.context.extend(c.context.clone());
                }
                self.refresh();
                ui.ctx().request_repaint();
            }
        }
        if !ambiguous {
            ui.add_space(8.);
            ui.label(text(crate::tr().try_sample(), 15., p.muted));
            if link(ui, crate::tr().use_example()) {
                self.sample(self.request.kind);
            }
        }
    }

    pub(super) fn output(&mut self, ui: &mut Ui, min: f32) {
        let p = colors(ui);
        let empty = matches!(&self.request.input,Input::Text(s) if s.trim().is_empty());
        let done = matches!(self.result, Ok(Outcome::Complete(_)));
        let width = ui.available_width();
        let card = surface(p, if done || empty { p.result } else { p.panel });
        let inner_width = width - card.total_margin().sum().x;
        card.show(ui, |ui| {
            ui.set_width(inner_width.max(200.));
            ui.set_min_height(min);
            ui.spacing_mut().item_spacing = vec2(12., 7.);
            if empty {
                ui.label(bold(crate::tr().result(), 19., WHITE));
                ui.add_space(20.);
                ui.label(text(crate::tr().empty_state(), 20., SOFT));
                return;
            }
            match self.result.clone() {
                Ok(Outcome::Complete(data)) => self.result_card(ui, &data, min),
                Ok(Outcome::NeedsContext { fields, .. }) => self.clarification(ui, &fields),
                Err(e) => self.diagnostic(ui, &e),
            }
        });
    }
}
