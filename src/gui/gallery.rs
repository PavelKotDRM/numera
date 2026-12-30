//! Render samples through the same parser and layout as the result card.
use super::*;

pub(super) use super::samples::{SAMPLES, Sample};

pub(super) fn tree(source: &str, syntax: Syntax) -> Option<crate::Expr> {
    let mut q = Request::new(source, Locale::En, Kind::Expression);
    q.syntax = Some(syntax);
    q.form = Form::Latex;
    match convert(&q).ok()? {
        Outcome::Complete(a) => a.ast,
        _ => None,
    }
}

fn card(ui: &mut Ui, sample: &Sample, w: f32, h: f32) -> bool {
    let p = colors(ui);
    let name = (sample.title)(crate::tr());
    let (rect, response) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        let hot = response.hovered() || response.has_focus();
        let outline = if hot { p.accent } else { p.line };
        ui.painter().rect(
            rect,
            13,
            if hot { p.tint } else { p.paper },
            Stroke::new(if hot { 1.6 } else { 1. }, outline),
            StrokeKind::Inside,
        );
        let font = FontId::new(
            if w < 215. { 13. } else { 14. },
            FontFamily::Name("semibold".into()),
        );
        let style = if hot { p.accent } else { p.muted };
        ui.painter().text(
            rect.center_top() + vec2(0., 13.),
            Align2::CENTER_TOP,
            name,
            font,
            style,
        );
        let area = Rect::from_min_max(
            rect.left_top() + vec2(11., 35.),
            rect.right_bottom() - vec2(11., 10.),
        );
        if let Some(tree) = tree(sample.source, sample.syntax()) {
            preview::thumbnail(ui, area, &tree, 26., sample.bindings)
        }
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

impl Desktop {
    pub(super) fn gallery(&mut self, ctx: &egui::Context) {
        if !self.gallery_open {
            return;
        }
        let ui_lang = crate::tr();
        let width = (ctx.content_rect().width() - 86.).clamp(280., 814.);
        let panels = [
            ui_lang.gallery_calculus(),
            ui_lang.gallery_ops(),
            ui_lang.gallery_algebra(),
            ui_lang.gallery_sets(),
            ui_lang.gallery_formats(),
        ];
        let response = egui::Modal::new(Id::unique("formula_gallery"))
            .backdrop_color(Color32::from_black_alpha(148))
            .frame(
                Frame::window(&ctx.style_of(ctx.theme()))
                    .corner_radius(18)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                let p = colors(ui);
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(bold(ui_lang.gallery_title(), 21., p.ink));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new(bold("×", 22., p.muted)).frame(false))
                            .on_hover_text(ui_lang.gallery_close())
                            .clicked()
                        {
                            self.gallery_open = false;
                        }
                    });
                });
                ui.add_space(4.);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6., 4.);
                    ui.spacing_mut().button_padding = vec2(11., 5.);
                    for (i, &label) in panels.iter().enumerate() {
                        let on = i == self.gallery_group;
                        if ui
                            .add(
                                Button::new(bold(label, 15., if on { p.accent } else { p.muted }))
                                    .fill(if on { p.tint } else { Color32::TRANSPARENT })
                                    .corner_radius(9)
                                    .stroke(Stroke::NONE),
                            )
                            .clicked()
                        {
                            self.gallery_group = i
                        }
                    }
                });
                ui.add_space(7.);
                let group = self.gallery_group;
                // egui gives new modals a provisional 400 px height. Reserve
                // space for the full rows, constrained only by the viewport.
                let cols = if width >= 672. {
                    3
                } else if width >= 430. {
                    2
                } else {
                    1
                };
                let gap = 12.;
                let h = if cols == 3 { 144. } else { 123. };
                let height = ((h + gap) * (6 / cols) as f32 - gap + 2.)
                    .min((ctx.content_rect().height() - 224.).max(135.));
                ScrollArea::vertical()
                    .id_salt(("gallery", group))
                    .min_scrolled_height(height)
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let w = (ui.available_width() - gap * (cols - 1) as f32) / cols as f32;
                        ui.spacing_mut().item_spacing = Vec2::splat(gap);
                        for row in SAMPLES[group * 6..group * 6 + 6].chunks(cols) {
                            ui.horizontal(|ui| {
                                for sample in row {
                                    if card(ui, sample, w, h) {
                                        let special = sample.syntax() != Syntax::Unicode;
                                        self.formula_sample(sample.source, sample.bindings);
                                        if special && self.request.direction == Direction::Render {
                                            self.switch_syntax(sample.syntax());
                                        }
                                        self.gallery_open = false;
                                        ui.ctx().request_repaint();
                                    }
                                }
                            });
                        }
                    });
            });
        if response.should_close() {
            self.gallery_open = false
        }
    }
}
