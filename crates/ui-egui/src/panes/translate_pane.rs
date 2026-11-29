//! Translator Task Pane (Review › Language › Translate): non-blocking docked translation sidebar
//! for Selection or Full Document with live preview and one-click Insert.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Props, Show, ShowContainer};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::runtime::memory::Remember as _;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::json;
use wordcraft_doc::StoryRef;
use wordcraft_engine::cmd::translate::{LANGUAGES, translate_text};

use super::WordApp;

/// Persistent UI state for the docked Translator task pane.
#[derive(Clone, Default)]
struct TranslatePaneState {
    lang_idx: usize,
    scope_document: bool,
}

/// Draws the Translator task pane body.
pub(super) fn translate(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let sel_text = selected_source_text(app);
    let doc_text = app.session.doc.plain_text(StoryRef::Body);
    let mut apply_req: Option<(&'static str, bool)> = None;

    Stack::new().fill_width().show(ui, |ui, cx| {
        let st = &mut cx.keep::<TranslatePaneState>();
        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(tl!("Selection").to_owned()).selected(!st.scope_document).show(ui).clicked() {
                st.scope_document = false;
            }
            if Button::new(tl!("Document").to_owned()).selected(st.scope_document).show(ui).clicked() {
                st.scope_document = true;
            }
        });

        let entries: Vec<Entry<usize>> = LANGUAGES.iter().enumerate().map(|(i, (_, name))| Entry::new(i, tl!(name).to_owned())).collect();
        let lang_label = Label::from(tl!("To").to_owned());
        if let Some(i) = Select::new(lang_label, Bind::given(st.lang_idx), &entries).show(ui).value().copied() {
            st.lang_idx = i.min(LANGUAGES.len().saturating_sub(1));
        }
        let target_code = LANGUAGES.get(st.lang_idx).map_or("es", |(code, _)| *code);

        let src = if st.scope_document || sel_text.is_empty() { &doc_text } else { &sel_text };
        let preview_src: String = src.chars().take(400).collect();
        let preview_out = translate_text(&preview_src, target_code).unwrap_or_default();

        GroupBox::new(tl!("Original").to_owned(), None).show(ui, |ui, _| {
            if preview_src.trim().is_empty() {
                Text::new(tl!("Select text or type in the document to translate.").to_owned())
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);
            } else {
                Text::new(preview_src.clone()).role(TypeRole::Caption).show(ui);
            }
        });

        GroupBox::new(tl!("Translation").to_owned(), None).show(ui, |ui, _| {
            if preview_out.trim().is_empty() {
                Text::new(tl!("Translation preview will appear here.").to_owned())
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);
            } else {
                Text::new(preview_out.clone()).role(TypeRole::Caption).show(ui);
            }
        });

        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(tl!("Insert").to_owned())
                .icon(crate::icons::spec("translate"))
                .enabled(!src.trim().is_empty())
                .tooltip(tl!("Replace the selection or document with this translation").to_owned())
                .show(ui)
                .clicked()
            {
                apply_req = Some((target_code, st.scope_document));
            }
        });
    });

    if let Some((to, scope_doc)) = apply_req {
        let scope = if scope_doc { "document" } else { "selection" };
        let _ = app.run("review.translate", json!({"to": to, "scope": scope, "replace": true}));
        app.canvas.focus_page(&ctx);
    }
}

fn selected_source_text(app: &WordApp) -> String {
    if !app.session.sel.is_collapsed() {
        return app.session.selected_text();
    }
    app.session.doc.para_at(&app.session.sel.focus).map(|p| p.plain_text()).unwrap_or_default()
}
