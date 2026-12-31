//! Short examples stay inside the current section, including the direction
//! and the localized readings offered by the language pack.
use super::*;

impl Desktop {
    pub(super) fn phone_request(&self) -> Request {
        let mut item = self.example_request(Kind::Code);
        item.context.insert("purpose".into(), "phone".into());
        item.input = labels::request_example(&item).into();
        item
    }

    pub(super) fn quick_examples(&self) -> Vec<Request> {
        use Kind::*;
        let q = &self.request;
        let section = q.kind.section();
        let mut examples = Vec::new();
        for &kind in section.kinds() {
            let forms = forms(kind, q.locale, q.direction);
            if forms.is_empty() {
                continue;
            }
            let mut item = self.example_request(kind);
            if kind == Ordinal && q.direction == Direction::Render && forms.contains(&Form::Mixed) {
                item.form = Form::Mixed;
            }
            examples.push(item);
        }
        if section == Section::Codes && q.locale.pack().regional.is_some() {
            examples.push(self.phone_request());
        }
        if section == Section::Mathematics && q.direction == Direction::Render {
            let mut item = Request::new("x_2", q.locale, Expression);
            item.ui_language = q.ui_language;
            item.syntax = Some(Syntax::Latex);
            examples.push(item);
        }
        if q.direction == Direction::Parse || q.locale.pack().regional.is_none() {
            return examples;
        }
        let ru = q.locale == Locale::Ru;
        let more: &[(Kind, &str)] = match section {
            Section::Text if ru => &[
                (Text, "220 В, 50 Гц"),
                (Text, "20×30×40 мм"),
                (Text, "от 1 до 2 с"),
                (Text, "4,7 кОм ±5%"),
            ],
            Section::Text => &[
                (Text, "220 V, 50 Hz"),
                (Text, "20×30×40 mm"),
                (Text, "4.7 kΩ ±5%"),
                (Text, "−20 °C"),
            ],
            Section::Markings if ru => &[
                (Marking, "X007β12"),
                (Marking, "ДТ-12/24α"),
                (Marking, "Δ12γ03"),
                (Marking, "ВП14-12М2, 220 В"),
            ],
            Section::Markings => &[
                (Marking, "X007β12"),
                (Marking, "DT-12/24α"),
                (Marking, "Δ12γ03"),
                (Marking, "VP14-12M2, 220 V"),
            ],
            Section::Measurements => &[(Unit, "2 µF"), (Unit, "5 N·m⁻²"), (Unit, "−20 °C")],
            Section::Calendar => &[(Date, "2026-12-31"), (Time, "09:30:45")],
            Section::Codes => &[(Code, "014-82")],
            Section::Mathematics => &[
                (Expression, "α=30°"),
                (Expression, "∫₀¹ x² dx"),
                (Expression, "√(x²+1)"),
            ],
            Section::Numbers => &[],
        };
        for &(kind, s) in more {
            let mut item = Request::new(s, q.locale, kind);
            item.ui_language = q.ui_language;
            examples.push(item);
        }
        examples
    }

    pub(super) fn examples(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let t = crate::tr();
        let section = self.request.kind.section();
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(t.examples(), 17., p.ink));
            let action = |ui: &mut Ui, label: &str| {
                ui.add(
                    Button::new(bold(label, 15., p.accent))
                        .corner_radius(10)
                        .stroke(Stroke::new(1., p.line))
                        .min_size(vec2(120., 34.))
                        .fill(p.panel),
                )
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            };
            if section == Section::Mathematics && action(ui, t.formula_examples()) {
                self.gallery_open = true;
            }
            for item in self.quick_examples() {
                let Input::Text(raw) = &item.input else {
                    continue;
                };
                let selected = item.kind == self.request.kind
                    && item.input == self.request.input
                    && item.form == self.request.form
                    && item.context.get("purpose") == self.request.context.get("purpose");
                let reverse = item.direction == Direction::Parse;
                let title = if item.context.contains_key("purpose") {
                    t.option_phone()
                } else {
                    labels::kind(item.kind)
                };
                let response = if !reverse
                    && matches!(
                        item.kind,
                        Kind::Expression | Kind::Fraction | Kind::MixedFraction | Kind::Scientific
                    ) {
                    preview::sample_button(ui, raw, item.kind, selected)
                } else {
                    let ordinal;
                    let name = if reverse {
                        title
                    } else if item.kind == Kind::Ordinal && item.form == Form::Mixed {
                        ordinal = labels::ordinal(item.locale);
                        &ordinal
                    } else {
                        raw.as_str()
                    };
                    ui.add(
                        Button::new(bold(name, 15., if selected { p.accent } else { p.ink }))
                            .corner_radius(10)
                            .fill(if selected { p.tint } else { p.panel })
                            .stroke(Stroke::new(1., if selected { p.accent } else { p.line }))
                            .min_size(vec2(66., 46.)),
                    )
                };
                if response
                    .on_hover_text(if reverse { raw.as_str() } else { title })
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.open_request(item);
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}
