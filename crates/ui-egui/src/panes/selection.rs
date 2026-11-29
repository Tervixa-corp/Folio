//! Selection Pane (Layout › Arrange › Selection Pane): lists every picture, shape, chart,
//! SmartArt graphic, and group in the document so users can select, rename, show/hide, and
//! reorder them.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props, Show, ShowContainer};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::runtime::memory::Remember as _;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::{Value, json};

use super::WordApp;

/// Inline rename draft for the currently edited Selection Pane row.
#[derive(Clone, Default)]
struct RenameDraft {
    editing: Option<usize>,
    text: String,
}

/// Draws the Selection Pane body.
pub(super) fn selection(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let items = wordcraft_engine::cmd::objects::selection_pane_items(&app.session);
    let selected_pos = wordcraft_engine::cmd::objects::selected(&app.session).map(|(p, _)| wordcraft_engine::cmd::pos_json(&p));
    let mut action: Option<Action> = None;

    Stack::new().fill_width().show(ui, |ui, cx| {
        let draft = &mut cx.keep::<RenameDraft>();
        if draft.editing.is_some_and(|idx| idx >= items.len()) {
            draft.editing = None;
            draft.text.clear();
        }
        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(tl!("Show All").to_owned()).enabled(!items.is_empty()).show(ui).clicked() {
                action = Some(Action::SetAllHidden(false));
            }
            if Button::new(tl!("Hide All").to_owned()).enabled(!items.is_empty()).show(ui).clicked() {
                action = Some(Action::SetAllHidden(true));
            }
        });
        if selected_pos.is_some() {
            Row::new().wrap(true).show(ui, |ui, _| {
                if Button::new(tl!("Bring Forward").to_owned())
                    .icon(crate::icons::spec("bringForward"))
                    .show(ui)
                    .clicked()
                {
                    action = Some(Action::BringForward);
                }
                if Button::new(tl!("Send Backward").to_owned())
                    .icon(crate::icons::spec("sendBackward"))
                    .show(ui)
                    .clicked()
                {
                    action = Some(Action::SendBackward);
                }
            });
        }
        if items.is_empty() {
            Text::new(tl!("No pictures, shapes, or objects in this document.").to_owned())
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
        } else {
            for item in &items {
                if let Some(a) = object_row(ui, item, selected_pos.as_ref(), draft) {
                    action = Some(a);
                }
            }
        }
    });

    if let Some(a) = action {
        apply_action(app, a);
        app.canvas.focus_page(&ctx);
    }
}

enum Action {
    Select(usize),
    ToggleHidden(usize, bool),
    SetAllHidden(bool),
    Rename(usize, String),
    BringForward,
    SendBackward,
}

fn object_row(ui: &mut Ui, item: &Value, selected_pos: Option<&Value>, draft: &mut RenameDraft) -> Option<Action> {
    let idx = item.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
    let name = item.get("name").and_then(Value::as_str).unwrap_or("Object");
    let kind = item.get("kind").and_then(Value::as_str).unwrap_or("object");
    let hidden = item.get("hidden").and_then(Value::as_bool).unwrap_or(false);
    let is_sel = selected_pos.is_some_and(|sp| item.get("pos") == Some(sp));
    let icon_key = match kind {
        "picture" => "picture",
        "shape" => "shapes",
        "graphic" => "chart",
        _ => "object",
    };
    let mut out = None;
    GroupBox::new(name.to_owned(), None).id_salt(("sel-obj", idx)).show(ui, |ui, _| {
        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(if is_sel { tl!("Selected").to_owned() } else { tl!("Select").to_owned() })
                .id_salt(("sel-pick", idx))
                .icon(crate::icons::spec(icon_key))
                .selected(is_sel)
                .show(ui)
                .clicked()
            {
                out = Some(Action::Select(idx));
            }
            let vis_label = if hidden { tl!("Show").to_owned() } else { tl!("Hide").to_owned() };
            if Button::new(vis_label)
                .id_salt(("sel-vis", idx))
                .tooltip(tl!("Toggle object visibility").to_owned())
                .show(ui)
                .clicked()
            {
                out = Some(Action::ToggleHidden(idx, !hidden));
            }
            if Button::new(tl!("Rename").to_owned())
                .id_salt(("sel-rename-btn", idx))
                .tooltip(tl!("Rename object in Selection Pane").to_owned())
                .show(ui)
                .clicked()
            {
                draft.editing = Some(idx);
                draft.text = name.to_owned();
            }
        });
        if draft.editing == Some(idx) {
            let field = TextField::new(tl!("Object name").to_owned(), Bind::bound(&mut draft.text))
                .id_salt(("sel-rename-field", idx))
                .submits()
                .show(ui);
            let mut commit = field.submitted;
            let mut cancel = false;
            Row::new().wrap(true).show(ui, |ui, _| {
                if Button::new(tl!("Save").to_owned()).id_salt(("sel-rename-save", idx)).show(ui).clicked() {
                    commit = true;
                }
                if Button::new(tl!("Cancel").to_owned()).id_salt(("sel-rename-cancel", idx)).show(ui).clicked() {
                    cancel = true;
                }
            });
            if commit {
                out = Some(Action::Rename(idx, draft.text.trim().to_owned()));
                draft.editing = None;
                draft.text.clear();
            } else if cancel {
                draft.editing = None;
                draft.text.clear();
            }
        }
    });
    out
}

fn apply_action(app: &mut WordApp, action: Action) {
    match action {
        Action::Select(idx) => {
            let _ = app.run("select.objects", json!({"index": idx}));
        }
        Action::ToggleHidden(idx, hidden) => {
            let _ = app.run("arrange.setHidden", json!({"index": idx, "hidden": hidden}));
        }
        Action::SetAllHidden(hidden) => {
            let _ = app.run("arrange.setHidden", json!({"all": hidden}));
        }
        Action::Rename(idx, name) => {
            let _ = app.run("arrange.rename", json!({"index": idx, "name": name}));
        }
        Action::BringForward => {
            let _ = app.run("arrange.bringForward", json!({}));
        }
        Action::SendBackward => {
            let _ = app.run("arrange.sendBackward", json!({}));
        }
    }
}
