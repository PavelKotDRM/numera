//! Standalone desktop frontend. A request changes only through visible controls.
use crate::{
    Context as Fields, Direction, Error, Form, Input, Kind, Locale, Mode, Outcome, RULES_VERSION,
    Request, Syntax, UiLanguage, context_fields, convert, forms, limits,
};
use eframe::egui::{self, *};
use theme::*;

mod editor;
mod icon;
mod json;
mod labels;
mod output;
mod preview;
#[cfg(test)]
mod tests;
mod theme;

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        persist_window: false,
        viewport: ViewportBuilder::default()
            .with_app_id("Numera")
            .with_inner_size([1110., 744.])
            .with_min_inner_size([520., 480.])
            .with_icon(theme::icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Numera",
        options,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            let saved = cc.storage.and_then(|s| s.get_string("theme"));
            let preference = theme::preference(saved.as_deref());
            cc.egui_ctx.set_theme(preference);
            let language = cc
                .storage
                .and_then(|s| s.get_string("ui_language"))
                .and_then(|tag| tag.parse().ok())
                .or_else(|| sys_locale::get_locale().and_then(|tag| UiLanguage::matching(&tag)))
                .unwrap_or_default();
            let mut app = Desktop {
                preference,
                ..Desktop::default()
            };
            app.set_ui_language(language);
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Title(language.window_name().to_owned()));
            Ok(Box::new(app))
        }),
    )
}

pub struct Desktop {
    pub request: Request,
    pub result: Result<Outcome, Error>,
    previous: Request,
    other_direction: Option<Request>,
    spellings: std::collections::BTreeMap<Syntax, String>,
    draft: Option<json::Draft>,
    copied: Option<f64>,
    copied_syntax: Option<Syntax>,
    help: bool,
    details: bool,
    settings: bool,
    pending: Fields,
    preference: ThemePreference,
}

impl Default for Desktop {
    fn default() -> Self {
        Self::new(Request::new(
            labels::example(Kind::Expression, Locale::Ru, Direction::Render),
            Locale::Ru,
            Kind::Expression,
        ))
    }
}

impl Desktop {
    pub fn new(request: Request) -> Self {
        Self {
            result: convert(&request),
            previous: request.clone(),
            other_direction: None,
            spellings: Default::default(),
            draft: None,
            request,
            copied: None,
            copied_syntax: None,
            help: false,
            details: false,
            settings: false,
            pending: Fields::new(),
            preference: ThemePreference::System,
        }
    }

    pub fn refresh(&mut self) {
        if self.previous != self.request {
            self.other_direction = None;
            self.spellings.clear();
            self.pending.clear();
            self.result = convert(&self.request);
            self.previous = self.request.clone();
            self.copied = None;
            self.copied_syntax = None;
        }
    }

    pub fn set_ui_language(&mut self, language: UiLanguage) {
        self.request.ui_language = Some(language);
        self.previous.ui_language = Some(language);
        if let Some(q) = &mut self.other_direction {
            q.ui_language = Some(language);
        }
        self.result = convert(&self.request);
    }

    fn sample(&mut self, kind: Kind) {
        let dir = self.request.direction;
        let l = self.request.locale;
        let ui_language = self.request.ui_language;
        self.request = Request::new(labels::example(kind, l, dir), l, kind);
        self.request.ui_language = ui_language;
        self.request.direction = dir;
        self.settings = false;
        self.refresh();
    }

    fn active_syntax(q: &Request) -> Syntax {
        q.syntax.unwrap_or_else(|| match (&q.input, q.direction) {
            (Input::Text(s), Direction::Render) => Syntax::detect(q.kind, s),
            (_, Direction::Parse) => Syntax::Text,
            _ => Syntax::Text,
        })
    }

    fn switch_syntax(&mut self, syntax: Syntax) {
        self.refresh();
        let current = Self::active_syntax(&self.request);
        if current == syntax {
            return;
        }
        if self.request.direction == Direction::Parse {
            self.request.syntax = Some(syntax);
            self.refresh();
            return;
        }
        let Input::Text(raw) = &self.request.input else {
            return;
        };
        let mut spellings = std::mem::take(&mut self.spellings);
        spellings.insert(current, raw.clone());
        // A formatting request can succeed even if a reading is too large
        // or an evaluation would divide by zero. Always preserve source zeros.
        let replacement = spellings.get(&syntax).cloned().or_else(|| {
            let mut query = self.request.clone();
            query.mode = Mode::Source;
            query.form = if syntax == Syntax::Mathml {
                Form::Mathml
            } else {
                Form::Latex
            };
            query.context.clear();
            let Outcome::Complete(a) = convert(&query).ok()? else {
                return None;
            };
            Some(if syntax == Syntax::Text {
                a.value
            } else {
                a.text
            })
        });
        if let Some(s) = replacement {
            self.request.input = s.into();
        }
        self.request.syntax = Some(syntax);
        self.refresh();
        self.spellings = spellings;
    }

    fn change_direction(&mut self, direction: Direction) {
        if direction == self.request.direction {
            return;
        }
        self.refresh();
        let original = self.request.clone();
        // A spoken formula need not be reversible. Until edited, switching
        // back should also recover typed values and the user's exact spelling.
        if let Some(other) = self.other_direction.take() {
            self.request = other;
            self.refresh();
            self.other_direction = Some(original);
            return;
        }
        let q = &mut self.request;
        let old_direction = q.direction;
        let compatible = forms(q.kind, q.locale, direction).contains(&q.form);
        if forms(q.kind, q.locale, direction).is_empty() {
            if let Some(&next) = Kind::ALL
                .iter()
                .find(|&&k| !forms(k, q.locale, direction).is_empty())
            {
                self.request =
                    Request::new(labels::example(next, q.locale, direction), q.locale, next);
                self.request.direction = direction;
                self.request.ui_language = original.ui_language;
                self.refresh();
                self.other_direction = Some(original);
            }
            return;
        }
        if compatible && let Ok(Outcome::Complete(result)) = &self.result {
            q.input = result.text.clone().into();
        } else if q.form.notation().is_some()
            && let Ok(Outcome::Complete(result)) = convert(&Request {
                form: Form::Words,
                ..q.clone()
            })
        {
            q.input = result.text.into();
        } else if let Input::Text(s) = &q.input
            && s == labels::example(q.kind, q.locale, old_direction)
        {
            q.input = labels::example(q.kind, q.locale, direction).into();
        } else if !matches!(q.input, Input::Text(_)) {
            q.input = String::new().into();
        }
        q.float = None;
        if !q.kind.supports_notation() {
            q.syntax = None;
        }
        q.direction = direction;
        if !compatible {
            q.form = Form::Words;
            q.context.clear();
        }
        self.refresh();
        self.other_direction = Some(original);
    }

    fn top(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let compact = ui.available_width() < 650.;
        ui.horizontal(|ui| {
            if compact {
                ui.spacing_mut().item_spacing.x = 6.;
            }
            logo(ui);
            ui.label(bold("Numera", 25., p.ink));
            if ui.available_width() > 682. {
                ui.add_space(6.);
                ui.separator();
                ui.add_space(6.);
                ui.label(text(crate::tr().app_caption(), 16., p.muted));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        Button::new(bold(crate::tr().help(), 14., p.muted))
                            .fill(p.panel)
                            .stroke(Stroke::new(1., p.line))
                            .min_size(vec2(if compact { 68. } else { 95. }, 34.)),
                    )
                    .clicked()
                {
                    self.help = true;
                }
                let mut selected = self.preference;
                ComboBox::from_id_salt("theme")
                    .width(if compact { 111. } else { 176. })
                    .selected_text(if compact {
                        theme::title(selected).to_owned()
                    } else {
                        crate::tr().theme(theme::title(selected))
                    })
                    .show_ui(ui, |ui| {
                        for option in [
                            ThemePreference::System,
                            ThemePreference::Light,
                            ThemePreference::Dark,
                        ] {
                            ui.selectable_value(&mut selected, option, theme::title(option));
                        }
                    });
                if selected != self.preference {
                    self.preference = selected;
                    ui.ctx().set_theme(selected);
                    ui.ctx().request_repaint();
                }
                let mut language = crate::tr();
                let picker = ComboBox::from_id_salt("interface_language");
                let picker = if compact {
                    picker.width(105.).selected_text(language.native_name())
                } else {
                    picker
                        .width(148.)
                        .selected_text((globe_icon(), language.native_name()))
                };
                picker
                    .show_ui(ui, |ui| {
                        for &candidate in UiLanguage::ALL {
                            ui.selectable_value(&mut language, candidate, candidate.native_name());
                        }
                    })
                    .response
                    .on_hover_text(crate::tr().interface_language());
                if language != crate::tr() {
                    self.set_ui_language(language);
                    ui.ctx().send_viewport_cmd(ViewportCommand::Title(
                        language.window_name().to_owned(),
                    ));
                    ui.ctx().request_repaint();
                }
            });
        });
    }

    fn switches(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < 680.;
        let mut dir = self.request.direction;
        let mut l = self.request.locale;
        let mut line = |ui: &mut Ui| {
            segment(
                ui,
                &mut dir,
                &[
                    (Direction::Render, crate::tr().to_words()),
                    (Direction::Parse, crate::tr().from_words()),
                ],
                108.,
            );
            let mut languages = |ui: &mut Ui| {
                let choices: Vec<_> = Locale::ALL
                    .iter()
                    .copied()
                    .map(|locale| (locale, locale.native_name()))
                    .collect();
                if choices.len() <= 4 && choices.iter().all(|(_, name)| name.chars().count() <= 9) {
                    segment(ui, &mut l, &choices, 92.);
                } else {
                    ComboBox::from_id_salt("language")
                        .width(206.)
                        .selected_text(l.native_name())
                        .show_ui(ui, |ui| {
                            for (locale, name) in choices {
                                ui.selectable_value(&mut l, locale, name);
                            }
                        });
                }
            };
            if narrow {
                languages(ui);
            } else {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.horizontal(|ui| languages(ui));
                });
            }
        };
        if narrow {
            ui.vertical(|ui| line(ui));
        } else {
            ui.horizontal(|ui| line(ui));
        }
        if l != self.request.locale {
            let old = self.request.locale;
            let k = self.request.kind;
            if forms(k, l, dir).is_empty()
                && let Some(&next) = Kind::ALL
                    .iter()
                    .find(|&&kind| !forms(kind, l, dir).is_empty())
            {
                self.request.kind = next;
                self.request.syntax = None;
            }
            let example = labels::example(k, old, dir);
            self.request.locale = l;
            if let Input::Text(s) = &mut self.request.input
                && s == example
            {
                *s = labels::example(self.request.kind, l, dir).into();
            }
            if !forms(self.request.kind, l, dir).contains(&self.request.form) {
                self.request.form = Form::Words;
            }
            self.request.context.clear();
            self.settings = false;
        }
        self.change_direction(dir);
        self.refresh();
    }

    fn examples(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        ui.label(bold(crate::tr().examples(), 17., p.ink));
        ui.add_space(3.);
        let l = self.request.locale;
        let reverse = self.request.direction == Direction::Parse;
        ui.horizontal_wrapped(|ui| {
            for k in [
                Kind::Expression,
                Kind::Integer,
                Kind::Decimal,
                Kind::Fraction,
                Kind::Currency,
                Kind::Unit,
                Kind::Date,
                Kind::Ordinal,
            ] {
                let Some(example) = l.example(k, self.request.direction) else {
                    continue;
                };
                let mixed_ordinal = !reverse
                    && k == Kind::Ordinal
                    && forms(k, l, self.request.direction).contains(&Form::Mixed);
                let ordinal;
                let name = if reverse {
                    labels::kind(k)
                } else if mixed_ordinal {
                    ordinal = labels::ordinal(l);
                    &ordinal
                } else if k == Kind::Expression {
                    crate::tr().kind_expression()
                } else {
                    example
                };
                let selected = self.request.kind == k
                    && (!mixed_ordinal || self.request.form == Form::Mixed)
                    && matches!(&self.request.input,Input::Text(s) if s==example);
                let fill = if selected { p.tint } else { p.panel };
                let edge = if selected { p.accent } else { p.line };
                let b = Button::new(bold(name, 15., if selected { p.accent } else { p.ink }))
                    .corner_radius(10)
                    .fill(fill)
                    .stroke(Stroke::new(1., edge))
                    .min_size(vec2(66., 38.));
                if ui
                    .add(b)
                    .on_hover_text(format!("{} · {example}", labels::kind(k)))
                    .clicked()
                {
                    self.sample(k);
                    if mixed_ordinal {
                        self.request.form = Form::Mixed;
                        self.refresh();
                    }
                    ui.ctx().request_repaint();
                }
            }
        });
    }

    fn main_area(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        self.switches(ui);
        ui.add_space(10.);
        if ui.available_width() >= 850. {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 20.;
                ui.columns(2, |cols| {
                    let min = 352.;
                    let h = cols[0]
                        .with_layout(Layout::top_down(Align::Min), |ui| self.editor(ui, min))
                        .inner;
                    self.refresh();
                    cols[1].with_layout(Layout::top_down(Align::Min), |ui| {
                        self.output(ui, h.max(min))
                    });
                });
            });
        } else {
            self.editor(ui, 0.);
            self.refresh();
            ui.add_space(8.);
            self.output(ui, 230.);
        }
        ui.add_space(10.);
        self.examples(ui);
        ui.add_space(6.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(text(crate::tr().offline(), 13., p.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(crate::tr().rules_label(RULES_VERSION), 13., p.muted));
            });
        });
    }

    fn help_content(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        ui.label(crate::tr().help_start());
        ui.label(crate::tr().help_language());
        ui.label(crate::tr().help_mode());
        ui.label(crate::tr().help_context());
        ui.label(crate::tr().help_json());
        ui.label(crate::tr().help_examples());
        ui.separator();
        for &k in Kind::ALL {
            if forms(k, self.request.locale, self.request.direction).is_empty() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([210., 32.], Label::new(bold(labels::kind(k), 15., p.ink)));
                let sample = labels::example(k, self.request.locale, self.request.direction);
                if link(ui, sample) {
                    self.sample(k);
                    self.help = false;
                }
            });
        }
        ui.separator();
        ui.label(crate::tr().help_notation());
        ui.label(crate::tr().help_formulas());
        ui.label(crate::tr().help_copy());
        ui.label(crate::tr().help_reverse());
    }

    fn windows(&mut self, ctx: &egui::Context) {
        self.request_window(ctx);
        let mut show_help = self.help;
        Window::new(crate::tr().help())
            .open(&mut show_help)
            .default_width(550.)
            .resizable(true)
            .vscroll(true)
            .show(ctx, |ui| self.help_content(ui));
        self.help &= show_help;
        Window::new(crate::tr().result_data())
            .open(&mut self.details)
            .default_width(560.)
            .vscroll(true)
            .show(ctx, |ui| {
                let json =
                    serde_json::to_string_pretty(&crate::Response::from(self.result.clone()))
                        .unwrap_or_default();
                if link(ui, crate::tr().copy_json()) {
                    ctx.copy_text(json.clone());
                }
                ui.add(
                    Label::new(RichText::new(json).monospace().size(14.))
                        .wrap()
                        .selectable(true),
                );
            });
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        self.request
            .ui_language
            .unwrap_or_default()
            .with_current(|| self.draw_localized(ui));
    }

    fn draw_localized(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let ctx = ui.ctx().clone();
        let pad = if ui.available_width() < 840. { 18 } else { 36 };
        let top = Frame::new()
            .fill(p.panel)
            .inner_margin(Margin::symmetric(pad, 14));
        Panel::top("brand").frame(top).show(ui, |ui| self.top(ui));
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.paper)
                    .inner_margin(Margin::symmetric(pad, 14)),
            )
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.main_area(ui));
            });
        self.windows(&ctx);
    }
}

impl eframe::App for Desktop {
    fn persist_egui_memory(&self) -> bool {
        false
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("theme", theme::key(self.preference).into());
        if let Some(language) = self.request.ui_language {
            storage.set_string("ui_language", language.to_string());
        }
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.draw(ui);
    }
}
