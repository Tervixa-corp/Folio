//! Thesaurus Pane (Review › Proofing › Thesaurus, Shift+F7): search synonyms and antonyms,
//! drill into related words with Back history, and insert or copy replacements.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props, Show, ShowContainer};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::runtime::memory::Remember as _;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::json;

use super::WordApp;

/// Persistent UI state for the Thesaurus task pane (stored via `cx.keep` per pane).
#[derive(Clone, Default)]
struct ThesaurusState {
    query: String,
    active: String,
    history: Vec<String>,
    initialized: bool,
}

/// Draws the Thesaurus task pane body.
pub(super) fn thesaurus(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let caret_word = word_at_selection(app);
    let mut insert_word: Option<String> = None;

    Stack::new().fill_width().show(ui, |ui, cx| {
        let st = &mut cx.keep::<ThesaurusState>();
        if !st.initialized && !caret_word.is_empty() {
            st.query = caret_word.clone();
            st.active = caret_word.clone();
            st.initialized = true;
        }

        let field = TextField::new(tl!("Search for synonyms").to_owned(), Bind::bound(&mut st.query))
            .placeholder(tl!("Enter a word…").to_owned())
            .submits()
            .show(ui);
        if field.submitted {
            let q = st.query.trim().to_owned();
            push_lookup(st, q);
        }

        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(tl!("Look Up").to_owned()).show(ui).clicked() {
                let q = st.query.trim().to_owned();
                push_lookup(st, q);
            }
            if Button::new(tl!("From Caret").to_owned()).enabled(!caret_word.is_empty()).show(ui).clicked() {
                push_lookup(st, caret_word.clone());
            }
            if Button::new(tl!("Back").to_owned())
                .icon(crate::icons::spec("chevronLeft"))
                .enabled(!st.history.is_empty())
                .show(ui)
                .clicked()
                && let Some(prev) = st.history.pop()
            {
                st.active = prev.clone();
                st.query = prev;
            }
        });

        let term = if st.active.is_empty() { st.query.trim().to_owned() } else { st.active.clone() };
        if term.is_empty() {
            Text::new(tl!("Select a word in your document or type one above.").to_owned())
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
            return;
        }

        let (syns, ants) = wordcraft_engine::cmd::review::thesaurus_lookup(&term);
        let mut drill: Option<String> = None;

        GroupBox::new(format!("{} ({})", tl!("Synonyms"), syns.len()), None).show(ui, |ui, _| {
            if syns.is_empty() {
                Text::new(tl!("No synonyms found in the offline thesaurus.").to_owned())
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);
            } else {
                for (i, word) in syns.iter().enumerate() {
                    word_row(ui, "syn", i, word, &mut drill, &mut insert_word);
                }
            }
        });

        if !ants.is_empty() {
            GroupBox::new(format!("{} ({})", tl!("Antonyms"), ants.len()), None).show(ui, |ui, _| {
                for (i, word) in ants.iter().enumerate() {
                    word_row(ui, "ant", i, word, &mut drill, &mut insert_word);
                }
            });
        }

        if let Some(next) = drill {
            push_lookup(st, next);
        }
    });

    if let Some(replacement) = insert_word {
        replace_with_word(app, &replacement);
        app.canvas.focus_page(&ctx);
    }
}

fn push_lookup(st: &mut ThesaurusState, word: String) {
    if word.is_empty() {
        return;
    }
    if !st.active.is_empty() && st.active != word {
        st.history.push(st.active.clone());
        if st.history.len() > 24 {
            st.history.remove(0);
        }
    }
    st.query = word.clone();
    st.active = word;
    st.initialized = true;
}

fn word_row(
    ui: &mut Ui,
    kind: &'static str,
    idx: usize,
    word: &str,
    drill: &mut Option<String>,
    insert_word: &mut Option<String>,
) {
    Row::new().wrap(true).show(ui, |ui, _| {
        if Button::new(word.to_owned()).id_salt((kind, "drill", idx)).show(ui).clicked() {
            *drill = Some(word.to_owned());
        }
        if Button::new(tl!("Insert").to_owned())
            .id_salt((kind, "ins", idx))
            .tooltip(tl!("Replace the selected word in the document").to_owned())
            .show(ui)
            .clicked()
        {
            *insert_word = Some(word.to_owned());
        }
    });
}

fn word_at_selection(app: &WordApp) -> String {
    let s = &app.session;
    let (a, b) = s.sel.ordered();
    if a != b && a.story == b.story && a.path == b.path {
        let picked = s.doc.para_at(&a).and_then(|p| p.text.get(a.off..b.off)).unwrap_or("").trim();
        if !picked.is_empty() && !picked.contains(char::is_whitespace) {
            return picked.to_owned();
        }
    }
    let Some(p) = s.doc.para_at(&s.sel.focus) else { return String::new() };
    let (wa, wb) = p.word_at(s.sel.focus.off);
    p.text.get(wa..wb).unwrap_or("").trim().to_owned()
}

fn replace_with_word(app: &mut WordApp, word: &str) {
    let (a, b) = app.session.sel.ordered();
    if a == b
        && let Some(p) = app.session.doc.para_at(&a)
    {
        let (wa, wb) = p.word_at(a.off);
        if wb > wa {
            let mut start = a.clone();
            let mut end = a;
            start.off = wa;
            end.off = wb;
            app.session.sel = wordcraft_engine::Selection { anchor: start, focus: end };
        }
    }
    let _ = app.run("text.insert", json!({"text": word}));
}
