//! Session-only drafts. The active request is the sole source of truth
//! for navigation, including requests loaded from JSON and the dictionaries.
use super::*;
use std::collections::BTreeMap;

struct Saved {
    request: Request,
    other_direction: Option<Request>,
    language: language::Draft,
    spellings: BTreeMap<Syntax, String>,
    show_answer: bool,
    settings: bool,
    pending: Fields,
}

#[derive(Default)]
pub(super) struct Navigation {
    drafts: BTreeMap<Kind, Saved>,
    last: BTreeMap<Section, Kind>,
}

impl Navigation {
    pub(super) fn invalidate_readings(&mut self) {
        for page in self.drafts.values_mut() {
            if matches!(page.request.kind, Kind::Text | Kind::Unit | Kind::Marking)
                && page.request.dictionaries.is_empty()
            {
                page.other_direction = None;
                page.pending.clear();
            }
        }
    }
}

impl Desktop {
    pub(super) fn example_request(&self, kind: Kind) -> Request {
        let locale = self.request.locale;
        let mut dir = self.request.direction;
        if forms(kind, locale, dir).is_empty() {
            dir = Direction::Render;
        }
        let mut q = Request::new(labels::example(kind, locale, dir), locale, kind);
        q.ui_language = self.request.ui_language;
        q.direction = dir;
        q
    }

    /// Explicit samples and JSON replace only the destination type's draft.
    pub(super) fn open_request(&mut self, next: Request) {
        self.refresh();
        let kind = self.request.kind;
        if kind != next.kind {
            self.navigation.last.insert(kind.section(), kind);
            self.navigation.drafts.insert(
                kind,
                Saved {
                    request: std::mem::replace(&mut self.request, next),
                    other_direction: self.other_direction.take(),
                    language: std::mem::take(&mut self.language),
                    spellings: std::mem::take(&mut self.spellings),
                    show_answer: self.show_answer,
                    settings: self.settings,
                    pending: std::mem::take(&mut self.pending),
                },
            );
            self.navigation.drafts.remove(&self.request.kind);
        } else {
            self.request = next;
            self.language = language::Draft::default();
            self.spellings.clear();
            self.other_direction = None;
            self.pending.clear();
        }
        self.show_answer = false;
        self.settings = false;
        self.copied = None;
        self.copied_syntax = None;
        self.refresh();
    }

    pub(super) fn goto_kind(&mut self, kind: Kind) {
        if self.request.kind == kind {
            return;
        }
        let Some(mut page) = self.navigation.drafts.remove(&kind) else {
            self.open_request(self.example_request(kind));
            return;
        };
        // Changing the interface language is global. Reading language,
        // grammar and direction belong to the individual draft.
        page.request.ui_language = self.request.ui_language;
        if let Some(other) = page.other_direction.as_mut() {
            other.ui_language = self.request.ui_language;
        }
        self.open_request(page.request);
        self.other_direction = page.other_direction;
        self.language = page.language;
        self.spellings = page.spellings;
        self.settings = page.settings;
        self.show_answer = page.show_answer;
        self.pending = page.pending;
    }

    pub(super) fn goto_section(&mut self, section: Section) {
        if section == self.request.kind.section() {
            return;
        }
        if let Some(kind) = self.navigation.last.get(&section).copied().or_else(|| {
            section
                .kinds()
                .iter()
                .copied()
                .find(|&k| !forms(k, self.request.locale, Direction::Render).is_empty())
        }) {
            self.goto_kind(kind);
        }
    }

    pub(super) fn navigation(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let width = ui.available_width();
        let columns = if width < 855. { 4 } else { Section::ALL.len() };
        let mut selected = self.request.kind.section();
        ui.spacing_mut().item_spacing = vec2(6., 5.);
        for row in Section::ALL.chunks(columns) {
            let cell = ((width + 6.) / row.len() as f32 - 6.).floor();
            ui.horizontal(|ui| {
                ui.spacing_mut().button_padding.x = 3.;
                for &section in row {
                    let active = section == selected;
                    let supported = self.navigation.last.contains_key(&section)
                        || section
                            .kinds()
                            .iter()
                            .any(|&k| !forms(k, self.request.locale, Direction::Render).is_empty());
                    let label = labels::section(section);
                    let button = Button::new(bold(
                        label,
                        if cell < 120. { 14. } else { 15. },
                        if active { WHITE } else { p.ink },
                    ))
                    .selected(active)
                    .corner_radius(9)
                    .min_size(vec2(cell, 35.))
                    .fill(if active { ACTION } else { p.panel })
                    .stroke(if active {
                        Stroke::NONE
                    } else {
                        Stroke::new(1., p.line)
                    });
                    let hint = section
                        .kinds()
                        .iter()
                        .map(|&kind| labels::kind(kind))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if ui
                        .add_enabled(supported, button)
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_text(format!("{} · {hint}", crate::tr().section_prompt()))
                        .clicked()
                    {
                        selected = section;
                    }
                }
            });
        }
        if selected != self.request.kind.section() {
            self.goto_section(selected);
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn dictionary_button(&mut self, ui: &mut Ui) {
        let p = colors(ui);
        let count = self.library.enabled();
        let t = crate::tr();
        let caption = if self.library.blocked() {
            format!("{}  !", t.dict_title())
        } else if count > 0 {
            format!("{}  ·  {count}", t.dict_title())
        } else {
            t.dict_title().into()
        };
        if ui
            .add(
                Button::new(bold(
                    caption,
                    15.,
                    if self.library.blocked() {
                        p.alert
                    } else {
                        p.accent
                    },
                ))
                .corner_radius(10)
                .stroke(Stroke::new(1., p.line))
                .min_size(vec2(120., 34.))
                .fill(if count == 0 { p.panel } else { p.tint }),
            )
            .on_hover_text(t.dict_help())
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            self.library.open();
        }
    }
}
