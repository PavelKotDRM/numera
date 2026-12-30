//! Search without rebuilding the catalog or laying out thousands of rows
//! on each frame. A unit example keeps the user's numeric literal intact.
use super::*;
use crate::{UnitInfo, search_units};

#[derive(Default)]
pub(super) struct Dictionary {
    visible: bool,
    focus: bool,
    query: String,
    locale: Option<Locale>,
    hits: Vec<UnitInfo>,
    copied: Option<(&'static str, f64)>,
}

fn ordinary(s: &str) -> bool {
    !s.starts_with("OKEI") && !s.starts_with("ОКЕИ") && !s.starts_with(|c: char| c.is_ascii_digit())
}

fn display_symbol(unit: UnitInfo, l: Locale, query: &str) -> &'static str {
    if query == unit.code {
        return unit.code;
    }
    if let Some(alias) = unit
        .aliases
        .iter()
        .find(|s| s.as_str() == query && ordinary(s))
    {
        return alias;
    }
    if l == Locale::Ru
        && let Some(alias) = unit
            .aliases
            .iter()
            .find(|s| ordinary(s) && s.contains(|c: char| matches!(c, 'А'..='я' | 'ё' | 'Ё')))
    {
        return alias;
    }
    unit.code
}

fn subtitle(u: UnitInfo, displayed: &str) -> String {
    let forms = std::iter::once(u.code)
        .chain(u.aliases.iter().map(String::as_str))
        .filter(|s| *s != displayed && *s != u.name && ordinary(s))
        .take(5)
        .collect::<Vec<_>>()
        .join("   ·   ");
    let mut parts = Vec::new();
    if !u.okei.is_empty() {
        let label = if crate::tr().as_str() == "ru-RU" {
            "ОКЕИ"
        } else {
            "OKEI"
        };
        parts.push(format!("{label} {}", u.okei.join(", ")));
    }
    if !forms.is_empty() {
        parts.push(forms);
    }
    parts.join("     ")
}

impl Dictionary {
    pub(super) fn open(&mut self) {
        self.visible = true;
        self.focus = true;
        self.copied = None;
    }

    fn show(&mut self, ctx: &egui::Context, locale: Locale) -> Option<String> {
        if !self.visible {
            return None;
        }
        let lang = crate::tr();
        let width = (ctx.content_rect().width() - 86.).clamp(280., 740.);
        let height = (ctx.content_rect().height() - 270.).clamp(140., 414.);
        let mut selected = None;
        let modal = egui::Modal::new(Id::unique("unit_dictionary"))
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
                    ui.label(bold(lang.unit_dictionary(), 21., p.ink));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(Button::new(bold("×", 22., p.muted)).frame(false))
                            .on_hover_text(lang.gallery_close())
                            .clicked()
                        {
                            self.visible = false;
                        }
                    });
                });
                ui.add_space(7.);
                let field = ui.add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text(lang.unit_search())
                        .char_limit(limits::FIELD_BYTES)
                        .font(FontId::proportional(17.))
                        .desired_width(f32::INFINITY)
                        .margin(vec2(10., 8.)),
                );
                if self.focus {
                    field.request_focus();
                    self.focus = false;
                }
                let changed = field.changed() || self.locale != Some(locale);
                if changed {
                    self.hits = search_units(locale, &self.query);
                    self.locale = Some(locale);
                }
                ui.add_space(3.);
                ui.horizontal(|ui| {
                    ui.label(bold(lang.unit_matches(self.hits.len()), 14., p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(text(locale.native_name(), 14., p.muted));
                    });
                });
                let mut scroll = ScrollArea::vertical()
                    .id_salt("unit_results")
                    .min_scrolled_height(height)
                    .max_height(height)
                    .auto_shrink([false, false]);
                if changed {
                    scroll = scroll.vertical_scroll_offset(0.);
                }
                let compact = width < 565.;
                let now = ui.input(|i| i.time);
                if self.hits.is_empty() {
                    ui.add_sized(
                        [width, height],
                        Label::new(text(lang.unit_empty(), 16., p.muted)),
                    );
                    return;
                }
                ui.spacing_mut().item_spacing.y = 4.;
                scroll.show_rows(ui, 58., self.hits.len(), |ui, range| {
                    for &u in &self.hits[range] {
                        let symbol = display_symbol(u, locale, self.query.trim());
                        let label = subtitle(u, symbol);
                        let copied = self
                            .copied
                            .is_some_and(|(key, until)| key == symbol && until > now);
                        let available = ui.available_width();
                        let copy_width = if compact { 42. } else { 115. };
                        let field_width = if compact { 84. } else { 132. };
                        ui.allocate_ui_with_layout(
                            vec2(available, 58.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_min_height(58.);
                                ui.spacing_mut().item_spacing.x = 10.;
                                let b = Button::new(bold(symbol, 16., p.accent))
                                    .truncate()
                                    .fill(p.tint)
                                    .stroke(Stroke::NONE)
                                    .corner_radius(9);
                                if ui
                                    .add_sized([field_width, 40.], b)
                                    .on_hover_text(format!("{symbol} · {}", lang.unit_try()))
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    selected = Some(symbol.to_owned());
                                }
                                let w = (available - field_width - copy_width - 24.).max(60.);
                                ui.allocate_ui_with_layout(
                                    vec2(w, 49.),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(w);
                                        ui.set_min_height(49.);
                                        ui.add(Label::new(bold(u.name, 16., p.ink)).truncate())
                                            .on_hover_text(u.name);
                                        ui.add(Label::new(text(&label, 13., p.muted)).truncate())
                                            .on_hover_text(u.aliases.join(", "));
                                    },
                                );
                                let caption = if copied {
                                    "✓"
                                } else if compact {
                                    "⧉"
                                } else {
                                    lang.copy_variant()
                                };
                                if ui
                                    .add_sized(
                                        [copy_width, 34.],
                                        Button::new(text(caption, 14., p.muted))
                                            .corner_radius(8)
                                            .fill(p.panel)
                                            .stroke(Stroke::new(1., p.line)),
                                    )
                                    .on_hover_text(lang.unit_copy())
                                    .clicked()
                                {
                                    ctx.copy_text(symbol.to_string());
                                    self.copied = Some((symbol, now + 1.4));
                                    ctx.request_repaint_after(std::time::Duration::from_millis(
                                        1420,
                                    ));
                                }
                            },
                        );
                    }
                });
            });
        if modal.should_close() || selected.is_some() {
            self.visible = false;
        }
        selected
    }
}

impl Desktop {
    pub(super) fn unit_dictionary(&mut self, ctx: &egui::Context) {
        if let Some(symbol) = self.dictionary.show(ctx, self.request.locale) {
            self.select_unit(&symbol);
            ctx.request_repaint();
        }
    }

    pub(super) fn select_unit(&mut self, symbol: &str) {
        let q = &self.request;
        let mut sample = Request::new(format!("2 {symbol}"), q.locale, Kind::Unit);
        sample.ui_language = q.ui_language;
        sample.mode = q.mode;
        if q.kind == Kind::Unit && q.direction == Direction::Render {
            sample.dictionaries.clone_from(&q.dictionaries);
            if let Input::Text(s) = &q.input {
                let s = s.trim();
                let number = crate::measure::number_prefix(q.locale, s, Kind::Unit)
                    .ok()
                    .flatten()
                    .map(|(_, n)| s[..n].to_string());
                sample.input = number
                    .map_or_else(|| symbol.to_string(), |n| format!("{n} {symbol}"))
                    .into();
            } else {
                sample.input = q.input.clone();
                sample.float = q.float;
                sample.context.insert("unit".into(), symbol.into());
            }
            sample.form = q.form;
        }
        if q.direction == Direction::Parse
            && let Ok(Outcome::Complete(result)) = self.library.active().convert(&sample)
        {
            sample.input = result.text.into();
            sample.context = result.applied_context;
            sample.direction = Direction::Parse;
        }
        self.open_request(sample);
    }
}
