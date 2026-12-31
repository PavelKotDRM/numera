//! Standalone desktop frontend. A request changes only through visible controls.
use crate::{
    Context as Fields, Direction, Error, Form, Input, Kind, Locale, Mode, Outcome, RULES_VERSION,
    Request, Section, Syntax, UiLanguage, context_fields, convert, forms, limits,
};
use eframe::egui::{self, *};
use theme::*;

mod dictionaries;
mod editor;
mod examples;
mod gallery;
mod icon;
mod json;
mod labels;
mod language;
mod navigation;
mod output;
mod preview;
mod samples;
#[cfg(feature = "http")]
mod server;
#[cfg(test)]
mod tests;
mod theme;
mod units;

pub fn run() -> eframe::Result {
    launch(
        #[cfg(feature = "http")]
        None,
    )
}

/// Open the server workspace without starting a listener.
#[cfg(feature = "http")]
pub fn run_server(
    settings: crate::http::Settings,
    token: Option<String>,
    language: Option<UiLanguage>,
) -> eframe::Result {
    launch(Some((server::Panel::new(settings, token), language)))
}

fn launch(
    #[cfg(feature = "http")] initial: Option<(server::Panel, Option<UiLanguage>)>,
) -> eframe::Result {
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
        Box::new(move |cc| {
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
            #[cfg(feature = "http")]
            let language = initial
                .as_ref()
                .and_then(|(_, language)| *language)
                .unwrap_or(language);
            let mut app = Desktop {
                preference,
                library: language.with_current(dictionaries::Editor::local),
                ..Desktop::default()
            };
            app.set_ui_language(language);
            #[cfg(feature = "http")]
            if let Some((panel, _)) = initial {
                app.server = Some(Box::new(panel));
                app.server_open = true;
            }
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
    navigation: navigation::Navigation,
    other_direction: Option<Request>,
    language: language::Draft,
    spellings: std::collections::BTreeMap<Syntax, String>,
    draft: Option<json::Draft>,
    copied: Option<f64>,
    copied_syntax: Option<Syntax>,
    show_answer: bool,
    gallery_open: bool,
    gallery_group: usize,
    dictionary: units::Dictionary,
    library: dictionaries::Editor,
    help: bool,
    details: bool,
    settings: bool,
    pending: Fields,
    preference: ThemePreference,
    #[cfg(feature = "http")]
    server: Option<Box<server::Panel>>,
    #[cfg(feature = "http")]
    server_open: bool,
}

impl Default for Desktop {
    fn default() -> Self {
        Self::new(Request::new(
            labels::example(Kind::Text, Locale::Ru, Direction::Render),
            Locale::Ru,
            Kind::Text,
        ))
    }
}

impl Desktop {
    pub fn new(request: Request) -> Self {
        Self {
            result: convert(&request),
            previous: request.clone(),
            navigation: navigation::Navigation::default(),
            other_direction: None,
            language: language::Draft::default(),
            spellings: Default::default(),
            draft: None,
            request,
            copied: None,
            copied_syntax: None,
            show_answer: false,
            gallery_open: false,
            gallery_group: 0,
            dictionary: units::Dictionary::default(),
            library: dictionaries::Editor::default(),
            help: false,
            details: false,
            settings: false,
            pending: Fields::new(),
            preference: ThemePreference::System,
            #[cfg(feature = "http")]
            server: None,
            #[cfg(feature = "http")]
            server_open: false,
        }
    }

    pub fn refresh(&mut self) {
        if self.previous != self.request {
            self.other_direction = None;
            if self.previous.input != self.request.input
                && self.previous.direction == self.request.direction
            {
                self.language.spelling = None;
            }
            if self.previous.input != self.request.input
                || self.previous.kind != self.request.kind
                || self.previous.direction != self.request.direction
                || self.previous.syntax != self.request.syntax
                || self.previous.context.get("macros") != self.request.context.get("macros")
                || (self.request.kind != Kind::Expression
                    && self.previous.locale != self.request.locale)
            {
                self.spellings.clear();
            } else if self.previous.context.get("content_profile")
                != self.request.context.get("content_profile")
            {
                self.spellings.remove(&Syntax::ContentMathml);
            }
            self.pending.clear();
            self.result = self.library.active().convert(&self.request);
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
        self.result = self.library.active().convert(&self.request);
    }

    fn sample(&mut self, kind: Kind) {
        self.open_request(self.example_request(kind));
    }

    fn formula_sample(&mut self, source: &str, bindings: &str) {
        let current = &self.request;
        let mut sample = Request::new(source, current.locale, Kind::Expression);
        sample.ui_language = current.ui_language;
        sample.mode = current.mode;
        sample.syntax = Some(if source.starts_with('<') {
            Syntax::ContentMathml
        } else if source.starts_with('\\') {
            Syntax::Latex
        } else {
            Syntax::Unicode
        });
        let syntax = Self::active_syntax(current);
        let direction = current.direction;
        let form = if !bindings.is_empty() || current.form == Form::Evaluate {
            Form::Evaluate
        } else if forms(Kind::Expression, current.locale, direction).contains(&current.form) {
            current.form
        } else {
            Form::Words
        };
        sample.form = form;
        if let Some(profile) = current.context.get("content_profile") {
            sample
                .context
                .insert("content_profile".into(), profile.clone());
        }
        if !bindings.is_empty() {
            sample.context.insert("bindings".into(), bindings.into());
        }
        self.open_request(sample);
        self.switch_syntax(syntax);
        self.change_direction(direction);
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
            query.form = match syntax {
                Syntax::Mathml => Form::Mathml,
                Syntax::ContentMathml => Form::ContentMathml,
                Syntax::Unicode => Form::Unicode,
                _ => Form::Latex,
            };
            query
                .context
                .retain(|key, _| matches!(key.as_str(), "macros" | "content_profile"));
            let Outcome::Complete(a) = self.library.active().convert(&query).ok()? else {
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
            return;
        }
        if q.form == Form::Evaluate && compatible {
            // Use the source expression in both directions. The displayed
            // answer may be approximate, or a symbolic expression in its own right.
            if let Ok(Outcome::Complete(reading)) = self.library.active().convert(&Request {
                form: Form::Words,
                context: q
                    .context
                    .iter()
                    .filter(|(k, _)| matches!(k.as_str(), "macros" | "content_profile"))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
                ..q.clone()
            }) {
                q.input = reading.text.into();
            }
        } else if compatible && let Ok(Outcome::Complete(result)) = &self.result {
            q.input = result.text.clone().into();
            // The engine has already resolved the intended unit. Keep that
            // boundary for ambiguous Chinese readings and composed units.
            if q.kind == Kind::Unit && direction == Direction::Parse {
                q.context = result.applied_context.clone();
            }
        } else if (q.form.notation().is_some() || q.form == Form::Numeric)
            && let Ok(Outcome::Complete(result)) = self.library.active().convert(&Request {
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
            let fields = context_fields(q.kind, q.locale, q.form);
            q.context
                .retain(|key, _| fields.iter().any(|f| f.field == *key));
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
                ui.spacing_mut().button_padding.x = 6.;
            }
            if !cfg!(feature = "http") || ui.available_width() >= 555. {
                logo(ui);
            }
            ui.label(bold("Numera", if compact { 21. } else { 25. }, p.ink));
            let caption = crate::tr().app_caption();
            #[cfg(feature = "http")]
            let caption = if self.server_open {
                crate::tr().server_caption()
            } else {
                caption
            };
            let caption_width = ui
                .painter()
                .layout_no_wrap(caption.into(), FontId::proportional(16.), p.muted)
                .size()
                .x;
            let actions = if cfg!(feature = "http") { 650. } else { 510. };
            if ui.available_width() >= caption_width + actions {
                ui.add_space(6.);
                ui.separator();
                ui.add_space(6.);
                ui.label(text(caption, 16., p.muted));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                #[cfg(feature = "http")]
                self.server_button(ui);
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
                    .width(if compact { 98. } else { 176. })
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
                    picker.width(92.).selected_text(language.native_name())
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

    fn unit_tools(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        if ui
            .add(
                Button::new(bold(crate::tr().unit_dictionary(), 15., p.accent))
                    .corner_radius(10)
                    .stroke(Stroke::new(1., p.line))
                    .min_size(vec2(120., 34.))
                    .fill(p.panel),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            self.dictionary.open();
        }
        self.dictionary_button(ui);
    }

    fn switches(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < 680.;
        let units = self.request.kind.section() == Section::Measurements;
        let inline = ui.available_width() >= 1000.;
        let mut dir = self.request.direction;
        let mut l = self.request.locale;
        let mut line = |ui: &mut Ui| {
            if forms(self.request.kind, self.request.locale, Direction::Parse).is_empty()
                && dir == Direction::Render
            {
                if matches!(self.request.kind, Kind::Text | Kind::Marking) {
                    self.dictionary_button(ui);
                }
            } else {
                segment(
                    ui,
                    &mut dir,
                    &[
                        (Direction::Render, crate::tr().to_words()),
                        (Direction::Parse, crate::tr().from_words()),
                    ],
                    108.,
                );
            }
            if units && inline {
                ui.add_space(12.);
                self.unit_tools(ui);
            }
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
        if units && !inline {
            ui.horizontal_wrapped(|ui| self.unit_tools(ui));
        }
        self.change_locale(l);
        self.change_direction(dir);
        self.refresh();
    }

    fn main_area(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        self.switches(ui);
        ui.add_space(6.);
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
        ui.add_space(4.);
        self.examples(ui);
        ui.add_space(1.);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(text(crate::tr().offline(), 13., p.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(crate::tr().rules_label(RULES_VERSION), 13., p.muted));
            });
        });
    }

    fn help_content(&mut self, ui: &mut Ui) {
        #[cfg(feature = "http")]
        if self.server_open {
            server::help(ui);
            return;
        }
        let p = colors(ui);
        ui.label(crate::tr().help_start());
        ui.label(crate::tr().section_help());
        ui.label(crate::tr().help_language());
        ui.label(crate::tr().help_mode());
        ui.label(crate::tr().help_context());
        ui.label(crate::tr().help_json());
        ui.label(crate::tr().help_examples());
        ui.label(crate::tr().help_units());
        ui.label(crate::tr().dict_help());
        ui.separator();
        for &section in Section::ALL {
            ui.label(bold(labels::section(section), 17., p.accent));
            for &k in section.kinds() {
                if forms(k, self.request.locale, Direction::Render).is_empty() {
                    continue;
                }
                let request = self.example_request(k);
                let sample = labels::example(k, request.locale, request.direction);
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized([210., 32.], Label::new(bold(labels::kind(k), 15., p.ink)));
                    let selected = if matches!(k, Kind::Expression | Kind::Fraction)
                        && request.direction == Direction::Render
                    {
                        preview::sample_button(ui, sample, k, false).clicked()
                    } else {
                        link(ui, sample)
                    };
                    if selected {
                        self.open_request(request);
                        self.help = false;
                    }
                });
            }
        }
        ui.separator();
        ui.label(crate::tr().help_notation());
        ui.label(crate::tr().help_formulas());
        ui.label(crate::tr().help_copy());
        ui.label(crate::tr().help_reverse());
        ui.label(crate::tr().phone_hint());
    }

    fn windows(&mut self, ctx: &egui::Context) {
        self.request_window(ctx);
        self.gallery(ctx);
        self.unit_dictionary(ctx);
        self.user_dictionaries(ctx);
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
            .inner_margin(Margin::symmetric(pad, 10));
        Panel::top("brand")
            .frame(top)
            .show_separator_line(false)
            .show(ui, |ui| self.top(ui));
        #[cfg(feature = "http")]
        if self.server_open {
            CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(p.paper)
                        .inner_margin(Margin::symmetric(pad, 16)),
                )
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("server")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(server) = self.server.as_mut() {
                                server.show(ui);
                            }
                        });
                });
            self.windows(&ctx);
            return;
        }
        Panel::top("navigation")
            .frame(Frame::new().fill(p.panel).inner_margin(Margin {
                left: pad,
                right: pad,
                top: 0,
                bottom: 10,
            }))
            .show(ui, |ui| self.navigation(ui));
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.paper)
                    .inner_margin(Margin::symmetric(pad, 10)),
            )
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt(("workspace", self.request.kind))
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
