//! Document Inspector dialog (`File › Info › Inspect Document`): audits the document for
//! comments, tracked revisions, document properties, hidden text, and headers/footers via
//! `file.inspect`, and lets the user selectively strip chosen categories.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::runtime::env::Label;
use craft::ui::sections::{DialogRole, FooterButton, GroupBox};
use craft::ui::style::TypeRole;
use egui::{Context, Ui};
use serde_json::{Value, json};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// Opens the Document Inspector (`"inspectDocument"`) or Compatibility Checker (`"compatibility"`).
pub(crate) fn open(app: &mut WordApp, name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    match name {
        "inspectDocument" => {
            let report = app.session.run("file.inspect", &json!({})).ok().unwrap_or(Value::Null);
            let dialog = InspectDialog { counts: InspectCounts::from_value(&report), state: InspectState::default() };
            Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_inspect }))
        }
        "compatibility" => {
            let report = app.session.run("file.compatibility", &json!({})).ok().unwrap_or(Value::Null);
            let items = parse_compat_items(&report);
            Some(open_with(app, parent, CompatibilityDialog { items }, DialogHooks { prepare: None, settle: settle_compat }))
        }
        _ => None,
    }
}

fn settle_compat(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<CompatibilityDialog>(id) {
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

fn settle_inspect(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<InspectDialog>(id) {
        Some(DialogResult::Ok(remove)) => {
            if !remove.is_empty() {
                let _ = app.run("file.inspect", json!({"remove": remove}));
            }
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, Default)]
struct InspectCounts {
    comments: u64,
    revisions: u64,
    properties: u64,
    hidden: u64,
    headers: u64,
}

impl InspectCounts {
    fn from_value(v: &Value) -> Self {
        Self {
            comments: v.get("comments").and_then(Value::as_u64).unwrap_or(0),
            revisions: v.get("revisions").and_then(Value::as_u64).unwrap_or(0),
            properties: v.get("properties").and_then(Value::as_u64).unwrap_or(0),
            hidden: v.get("hidden").and_then(Value::as_u64).unwrap_or(0),
            headers: v.get("headers").and_then(Value::as_u64).unwrap_or(0),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct InspectState {
    remove_comments: bool,
    remove_revisions: bool,
    remove_properties: bool,
    remove_hidden: bool,
    remove_headers: bool,
}

impl InspectState {
    fn selected(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.remove_comments {
            out.push("comments");
        }
        if self.remove_revisions {
            out.push("revisions");
        }
        if self.remove_properties {
            out.push("properties");
        }
        if self.remove_hidden {
            out.push("hidden");
        }
        if self.remove_headers {
            out.push("headers");
        }
        out
    }
}

pub(crate) struct InspectDialog {
    counts: InspectCounts,
    state: InspectState,
}

impl StackDialog for InspectDialog {
    type Result = Vec<&'static str>;

    fn id(&self) -> DialogId {
        dialog_id("inspectDocument")
    }

    fn key(&self) -> Option<&str> {
        Some("inspectDocument")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Self::Result> {
        Some(self.state.selected())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Self::Result>> {
        let counts = self.counts.clone();
        let out = FormDialog::new(Label::from(tl!("Document Inspector").to_owned()), Bind::bound(&mut self.state))
            .ok_label(Label::from(tl!("Remove Selected").to_owned()))
            .show(ui, |ui, _, st| {
                inspect_body(ui, &counts, st);
                !st.selected().is_empty()
            });
        match (out.accepted, out.closed) {
            (Some(st), _) => Some(DialogResult::Ok(st.selected())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

fn inspect_body(ui: &mut Ui, counts: &InspectCounts, st: &mut InspectState) {
    Text::new(tl!("Review hidden metadata and personal information found in this document, then select any categories you want to remove.").to_owned())
        .role(TypeRole::Caption)
        .shade(Shade::Muted)
        .show(ui);
    Divider::horizontal().show(ui);
    GroupBox::new(tl!("Inspection Results").to_owned(), None).show(ui, |ui, _| {
        Stack::new().fill_width().show(ui, |ui, _| {
            inspect_row(ui, &mut st.remove_comments, tl!("Comments"), counts.comments);
            inspect_row(ui, &mut st.remove_revisions, tl!("Tracked Revisions"), counts.revisions);
            inspect_row(ui, &mut st.remove_properties, tl!("Document Properties & Personal Info"), counts.properties);
            inspect_row(ui, &mut st.remove_hidden, tl!("Hidden Text"), counts.hidden);
            inspect_row(ui, &mut st.remove_headers, tl!("Headers & Footers"), counts.headers);
        });
    });
}

fn inspect_row(ui: &mut Ui, checked: &mut bool, label: &str, count: u64) {
    let text = if count == 0 {
        format!("{label} ({})", tl!("None found"))
    } else {
        format!("{label} ({count} {})", tl!("found"))
    };
    Checkbox::new(Bind::bound(checked)).label(Label::from(text)).enabled(count > 0).show(ui);
}

#[derive(Clone, Debug)]
struct CompatItem {
    category: String,
    count: u64,
    message: String,
}

fn parse_compat_items(v: &Value) -> Vec<CompatItem> {
    if let Some(arr) = v.get("items").and_then(Value::as_array) {
        return arr
            .iter()
            .filter_map(|item| {
                let category = item.get("category").and_then(Value::as_str)?.to_owned();
                let count = item.get("count").and_then(Value::as_u64).unwrap_or(1);
                let message = item.get("message").and_then(Value::as_str)?.to_owned();
                Some(CompatItem { category, count, message })
            })
            .collect();
    }
    v.get("issues")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(|m| CompatItem { category: tl!("Compatibility").to_owned(), count: 1, message: m.to_owned() })
                .collect()
        })
        .unwrap_or_default()
}

/// Compatibility Checker dialog (`File › Info › Check Compatibility`).
pub(crate) struct CompatibilityDialog {
    items: Vec<CompatItem>,
}

impl StackDialog for CompatibilityDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id("compatibility")
    }

    fn key(&self) -> Option<&str> {
        Some("compatibility")
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<()>> {
        let shown = Dialog::new(tl!("Compatibility Checker").to_owned())
            .buttons([FooterButton::new(tl!("Close").to_owned(), DialogRole::Accept)])
            .show(ui, |ui, _| {
                Text::new(
                    tl!("Checks this document for features that behave differently in legacy Word formats (.doc, .rtf) or plain exports.").to_owned(),
                )
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
                Divider::horizontal().show(ui);
                GroupBox::new(tl!("Summary").to_owned(), None).show(ui, |ui, _| {
                    Stack::new().fill_width().show(ui, |ui, _| {
                        if self.items.is_empty() {
                            Text::new(
                                tl!("No compatibility issues found. This document converts cleanly across DOCX, ODT, RTF, HTML, Markdown, and PDF.")
                                    .to_owned(),
                            )
                            .show(ui);
                        } else {
                            for item in &self.items {
                                Text::new(format!("{} ({})", tl!(&item.category), item.count)).role(TypeRole::Label).show(ui);
                                Text::new(tl!(&item.message).to_owned()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                            }
                        }
                    });
                });
            });
        shown.output.closed.map(|_| DialogResult::Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;
    use wordcraft_engine::Session;

    use crate::WordApp;

    #[test]
    fn compatibility_dialog_opens_via_ui_dialog() {
        let mut app = WordApp::new(Session::new(Document::from_text("Hello Folio.")), crate::Services::default());
        app.run("insert.shape", json!({"kind": "rectangle", "width": 72.0, "height": 36.0})).unwrap();
        assert!(crate::dialogs::open(&mut app, "compatibility", &json!({})).is_some());
        assert!(app.dialog_host.open_dialogs().iter().any(|d| d.key.as_deref() == Some("compatibility")));
    }
}
