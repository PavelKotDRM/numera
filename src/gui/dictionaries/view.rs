use super::*;

fn kind_label(kind: EntryKind) -> &'static str {
    let t = crate::tr();
    match kind {
        EntryKind::Term => t.dict_term(),
        EntryKind::Marking => t.dict_part(),
        EntryKind::Pattern => t.dict_pattern(),
        EntryKind::Unit => t.dict_unit(),
    }
}

const KINDS: [EntryKind; 4] = [
    EntryKind::Term,
    EntryKind::Marking,
    EntryKind::Pattern,
    EntryKind::Unit,
];

pub(super) fn input_kind(kind: EntryKind) -> Kind {
    match kind {
        EntryKind::Unit => Kind::Unit,
        EntryKind::Marking | EntryKind::Pattern => Kind::Marking,
        EntryKind::Term => Kind::Text,
    }
}

fn example_key(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Term => "ОТК",
        EntryKind::Marking => "ВП",
        EntryKind::Pattern => "ВП{1}-{2}М{3}",
        EntryKind::Unit => "сб.ед.",
    }
}

pub(super) fn example_input(e: &DictionaryEntry) -> String {
    match e.kind {
        EntryKind::Pattern => {
            let mut s = e.key.clone();
            for (i, n) in ["14", "12", "2", "3", "4", "5", "6", "7", "8"]
                .iter()
                .enumerate()
            {
                s = s.replace(&format!("{{{}}}", i + 1), n);
            }
            s
        }
        EntryKind::Marking if !e.key.contains(char::is_numeric) => format!("{}14-12М2", e.key),
        EntryKind::Marking => e.key.clone(),
        EntryKind::Unit => format!("2 {}", e.key),
        EntryKind::Term => e.key.clone(),
    }
}

fn primary(ui: &mut Ui, caption: &str, destructive: bool) -> bool {
    let fill = if destructive {
        Color32::from_rgb(161, 48, 46)
    } else {
        ACTION
    };
    ui.add(
        Button::new(bold(caption, 15., WHITE))
            .corner_radius(9)
            .fill(fill)
            .min_size(vec2(110., 37.)),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn field(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    limit: usize,
    focus: bool,
) -> bool {
    let p = colors(ui);
    let response = ui
        .horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(116., 34.),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.set_width(116.);
                    ui.add(Label::new(bold(label, 14., p.muted)).wrap());
                },
            );
            ui.add(
                TextEdit::singleline(value)
                    .id_salt(("dict_field", label))
                    .desired_width(f32::INFINITY)
                    .char_limit(limit + 1)
                    .margin(vec2(9., 7.))
                    .hint_text(hint),
            )
        })
        .inner;
    if focus {
        response.request_focus();
    }
    response.changed()
}

fn dialog_title(page: Page) -> &'static str {
    let t = crate::tr();
    match page {
        Page::List => t.dict_title(),
        Page::Name(true) => t.dict_new(),
        Page::Name(false) => t.dict_rename(),
        Page::Edit(None) => t.dict_add(),
        Page::Edit(Some(_)) => t.dict_edit_title(),
        Page::Delete(_) => t.dict_confirmation(),
    }
}

impl Editor {
    pub(super) fn show(&mut self, ctx: &egui::Context, locale: Locale) {
        let t = crate::tr();
        let bounds = ctx.content_rect();
        let width = (bounds.width() - 92.).clamp(280., 754.);
        let height = (bounds.height() - 164.).clamp(200., 578.);
        let page = self.page;
        let modal = egui::Modal::new(Id::unique("user_dictionaries"))
            .backdrop_color(Color32::from_black_alpha(148))
            .frame(
                Frame::window(&ctx.style_of(ctx.theme()))
                    .inner_margin(21)
                    .corner_radius(18),
            )
            .show(ctx, |ui| {
                ui.set_width(width);
                let p = colors(ui);
                ui.horizontal(|ui| {
                    ui.label(bold(dialog_title(page), 21., p.ink));
                    if matches!(page, Page::Edit(_)) && width > 500. {
                        ui.add_sized(
                            [width - 310., 32.],
                            Label::new(text(&self.library.list[self.selected].name, 15., p.muted))
                                .truncate(),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if page == Page::List {
                            if ui
                                .add(Button::new(bold("×", 22., p.muted)).frame(false))
                                .on_hover_text(t.gallery_close())
                                .clicked()
                            {
                                self.visible = false;
                            }
                        } else if link(ui, t.dict_cancel()) {
                            self.go(Page::List);
                        }
                    });
                });
                ui.add_space(3.);
                if page != self.page {
                    return;
                }
                let mut scroll = ScrollArea::vertical()
                    .id_salt(("dict_page", page))
                    .auto_shrink([false, true])
                    .max_height(height);
                if self.focus {
                    scroll = scroll.vertical_scroll_offset(0.);
                }
                let focus = std::mem::take(&mut self.focus);
                scroll.show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match page {
                        Page::List => self.browse(ui, locale, height),
                        Page::Edit(_) => self.edit_entry(ui, focus),
                        Page::Name(_) => {
                            if field(
                                ui,
                                t.dict_name(),
                                &mut self.name,
                                t.dict_name_hint(),
                                limits::FIELD_BYTES,
                                focus,
                            ) {
                                self.error = None;
                            }
                        }
                        Page::Delete(row) => {
                            let d = &self.library.list[self.selected];
                            let question = match row {
                                Some(i) => t.dict_entry_confirm(&d.entries[i].key, &d.name),
                                None => t.dict_delete_confirm(&d.name),
                            };
                            ui.label(text(question, 17., p.ink));
                        }
                    }
                });
                if page != self.page {
                    return;
                }
                if let Some(err) = &self.error {
                    ui.add(Label::new(text(err, 14., p.alert)).wrap().selectable(true));
                } else if page == Page::List {
                    ui.horizontal(|ui| {
                        if let Some(state) = &self.notice {
                            ui.label(bold(state, 14., p.accent));
                        }
                        if let Some(path) = &self.library.path {
                            let file = path.display().to_string();
                            ui.add(
                                Label::new(text(&file, 13., p.muted))
                                    .truncate()
                                    .selectable(true),
                            )
                            .on_hover_text(file);
                        }
                    });
                }
                if page != Page::List {
                    ui.add_space(2.);
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        let (caption, remove) = match page {
                            Page::Delete(_) => (t.dict_delete(), true),
                            Page::Name(true) => (t.dict_create(), false),
                            _ => (t.dict_save(), false),
                        };
                        if primary(ui, caption, remove)
                            || (!remove
                                && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter)))
                        {
                            self.save_page();
                        }
                        if let Page::Edit(Some(i)) = page
                            && page == self.page
                            && ui
                                .add(Button::new(text(t.dict_delete(), 15., p.alert)).frame(false))
                                .clicked()
                        {
                            self.go(Page::Delete(Some(i)));
                        }
                    });
                }
            });
        if modal.should_close() && page == Page::List && self.page == page {
            self.visible = false;
        } else if page != Page::List && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.go(Page::List);
        }
        if self.page != page {
            ctx.request_repaint();
        }
    }

    fn browse(&mut self, ui: &mut Ui, locale: Locale, height: f32) {
        let t = crate::tr();
        let p = colors(ui);
        let empty = self.library.list.is_empty();
        if let Some(error) = &self.library.blocked {
            ui.label(text(error, 16., p.alert));
            if ui.button(t.dict_load()).clicked() {
                self.reload();
            }
            return;
        }
        if empty {
            ui.label(text(t.dict_empty(), 16., p.muted));
            ui.add_space(7.);
        }
        ui.horizontal_wrapped(|ui| {
            if primary(ui, t.dict_new(), false) {
                self.go(Page::Name(true));
            }
            if ui.button(t.dict_import()).clicked() {
                self.import_file();
            }
            if empty {
                if ui.button(t.dict_sample()).clicked() {
                    self.import(parse_dictionaries(DEMO));
                }
            } else if self.library.list.len() > 1 {
                ui.menu_button(t.dict_export(), |ui| {
                    if ui.button(t.dict_export_one()).clicked() {
                        ui.close();
                        self.export_file(false);
                    }
                    if ui.button(t.dict_export_all()).clicked() {
                        ui.close();
                        self.export_file(true);
                    }
                });
            } else if ui.button(t.dict_export()).clicked() {
                self.export_file(false);
            }
            if self.library.path.is_some() && link(ui, t.dict_load()) {
                self.reload();
            }
        });
        if empty || self.library.list.is_empty() {
            return;
        }
        let current = self.selected;
        let count = self.library.list.len();
        let mut selected = current;
        let mut enabled = self.library.list[current].enabled;
        let mut moved = current;
        ui.add_space(1.);
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("user_dict_choice")
                .width((ui.available_width() - 426.).clamp(164., 315.))
                .selected_text(&self.library.list[current].name)
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, d) in self.library.list.iter().enumerate() {
                        ui.selectable_value(&mut selected, i, &d.name);
                    }
                });
            ui.checkbox(&mut enabled, t.dict_enabled());
            if count > 1 {
                if ui
                    .add_enabled(current > 0, Button::new("↑"))
                    .on_hover_text(t.dict_up())
                    .clicked()
                {
                    moved -= 1;
                }
                if ui
                    .add_enabled(current + 1 < count, Button::new("↓"))
                    .on_hover_text(t.dict_down())
                    .clicked()
                {
                    moved += 1;
                }
            }
            if link(ui, t.dict_rename()) {
                self.go(Page::Name(false));
            }
            if ui
                .add(Button::new(text(t.dict_delete_dict(), 14., p.alert)).frame(false))
                .clicked()
            {
                self.go(Page::Delete(None));
            }
        });
        if current != selected {
            self.select(selected);
        } else if moved != current || enabled != self.library.list[current].enabled {
            let mut list = self.library.list.clone();
            list[current].enabled = enabled;
            list.swap(current, moved);
            self.commit(list, moved);
        }
        if count > 1 {
            ui.label(text(t.dict_priority(), 13., p.muted));
        }
        ui.separator();
        let mut top = false;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 166.).max(96.);
            if ui
                .add(
                    TextEdit::singleline(&mut self.query)
                        .hint_text(t.dict_search())
                        .desired_width(w)
                        .margin(vec2(9., 8.)),
                )
                .changed()
            {
                self.filter();
                top = true;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, t.dict_add(), false) {
                    self.go(Page::Edit(None));
                }
            });
        });
        let total = self.library.list[self.selected].entries.len();
        if self.rows.is_empty() {
            ui.add_space(6.);
            ui.label(text(
                if total == 0 {
                    t.dict_no_entries()
                } else {
                    t.dict_no_hits()
                },
                16.,
                p.muted,
            ));
            ui.add_space(9.);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(text(t.dict_entries(self.rows.len()), 14., p.muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(text(locale.native_name(), 14., p.muted));
            });
        });
        let mut area = ScrollArea::vertical()
            .id_salt(("user_dict_entries", self.selected))
            .auto_shrink([false, true])
            .max_height((height - 229.).max(155.));
        if top {
            area = area.vertical_scroll_offset(0.);
        }
        let mut edit = None;
        area.show_rows(ui, 60., self.rows.len(), |ui, range| {
            for &i in &self.rows[range] {
                let e = &self.library.list[self.selected].entries[i];
                let width = ui.available_width();
                ui.allocate_ui_with_layout(
                    vec2(width, 60.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_height(60.);
                        let key_width = (width * 0.25).clamp(74., 167.);
                        let b = Button::new(bold(&e.key, 16., p.accent))
                            .fill(p.tint)
                            .corner_radius(9)
                            .stroke(Stroke::NONE)
                            .truncate();
                        if ui
                            .add_sized([key_width, 42.], b)
                            .on_hover_text(format!("{} · {}", t.dict_try(), e.key))
                            .clicked()
                        {
                            self.insert = Some((input_kind(e.kind), example_input(e)));
                            self.visible = false;
                        }
                        let action = (width * 0.3).clamp(82., 110.);
                        let w = (width - key_width - action - 26.).max(68.);
                        ui.allocate_ui_with_layout(
                            vec2(w, 52.),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(w);
                                ui.add(Label::new(bold(e.reading(locale), 16., p.ink)).truncate())
                                    .on_hover_text(format!("{}\n{}\n{}", e.ru, e.en, e.zh));
                                ui.add(
                                    Label::new(text(kind_label(e.kind), 13., p.muted)).truncate(),
                                );
                            },
                        );
                        if ui
                            .add_sized([action, 34.], Button::new(t.dict_edit()).truncate())
                            .clicked()
                        {
                            edit = Some(i);
                        }
                    },
                );
            }
        });
        if let Some(i) = edit {
            self.go(Page::Edit(Some(i)));
        }
    }

    fn edit_entry(&mut self, ui: &mut Ui, focus: bool) {
        let t = crate::tr();
        let p = colors(ui);
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(bold(t.dict_kind(), 14., p.muted));
            for kind in KINDS {
                changed |= ui
                    .selectable_value(&mut self.draft.kind, kind, kind_label(kind))
                    .changed();
            }
        });
        let kind = self.draft.kind;
        let hint = match kind {
            EntryKind::Term => t.dict_term_hint(),
            EntryKind::Marking => t.dict_part_hint(),
            EntryKind::Pattern => t.dict_pattern_hint(),
            EntryKind::Unit => t.dict_unit_hint(),
        };
        ui.label(text(hint, 14., p.muted));
        let empty = self.draft.key.is_empty()
            && [&self.draft.ru, &self.draft.en, &self.draft.zh]
                .iter()
                .all(|s| s.is_empty());
        if ui.add_enabled_ui(empty, |ui| link(ui, t.dict_fill())).inner {
            self.draft = if kind == EntryKind::Pattern {
                DictionaryEntry::new(
                    example_key(kind),
                    kind,
                    "выключатель серии {1}, исполнение {2}, модификация {3}",
                    "series {1} switch, variant {2}, modification {3}",
                    "{1} 系列开关，{2} 型，改型 {3}",
                )
            } else {
                parse_dictionaries(DEMO)
                    .expect("tested dictionary")
                    .remove(0)
                    .entries
                    .into_iter()
                    .find(|e| e.kind == kind)
                    .expect("example for each kind")
            };
            changed = true;
        }
        let e = &mut self.draft;
        changed |= field(
            ui,
            t.dict_key(),
            &mut e.key,
            example_key(kind),
            limits::FIELD_BYTES,
            focus,
        );
        for (locale, val) in READINGS.into_iter().zip([&mut e.ru, &mut e.en, &mut e.zh]) {
            changed |= field(
                ui,
                locale.native_name(),
                val,
                "",
                limits::READING_BYTES,
                false,
            );
        }
        if kind == EntryKind::Unit {
            ui.collapsing(t.dict_forms(), |ui| {
                let f = e.forms.get_or_insert_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label(text(t.field_gender(), 14., p.muted));
                    for (g, label) in [
                        (UnitGender::Masculine, t.option_masculine()),
                        (UnitGender::Feminine, t.option_feminine()),
                        (UnitGender::Neuter, t.option_neuter()),
                    ] {
                        changed |= ui.selectable_value(&mut f.gender, g, label).changed();
                    }
                });
                for (label, val, example) in [
                    ("RU · 2–4", &mut f.ru_few, "сборочные единицы"),
                    ("RU · 5–20", &mut f.ru_many, "сборочных единиц"),
                    (t.dict_decimal(), &mut f.ru_decimal, "сборочной единицы"),
                    (t.dict_acc(), &mut f.ru_accusative, "сборочную единицу"),
                    ("EN · 2+", &mut f.en_plural, "assemblies"),
                ] {
                    changed |= field(ui, label, val, example, limits::READING_BYTES, false);
                }
            });
        }
        ui.separator();
        let mut preview = false;
        ui.horizontal(|ui| {
            let input = TextEdit::singleline(&mut self.sample)
                .desired_width((ui.available_width() - 191.).max(95.))
                .hint_text(example_input(e))
                .margin(vec2(9., 7.))
                .char_limit(180);
            changed |= ui.add(input).changed();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                preview = ui.button(t.dict_preview()).clicked()
            });
        });
        if changed {
            self.preview.clear();
            self.error = None;
        }
        if preview {
            self.preview_entry();
        }
        for (l, s) in &self.preview {
            ui.horizontal_top(|ui| {
                ui.add_sized([55., 21.], Label::new(bold(l.as_str(), 14., p.accent)));
                ui.add(Label::new(text(s, 15., p.ink)).wrap().selectable(true));
            });
        }
    }
}
