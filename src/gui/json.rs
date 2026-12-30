use super::*;
use crate::{FloatPolicy, parse_request};

pub(super) struct Draft {
    pub(super) text: String,
    pub(super) error: Option<Error>,
}

impl Draft {
    pub(super) fn from_request(q: &Request) -> Self {
        Self {
            text: serde_json::to_string_pretty(q).unwrap_or_default(),
            error: None,
        }
    }

    fn sample(locale: Locale) -> Self {
        let mut q = Request::new(1.125_f64, locale, Kind::Decimal);
        q.ui_language = Some(crate::tr());
        q.float = Some(FloatPolicy::Fixed { places: 2 });
        Self::from_request(&q)
    }
}

pub(super) fn typed_input(ui: &mut Ui, q: &mut Request) {
    let p = colors(ui);
    let (kind, raw) = match q.input {
        Input::Text(_) => return,
        Input::Integer(n) => ("i64", n.to_string()),
        Input::F32 { f32: n } => ("f32", n.to_string()),
        Input::F64 { f64: n } => ("f64", n.to_string()),
    };
    let policy = if matches!(q.input, Input::Integer(_)) {
        crate::tr().integer_policy().into()
    } else if let Some(FloatPolicy::Fixed { places }) = q.float {
        crate::tr().rounded_places(places)
    } else {
        crate::tr().shortest().into()
    };
    Frame::new()
        .inner_margin(14)
        .corner_radius(10)
        .fill(p.paper)
        .stroke(Stroke::new(1., p.line))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(bold(&raw, 24., p.ink));
            ui.label(text(format!("{kind} · {policy}"), 14., p.muted));
            if link(ui, crate::tr().as_string()) {
                q.input = Input::Text(raw);
                q.float = None;
            }
        });
}

impl Desktop {
    pub(super) fn request_window(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut open = true;
        let mut applied = false;
        Window::new(crate::tr().json_request())
            .open(&mut open)
            .default_width(550.)
            .vscroll(true)
            .show(ctx, |ui| {
                let p = colors(ui);
                ui.label(crate::tr().json_hint());
                ui.horizontal_wrapped(|ui| {
                    if link(ui, crate::tr().current_request()) {
                        draft = Draft::from_request(&self.request);
                    }
                    if link(ui, crate::tr().rounding_example()) {
                        draft = Draft::sample(self.request.locale);
                    }
                });
                ScrollArea::vertical()
                    .id_salt("json_editor")
                    .max_height(330.)
                    .show(ui, |ui| {
                        if ui
                            .add(
                                TextEdit::multiline(&mut draft.text)
                                    .id_salt("request_json")
                                    .desired_rows(12)
                                    .desired_width(f32::INFINITY)
                                    .font(TextStyle::Monospace)
                                    .char_limit(limits::REQUEST_BYTES + 1),
                            )
                            .changed()
                        {
                            draft.error = None;
                        }
                    });
                if let Some(err) = &draft.error {
                    ui.label(text(err.to_string(), 15., p.alert));
                }
                ui.horizontal_wrapped(|ui| {
                    let button = Button::new(bold(crate::tr().open_request(), 16., WHITE))
                        .corner_radius(10)
                        .fill(ACTION)
                        .min_size(vec2(165., 42.));
                    if ui.add(button).clicked() {
                        match parse_request(draft.text.as_bytes()) {
                            Ok(mut q) => {
                                q.ui_language = q.ui_language.or(self.request.ui_language);
                                if let Some(lang) = q.ui_language {
                                    ctx.send_viewport_cmd(ViewportCommand::Title(
                                        lang.window_name().to_owned(),
                                    ));
                                }
                                self.request = q;
                                self.settings = false;
                                self.refresh();
                                applied = true;
                                ctx.request_repaint();
                            }
                            Err(e) => draft.error = Some(e),
                        }
                    }
                    if link(ui, crate::tr().copy_request()) {
                        ctx.copy_text(draft.text.clone());
                    }
                });
            });
        if open && !applied {
            self.draft = Some(draft);
        }
    }
}
