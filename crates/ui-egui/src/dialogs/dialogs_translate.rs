//! Review › Language › Translate dialog: lets the user pick selection vs entire document,
//! choose a target language, inspect a live offline translation preview, and apply or replace
//! text via `review.translate`.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use egui::{Context, Ui};
use serde_json::{Value, json};
use wordcraft_doc::StoryRef;
use wordcraft_engine::cmd::translate::{LANGUAGES, translate_text};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// Maximum preview characters rendered inside the dialog preview card.
const MAX_PREVIEW_CHARS: usize = 360;

/// Opens the Translate dialog (`"translate"`).
pub(crate) fn open(app: &mut WordApp, name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "translate" {
        return None;
    }
    let scope = match params.get("scope").and_then(Value::as_str) {
        Some("document") => TranslateScope::Document,
        _ => TranslateScope::Selection,
    };
    let lang_idx = params
        .get("to")
        .and_then(Value::as_str)
        .and_then(|code| LANGUAGES.iter().position(|(c, _)| c.eq_ignore_ascii_case(code)))
        .unwrap_or(0);
    let dialog = TranslateDialog {
        state: TranslateState { scope, lang_idx, replace: params.get("replace").and_then(Value::as_bool).unwrap_or(true) },
        selection_text: read_selection_text(app),
        document_text: app.session.doc.plain_text(StoryRef::Body),
    };
    Some(open_with(app, parent, dialog, DialogHooks { prepare: Some(prepare_translate), settle: settle_translate }))
}

fn read_selection_text(app: &WordApp) -> String {
    if !app.session.sel.is_collapsed() {
        return app.session.selected_text();
    }
    app.session.doc.para_at(&app.session.sel.focus).map(|p| p.plain_text()).unwrap_or_default()
}

fn prepare_translate(app: &mut WordApp, id: DialogId) {
    let sel = read_selection_text(app);
    let doc = app.session.doc.plain_text(StoryRef::Body);
    if let Some(d) = app.dialog_host.get_mut_by_id::<TranslateDialog>(id) {
        d.selection_text = sel;
        d.document_text = doc;
    }
}

fn settle_translate(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<TranslateDialog>(id) {
        Some(DialogResult::Ok(params)) => {
            let _ = app.run("review.translate", params);
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum TranslateScope {
    #[default]
    Selection,
    Document,
}

impl TranslateScope {
    fn as_str(self) -> &'static str {
        match self {
            TranslateScope::Selection => "selection",
            TranslateScope::Document => "document",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TranslateState {
    scope: TranslateScope,
    lang_idx: usize,
    replace: bool,
}

impl Default for TranslateState {
    fn default() -> Self {
        Self { scope: TranslateScope::Selection, lang_idx: 0, replace: true }
    }
}

impl TranslateState {
    fn lang_code(&self) -> &'static str {
        LANGUAGES.get(self.lang_idx).map_or("es", |(code, _)| *code)
    }

    fn to_params(&self) -> Value {
        json!({
            "to": self.lang_code(),
            "scope": self.scope.as_str(),
            "replace": self.replace,
        })
    }
}

pub(crate) struct TranslateDialog {
    state: TranslateState,
    selection_text: String,
    document_text: String,
}

impl TranslateDialog {
    fn active_source(&self) -> &str {
        match self.state.scope {
            TranslateScope::Selection => &self.selection_text,
            TranslateScope::Document => &self.document_text,
        }
    }
}

impl StackDialog for TranslateDialog {
    type Result = Value;

    fn id(&self) -> DialogId {
        dialog_id("translate")
    }

    fn key(&self) -> Option<&str> {
        Some("translate")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Value> {
        Some(self.state.to_params())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Value>> {
        let source = self.active_source().to_owned();
        let out = FormDialog::new(Label::from(tl!("Translate").to_string()), Bind::bound(&mut self.state)).show(ui, |ui, _, state| {
            translate_body(ui, state, &source);
            !source.trim().is_empty()
        });
        match (out.accepted, out.closed) {
            (Some(state), _) => Some(DialogResult::Ok(state.to_params())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

fn translate_body(ui: &mut Ui, state: &mut TranslateState, source: &str) {
    let scope_entries = [
        Entry::new(0usize, tl!("Selection / Current paragraph").to_string()),
        Entry::new(1usize, tl!("Entire document").to_string()),
    ];
    let current_scope = if state.scope == TranslateScope::Document { 1usize } else { 0usize };
    let scope_label = Label::from(tl!("Translate:").to_string());
    let picked_scope = Field::new(scope_label.clone())
        .show(ui, |ui, _| Select::new(scope_label.clone(), Bind::given(current_scope), &scope_entries).show(ui).value().copied())
        .inner
        .flatten();
    if let Some(i) = picked_scope {
        state.scope = if i == 1 { TranslateScope::Document } else { TranslateScope::Selection };
    }

    let lang_entries: Vec<Entry<usize>> = LANGUAGES.iter().enumerate().map(|(i, (_, name))| Entry::new(i, tl!(name).to_string())).collect();
    let lang_label = Label::from(tl!("To language:").to_string());
    let picked_lang = Field::new(lang_label.clone())
        .show(ui, |ui, _| Select::new(lang_label.clone(), Bind::given(state.lang_idx), &lang_entries).show(ui).value().copied())
        .inner
        .flatten();
    if let Some(i) = picked_lang {
        state.lang_idx = i.min(LANGUAGES.len().saturating_sub(1));
    }

    Divider::horizontal().show(ui);

    let preview_text = if source.trim().is_empty() {
        tl!("Select text or type in the document to preview translation.").to_string()
    } else {
        let translated = translate_text(source, state.lang_code()).unwrap_or_else(|_| source.to_owned());
        truncate_preview(&translated)
    };
    GroupBox::new(tl!("Preview").to_string(), None).show(ui, |ui, _| {
        Stack::new().fill_width().show(ui, |ui, _| {
            let shade = if source.trim().is_empty() { Shade::Muted } else { Shade::Normal };
            Text::new(preview_text.clone()).shade(shade).show(ui);
            Text::new(tl!("Offline Folio glossary translation").to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
        });
    });

    Checkbox::new(Bind::bound(&mut state.replace))
        .label(Label::from(tl!("Replace text in document").to_string()))
        .id_salt("translateReplace")
        .show(ui);
}

fn truncate_preview(text: &str) -> String {
    let count = text.chars().count();
    if count <= MAX_PREVIEW_CHARS {
        return text.to_owned();
    }
    let head: String = text.chars().take(MAX_PREVIEW_CHARS).collect();
    format!("{head}…")
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef};
    use wordcraft_engine::Session;

    use crate::{Services, WordApp};

    #[test]
    fn translate_dialog_opens_and_applies_translation_on_confirm() {
        let mut app = WordApp::new(Session::new(Document::from_text("Hello world")), Services::default());
        app.run("select.all", json!({})).unwrap();
        let id = crate::dialogs::open(&mut app, "translate", &json!({"to": "es", "replace": true})).expect("translate dialog should open");

        let mut h = crate::test_harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let ctx = h.ctx.clone();
        h.state_mut().dialog_host.confirm_by_id(&ctx, id);
        h.run_steps(3);
        assert_eq!(h.state().session.doc.plain_text(StoryRef::Body), "Hola mundo");
    }
}
