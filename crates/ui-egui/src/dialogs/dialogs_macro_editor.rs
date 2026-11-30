//! View › Macros › Script Editor (`"macroEditor"`): interactive editor for sandboxed Folio Macro
//! Scripts with starter templates, saved scripts management, and live execution feedback.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::{Context, Ui};
use serde_json::{Value, json};
use wordcraft_engine::macro_script::SCRIPT_TEMPLATES;

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

const KEY: &str = "macroEditor";

/// Opens the Macro Script Editor dialog (`"macroEditor"`).
pub(crate) fn open(app: &mut WordApp, _name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    let existing = dialog_id(KEY);
    if app.dialog_host.get_mut_by_id::<MacroEditorDialog>(existing).is_some() {
        prepare(app, existing);
        return Some(existing);
    }
    let requested_name = params.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let (name, script) = if !requested_name.is_empty()
        && let Some(body) = app.session.macro_scripts.get(&requested_name)
    {
        (requested_name, body.clone())
    } else if let Some((first_name, first_body)) = app.session.macro_scripts.iter().next() {
        (first_name.clone(), first_body.clone())
    } else if let Some(&(tpl_name, _, tpl_code)) = SCRIPT_TEMPLATES.first() {
        (tpl_name.to_string(), tpl_code.to_string())
    } else {
        ("MyMacro".to_string(), String::new())
    };
    let dlg = MacroEditorDialog {
        name,
        script,
        saved_names: Vec::new(),
        template_idx: 0,
        status: String::new(),
        pending: None,
    };
    let id = open_with(app, parent, dlg, DialogHooks { prepare: Some(prepare), settle });
    prepare(app, id);
    Some(id)
}

#[derive(Clone, Debug)]
enum EditorAction {
    Run { script: String },
    Save { name: String, script: String },
    Delete { name: String },
    LoadSaved { name: String },
}

struct MacroEditorDialog {
    name: String,
    script: String,
    saved_names: Vec<String>,
    template_idx: usize,
    status: String,
    pending: Option<EditorAction>,
}

fn prepare(app: &mut WordApp, id: DialogId) {
    let names: Vec<String> = app.session.macro_scripts.keys().cloned().collect();
    if let Some(dlg) = app.dialog_host.get_mut_by_id::<MacroEditorDialog>(id) {
        dlg.saved_names = names;
    }
}

fn settle(app: &mut WordApp, _ctx: &Context, id: DialogId) -> Settle {
    let action = app.dialog_host.get_mut_by_id::<MacroEditorDialog>(id).and_then(|d| d.pending.take());
    if let Some(act) = action {
        let feedback = match act {
            EditorAction::Run { script } => match app.run("tools.runScript", json!({"script": script})) {
                Ok(v) => {
                    let ops = v.get("ops").and_then(Value::as_u64).unwrap_or(0);
                    let logs = v
                        .get("log")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · "))
                        .unwrap_or_default();
                    if logs.is_empty() {
                        format!("Ran cleanly ({ops} ops).")
                    } else {
                        format!("Ran cleanly ({ops} ops): {logs}")
                    }
                }
                Err(e) => format!("Script error: {e}"),
            },
            EditorAction::Save { name, script } => match app.run("tools.macros", json!({"defineScript": {"name": name, "script": script}})) {
                Ok(_) => format!("Saved script `{name}`."),
                Err(e) => format!("Save failed: {e}"),
            },
            EditorAction::Delete { name } => match app.run("tools.macros", json!({"delete": name})) {
                Ok(_) => format!("Deleted script `{name}`."),
                Err(e) => format!("Delete failed: {e}"),
            },
            EditorAction::LoadSaved { name } => {
                if let Some(body) = app.session.macro_scripts.get(&name).cloned()
                    && let Some(dlg) = app.dialog_host.get_mut_by_id::<MacroEditorDialog>(id)
                {
                    dlg.name = name.clone();
                    dlg.script = body;
                }
                format!("Loaded saved script `{name}`.")
            }
        };
        if let Some(dlg) = app.dialog_host.get_mut_by_id::<MacroEditorDialog>(id) {
            dlg.status = feedback;
        }
    }
    match app.dialog_host.take_by_id::<MacroEditorDialog>(id) {
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

impl StackDialog for MacroEditorDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<()>> {
        use craft::ui::sections::{DialogRole, FooterButton, GroupBox};

        let shown = Dialog::new(tl!("Macro Script Editor").to_owned())
            .buttons([FooterButton::new(tl!("Close").to_owned(), DialogRole::Accept)])
            .show(ui, |ui, _| {
                Text::new(
                    tl!("Write sandboxed Folio Macro Scripts with variables (let x = \"...\"), loops (for i in 1..=5 / repeat N), conditionals (if contains(\"...\")), find/replace, and formatting.")
                        .to_owned(),
                )
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
                Divider::horizontal().show(ui);

                // Templates & Saved Scripts bar
                GroupBox::new(tl!("Script & Templates").to_owned(), None).show(ui, |ui, _| {
                    Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                        let name_label = tl!("Script name").to_owned();
                        Field::new(name_label.clone()).show(ui, |ui, _| {
                            TextField::new(name_label.clone(), Bind::bound(&mut self.name)).show(ui);
                        });
                        Row::new().gap(Gap::Tight).show(ui, |ui, _| {
                            let tpl_entries: Vec<Entry<usize>> =
                                SCRIPT_TEMPLATES.iter().enumerate().map(|(i, &(title, _, _))| Entry::new(i, title.to_string())).collect();
                            if let Some(picked) = Select::new(tl!("Starter template").to_owned(), Bind::given(self.template_idx), &tpl_entries)
                                .show(ui)
                                .value()
                                .copied()
                            {
                                self.template_idx = picked;
                            }
                            if Button::new(tl!("Load Template").to_owned()).show(ui).clicked()
                                && let Some(&(title, _, code)) = SCRIPT_TEMPLATES.get(self.template_idx)
                            {
                                self.name = title.to_string();
                                self.script = code.to_string();
                                self.status = format!("Loaded starter template `{title}`.");
                            }
                        });
                        if !self.saved_names.is_empty() {
                            Row::new().gap(Gap::Tight).show(ui, |ui, _| {
                                let saved_entries: Vec<Entry<String>> =
                                    self.saved_names.iter().map(|n| Entry::new(n.clone(), n.clone())).collect();
                                let current = self.saved_names.iter().find(|n| **n == self.name).cloned().unwrap_or_else(|| {
                                    self.saved_names.first().cloned().unwrap_or_default()
                                });
                                let pick =
                                    Select::new(tl!("Saved script").to_owned(), Bind::given(current), &saved_entries).show(ui);
                                if let Some(picked) = pick.events.committed() {
                                    self.pending = Some(EditorAction::LoadSaved { name: picked.clone() });
                                }
                            });
                        }
                    });
                });

                // Monospace Script Code Editor
                GroupBox::new(tl!("Script Code").to_owned(), None).show(ui, |ui, _| {
                    Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                        TextField::new(tl!("Script source").to_owned(), Bind::bound(&mut self.script)).lines(10).mono().show(ui);
                        Row::new().gap(Gap::Tight).show(ui, |ui, _| {
                            if Button::new(tl!("Run Script").to_owned()).show(ui).clicked() {
                                self.pending = Some(EditorAction::Run { script: self.script.clone() });
                            }
                            if Button::new(tl!("Save Script").to_owned()).enabled(!self.name.trim().is_empty()).show(ui).clicked() {
                                self.pending = Some(EditorAction::Save { name: self.name.trim().to_string(), script: self.script.clone() });
                            }
                            let can_del = self.saved_names.iter().any(|n| n == self.name.trim());
                            if Button::new(tl!("Delete").to_owned()).enabled(can_del).show(ui).clicked() {
                                self.pending = Some(EditorAction::Delete { name: self.name.trim().to_string() });
                            }
                        });
                        if !self.status.is_empty() {
                            Text::new(self.status.clone()).role(TypeRole::Caption).show(ui);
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
    use wordcraft_doc::{Document, StoryRef};
    use wordcraft_engine::Session;

    use crate::WordApp;

    #[test]
    fn macro_editor_dialog_opens_via_command_and_ui_dialog() {
        let mut app = WordApp::new(Session::new(Document::new()), crate::Services::default());
        assert!(crate::dialogs::open(&mut app, "macroEditor", &json!({})).is_some());
        assert!(app.dialog_host.open_dialogs().iter().any(|d| d.key.as_deref() == Some("macroEditor")));
        app.run("tools.runScript", json!({"script": "let v = \"Folio\"\ninsert(\"Hello ${v}\")"})).unwrap();
        assert_eq!(app.session.doc.plain_text(StoryRef::Body), "Hello Folio");
    }
}
