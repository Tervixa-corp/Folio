//! Document Inspector dialog (`File › Info › Inspect Document`): audits the document for
//! comments, tracked revisions, document properties, hidden text, and headers/footers via
//! `file.inspect`, and lets the user selectively strip chosen categories.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::runtime::env::Label;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use egui::{Context, Ui};
use serde_json::{Value, json};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// Opens the Document Inspector dialog (`"inspectDocument"`).
pub(crate) fn open(app: &mut WordApp, name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "inspectDocument" {
        return None;
    }
    let report = app.session.run("file.inspect", &json!({})).ok().unwrap_or(Value::Null);
    let dialog = InspectDialog { counts: InspectCounts::from_value(&report), state: InspectState::default() };
    Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_inspect }))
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
