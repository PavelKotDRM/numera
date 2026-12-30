//! The desktop library is separate from Request. Copying an example, a
//! result or the request JSON must not export anyone's private dictionaries.
use super::*;
use crate::{
    DictionaryEntry, EntryKind, ErrorCode, UnitGender, UserDictionary, parse_dictionaries,
    read_dictionaries,
};
use storage::Library;

mod storage;
mod view;

const DEMO: &[u8] = include_bytes!("../../examples/dictionaries.json");
const READINGS: [Locale; 3] = [Locale::Ru, Locale::En, Locale::Zh];

#[derive(Clone, Copy, PartialEq, Default, Hash, Debug)]
enum Page {
    #[default]
    List,
    Name(bool),
    Edit(Option<usize>),
    Delete(Option<usize>),
}

#[derive(Default)]
pub(super) struct Editor {
    library: Library,
    visible: bool,
    selected: usize,
    page: Page,
    name: String,
    draft: DictionaryEntry,
    sample: String,
    preview: Vec<(Locale, String)>,
    query: String,
    rows: Vec<usize>,
    error: Option<String>,
    notice: Option<String>,
    focus: bool,
    changed: bool,
    insert: Option<(Kind, String)>,
}

impl Editor {
    pub(super) fn local() -> Self {
        Self {
            library: Library::local(),
            ..Self::default()
        }
    }

    pub(super) fn active(&self) -> &crate::DictionarySet {
        &self.library.active
    }

    pub(super) fn enabled(&self) -> usize {
        self.library.list.iter().filter(|d| d.enabled).count()
    }

    pub(super) fn blocked(&self) -> bool {
        self.library.blocked.is_some()
    }

    pub(super) fn open(&mut self) {
        self.visible = true;
        self.go(Page::List);
        self.filter();
    }

    fn go(&mut self, page: Page) {
        self.page = page;
        self.focus = true;
        self.preview.clear();
        self.error = None;
        self.notice = None;
        match page {
            Page::Name(new) => {
                self.name = if new {
                    String::new()
                } else {
                    self.library.list[self.selected].name.clone()
                }
            }
            Page::Edit(i) => {
                self.draft = i
                    .map(|n| self.library.list[self.selected].entries[n].clone())
                    .unwrap_or_default();
                self.sample.clear();
            }
            _ => {}
        }
    }

    fn filter(&mut self) {
        self.rows.clear();
        let Some(dict) = self.library.list.get(self.selected) else {
            return;
        };
        let query = self.query.trim().to_lowercase();
        for (i, e) in dict.entries.iter().enumerate() {
            if query.is_empty()
                || [&e.key, &e.ru, &e.en, &e.zh]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
            {
                self.rows.push(i);
            }
        }
        if !self.query.trim().is_empty() {
            self.rows
                .sort_by_key(|&i| dict.entries[i].key != self.query.trim());
        }
    }

    fn select(&mut self, current: usize) {
        self.selected = current.min(self.library.list.len().saturating_sub(1));
        self.go(Page::List);
        self.query.clear();
        self.filter();
    }

    fn commit(&mut self, next: Vec<UserDictionary>, select: usize) {
        match self.library.save(next) {
            Ok(()) => {
                self.select(select);
                self.notice = Some(crate::tr().dict_saved().into());
                self.changed = true;
            }
            Err(err) => self.error = Some(err.message),
        }
    }

    // The preview and save actions must validate the exact same entry.
    fn prepared_entry(&self) -> DictionaryEntry {
        let mut value = self.draft.clone();
        for s in [&mut value.key, &mut value.ru, &mut value.en, &mut value.zh] {
            *s = s.trim().to_owned();
        }
        if value.kind == EntryKind::Unit
            && let Some(f) = &mut value.forms
        {
            for s in [
                &mut f.ru_few,
                &mut f.ru_many,
                &mut f.ru_decimal,
                &mut f.ru_accusative,
                &mut f.en_plural,
            ] {
                *s = s.trim().to_owned();
            }
            if f == &Default::default() {
                value.forms = None;
            }
        } else {
            value.forms = None;
        }
        value
    }

    fn save_page(&mut self) {
        let i = self.selected;
        let mut next = self.library.list.clone();
        let mut select = i;
        match self.page {
            Page::List => return,
            Page::Name(true) => {
                select = next.len();
                next.push(UserDictionary::new(self.name.trim()));
            }
            Page::Name(false) => next[i].name = self.name.trim().into(),
            Page::Edit(row) => {
                let value = self.prepared_entry();
                if let Some(row) = row {
                    next[i].entries[row] = value;
                } else {
                    next[i].entries.push(value);
                }
            }
            Page::Delete(Some(row)) => {
                next[i].entries.remove(row);
            }
            Page::Delete(None) => {
                next.remove(i);
            }
        }
        self.commit(next, select);
    }

    fn preview_entry(&mut self) {
        self.error = None;
        self.preview.clear();
        let mut d = UserDictionary::new("Preview");
        let e = self.prepared_entry();
        let code = view::example_input(&e);
        d.entries.push(e);
        let set = match crate::DictionarySet::compile(&[d]) {
            Ok(s) => s,
            Err(err) => {
                self.error = Some(err.message);
                return;
            }
        };
        let sample = if self.sample.trim().is_empty() {
            code.as_str()
        } else {
            self.sample.trim()
        };
        let mut preview = Vec::new();
        for l in READINGS {
            match set.convert(&Request::new(sample, l, view::input_kind(self.draft.kind))) {
                Ok(Outcome::Complete(a)) => preview.push((l, a.text)),
                Err(err) => {
                    self.error = Some(err.message);
                    return;
                }
                _ => return,
            }
        }
        self.preview = preview;
    }

    fn import(&mut self, incoming: Result<Vec<UserDictionary>, Error>) {
        match incoming {
            Ok(list) if list.is_empty() => {
                self.error = Some(crate::tr().dict_import_empty().into())
            }
            Ok(list) => {
                let mut next = self.library.list.clone();
                let (index, count) = (next.len(), list.len());
                next.extend(list);
                self.commit(next, index);
                if self.error.is_none() {
                    self.notice = Some(crate::tr().dict_imported(count));
                }
            }
            Err(err) => self.error = Some(err.message),
        }
    }

    fn import_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title(crate::tr().dict_import())
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            let loaded = std::fs::File::open(path)
                .map_err(|e| Error::new(ErrorCode::InvalidFormat, crate::tr().io_error(e)))
                .and_then(read_dictionaries);
            self.import(loaded);
        }
    }

    fn export_file(&mut self, all: bool) {
        let t = crate::tr();
        if let Some(path) = rfd::FileDialog::new()
            .set_title(if all {
                t.dict_export_all()
            } else {
                t.dict_export_one()
            })
            .set_file_name(if all {
                "numera-dictionaries.json"
            } else {
                "numera-dictionary.json"
            })
            .add_filter("JSON", &["json"])
            .save_file()
        {
            match self.library.export(&path, (!all).then_some(self.selected)) {
                Ok(()) => {
                    self.error = None;
                    self.notice = Some(t.dict_saved().into());
                }
                Err(e) => self.error = Some(e.message),
            }
        }
    }

    fn reload(&mut self) {
        match self.library.reload() {
            Ok(()) => {
                self.select(self.selected);
                self.changed = true;
            }
            Err(err) => self.error = Some(err.message),
        }
    }
}

impl Desktop {
    pub(super) fn user_dictionaries(&mut self, ctx: &egui::Context) {
        if !self.library.visible {
            return;
        }
        self.library.show(ctx, self.request.locale);
        if std::mem::take(&mut self.library.changed) {
            self.navigation.invalidate_readings();
            if matches!(self.request.kind, Kind::Unit | Kind::Text | Kind::Marking)
                && self.request.dictionaries.is_empty()
            {
                self.other_direction = None;
                self.pending.clear();
            }
            self.copied = None;
            self.result = self.library.active().convert(&self.request);
            ctx.request_repaint();
        }
        if let Some((kind, input)) = self.library.insert.take() {
            let mut next = Request::new(input, self.request.locale, kind);
            next.ui_language = self.request.ui_language;
            self.open_request(next);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_a_saved_entry_is_transactional_and_matches_its_preview() {
        let mut editor = Editor::default();
        editor.import(parse_dictionaries(DEMO));
        let original = editor.library.list.clone();
        assert_eq!(original.len(), 1);
        editor.import(parse_dictionaries(DEMO));
        assert!(editor.error.is_some());
        assert_eq!(editor.library.list, original);

        editor.go(Page::Name(false));
        editor.name = " Цех 1 ".into();
        editor.save_page();
        assert_eq!(editor.library.list[0].name, "Цех 1");
        editor.query = "压力".into();
        editor.filter();
        assert_eq!(editor.rows.len(), 1);
        let row = editor.rows[0];
        editor.go(Page::Edit(Some(row)));
        assert_eq!(editor.draft.kind, EntryKind::Pattern);
        editor.draft.zh.clear();
        editor.save_page();
        assert!(editor.error.is_some());
        assert_eq!(editor.page, Page::Edit(Some(row)));
        assert_eq!(editor.library.list[0].entries, original[0].entries);

        editor.draft = DictionaryEntry::new(
            " ВП{1}-{2}М{3} ",
            EntryKind::Pattern,
            " вариант {1} {2} {3} ",
            "series {1}, type {2}, version {3}",
            "{1} 系列 {2} 型 {3} 版",
        );
        editor.preview_entry();
        assert!(editor.error.is_none(), "{:?}", editor.error);
        let preview = editor.preview.clone();
        assert_eq!(preview.len(), 3);
        assert!(
            preview
                .iter()
                .any(|(_, s)| s == "вариант четырнадцать двенадцать два")
        );
        assert_eq!(editor.library.list[0].entries, original[0].entries);
        editor.save_page();
        assert_eq!(editor.page, Page::List);
        for (locale, expected) in preview {
            let request = Request::new("ВП14-12М2", locale, Kind::Marking);
            let Outcome::Complete(out) = editor.active().convert(&request).unwrap() else {
                panic!()
            };
            assert_eq!(out.text, expected);
        }
        editor.go(Page::Delete(None));
        editor.save_page();
        assert!(editor.library.list.is_empty());
        assert!(editor.active().is_empty());
        assert!(editor.rows.is_empty());
    }
}
