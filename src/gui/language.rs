//! Changing the reading language must preserve the amount, unit, phone
//! number and time. Only regenerate spoken input produced by this application.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Draft {
    pub(super) spelling: Option<(Locale, String)>,
    grammar: BTreeMap<Locale, Fields>,
}

fn grammar_field(key: &str) -> bool {
    matches!(
        key,
        "gender" | "case" | "number" | "animacy" | "noun" | "noun_form" | "profile" | "style"
    )
}

fn compatible_context(q: &mut Request) {
    let fields = context_fields(q.kind, q.locale, q.form);
    q.context.retain(|key, value| {
        fields
            .iter()
            .any(|f| f.field == *key && (f.allowed.is_empty() || f.allowed.contains(value)))
    });
}

fn switch(q: &mut Request, locale: Locale, grammar: Option<&Fields>) {
    q.locale = locale;
    q.context.retain(|key, _| !grammar_field(key));
    if let Some(fields) = grammar {
        q.context.extend(fields.clone());
    }
    if !forms(q.kind, locale, q.direction).contains(&q.form) {
        q.form = Form::Words;
    }
    compatible_context(q);
}

impl Desktop {
    // Commas may denote fractions or thousands. Limit replacement to
    // validated numeric fields. Never rewrite prose, formula syntax or codes.
    fn localize_number(
        &self,
        source: &Request,
        target: &mut Request,
        saved: &mut Option<(Locale, String)>,
    ) {
        if source.direction != Direction::Render
            || !matches!(
                source.kind,
                Kind::Integer
                    | Kind::Decimal
                    | Kind::Currency
                    | Kind::Percent
                    | Kind::Unit
                    | Kind::Scientific
                    | Kind::Fraction
                    | Kind::MixedFraction
                    | Kind::Ratio
                    | Kind::Power
                    | Kind::Ordinal
            )
            || source.syntax.is_some_and(|s| s != Syntax::Text)
        {
            return;
        }
        let Input::Text(raw) = &source.input else {
            return;
        };
        let comma = |l: Locale| l.pack().numbers.comma.is_some();
        if let Some((original, text)) = saved.as_ref()
            && comma(*original) == comma(target.locale)
        {
            target.input = text.clone().into();
            return;
        }
        if !raw.contains(',') || comma(source.locale) == comma(target.locale) {
            return;
        }
        let mut candidate = target.clone();
        let sep = if comma(source.locale) { "." } else { " " };
        candidate.input = raw.replace(',', sep).into();
        let lib = self.library.active();
        if let Ok(Outcome::Complete(old)) = lib.convert(source)
            && let Ok(Outcome::Complete(new)) = lib.convert(&candidate)
            && old.value == new.value
        {
            *saved = Some((source.locale, raw.clone()));
            target.input = candidate.input;
        }
    }

    pub(super) fn change_locale(&mut self, locale: Locale) {
        if self.request.locale == locale {
            return;
        }
        self.refresh();
        let mut next = self.request.clone();
        let mut draft = std::mem::take(&mut self.language);
        let mut pair = None;
        if forms(next.kind, locale, next.direction).is_empty()
            && let Some(&kind) = Kind::ALL
                .iter()
                .find(|&&kind| !forms(kind, locale, next.direction).is_empty())
        {
            next.kind = kind;
            next.syntax = None;
            next.context.clear();
            self.settings = false;
            draft = Draft::default();
        } else if matches!(next.kind, Kind::Integer | Kind::Ordinal) {
            let mut grammar = next.context.clone();
            grammar.retain(|key, _| grammar_field(key));
            draft.grammar.insert(next.locale, grammar);
        }
        let grammar = draft.grammar.get(&locale);
        switch(&mut next, locale, grammar);
        if next.kind == self.request.kind {
            if next.direction == Direction::Render {
                self.localize_number(&self.request, &mut next, &mut draft.spelling);
            } else if let Some(source) = self.other_direction.as_ref()
                && source.kind == next.kind
                && source.direction == Direction::Render
            {
                let mut translated = source.clone();
                switch(&mut translated, locale, grammar);
                self.localize_number(source, &mut translated, &mut draft.spelling);
                let mut reading = translated.clone();
                reading.form = if next.form == Form::Evaluate {
                    Form::Words
                } else {
                    next.form
                };
                compatible_context(&mut reading);
                if locale == Locale::Ru
                    && (reading.kind == Kind::Ordinal
                        || matches!(reading.form, Form::Mixed | Form::Ordinal))
                    && !reading.context.keys().any(|key| grammar_field(key))
                {
                    reading.context.insert("profile".into(), "citation".into());
                }
                if let Ok(Outcome::Complete(out)) = self.library.active().convert(&reading) {
                    next.input = out.text.into();
                    if next.kind == Kind::Unit {
                        next.context = out.applied_context;
                    }
                    pair = Some(translated);
                }
            } else if matches!(&next.input,Input::Text(s) if s==labels::request_example(&self.request))
            {
                // A reverse quick example may have different values per locale.
                // Reuse the parsed number or amount before choosing a sample.
                let mut example = labels::request_example(&next).to_owned();
                if let Ok(Outcome::Complete(old)) = &self.result {
                    let mut q = next.clone();
                    q.direction = Direction::Render;
                    q.input = old.value.clone().into();
                    if let Ok(Outcome::Complete(a)) = self.library.active().convert(&q)
                        && a.value == old.value
                    {
                        example = a.text;
                        pair = Some(q);
                    }
                }
                next.input = example.into();
            }
        }
        self.request = next;
        self.refresh();
        self.other_direction = pair;
        self.language = draft;
    }
}
