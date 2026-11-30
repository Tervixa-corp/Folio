//! Review › Share › Live Co-Authoring (`"collab"`): host or join a local-first LAN WebSocket
//! co-authoring room with live document sync and peer caret presence.

use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::sections::{DialogRole, FooterButton, GroupBox};
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::{Context, Ui};
use serde_json::{Value, json};
use wordcraft_engine::collab::{CollabRole, CollabSnapshot};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

const KEY: &str = "collab";

/// Opens the Live Co-Authoring dialog (`"collab"`).
pub(crate) fn open(app: &mut WordApp, _name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    let existing = dialog_id(KEY);
    if app.dialog_host.get_mut_by_id::<CollabDialog>(existing).is_some() {
        prepare(app, existing);
        return Some(existing);
    }
    let dlg = CollabDialog {
        author: app.session.author.clone(),
        port: "0".to_string(),
        join_url: "ws://127.0.0.1:48120".to_string(),
        token: String::new(),
        snapshot: app.session.collab.snapshot(),
        share_url_buf: app.session.collab.snapshot().url,
        feedback: String::new(),
        pending: None,
    };
    let id = open_with(app, parent, dlg, DialogHooks { prepare: Some(prepare), settle });
    prepare(app, id);
    Some(id)
}

#[derive(Clone, Debug)]
enum CollabAction {
    Host { author: String, port: String, token: String },
    Join { url: String, author: String, token: String },
    Leave,
    SyncNow,
}

struct CollabDialog {
    author: String,
    port: String,
    join_url: String,
    token: String,
    snapshot: CollabSnapshot,
    share_url_buf: String,
    feedback: String,
    pending: Option<CollabAction>,
}

fn prepare(app: &mut WordApp, id: DialogId) {
    let snap = app.session.collab.snapshot();
    if let Some(dlg) = app.dialog_host.get_mut_by_id::<CollabDialog>(id) {
        dlg.share_url_buf = snap.url.clone();
        dlg.snapshot = snap;
    }
}

fn settle(app: &mut WordApp, _ctx: &Context, id: DialogId) -> Settle {
    let action = app.dialog_host.get_mut_by_id::<CollabDialog>(id).and_then(|d| d.pending.take());
    if let Some(act) = action {
        let feedback = match act {
            CollabAction::Host { author, port, token } => {
                let parsed_port = port.trim().parse::<u64>().unwrap_or(0);
                match app.run("collab.host", json!({"author": author, "port": parsed_port, "token": token})) {
                    Ok(v) => format!("Hosting live session at {}", v.get("url").and_then(Value::as_str).unwrap_or("")),
                    Err(e) => format!("Could not start host: {e}"),
                }
            }
            CollabAction::Join { url, author, token } => match app.run("collab.join", json!({"url": url, "author": author, "token": token})) {
                Ok(v) => format!("Connected to {}", v.get("url").and_then(Value::as_str).unwrap_or(&url)),
                Err(e) => format!("Could not join session: {e}"),
            },
            CollabAction::Leave => match app.run("collab.leave", json!({})) {
                Ok(_) => "Left co-authoring session.".to_string(),
                Err(e) => format!("Leave failed: {e}"),
            },
            CollabAction::SyncNow => match app.run("collab.sync", json!({})) {
                Ok(v) => format!("Synced ({} remote ops applied).", v.get("applied").and_then(Value::as_u64).unwrap_or(0)),
                Err(e) => format!("Sync failed: {e}"),
            },
        };
        if let Some(dlg) = app.dialog_host.get_mut_by_id::<CollabDialog>(id) {
            dlg.feedback = feedback;
            dlg.snapshot = app.session.collab.snapshot();
            dlg.share_url_buf = dlg.snapshot.url.clone();
        }
    }
    match app.dialog_host.take_by_id::<CollabDialog>(id) {
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

impl StackDialog for CollabDialog {
    type Result = ();

    fn id(&self) -> DialogId {
        dialog_id(KEY)
    }

    fn key(&self) -> Option<&str> {
        Some(KEY)
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<()>> {
        let shown = Dialog::new(tl!("Live Co-Authoring (Local LAN)").to_owned())
            .buttons([FooterButton::new(tl!("Close").to_owned(), DialogRole::Accept)])
            .show(ui, |ui, _| {
                Text::new(
                    tl!("Collaborate in real time over your local Wi-Fi or LAN with zero cloud accounts. One author hosts a room and teammates join using the WebSocket URL.")
                        .to_owned(),
                )
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
                Divider::horizontal().show(ui);

                if self.snapshot.active {
                    self.show_active(ui);
                } else {
                    self.show_offline(ui);
                }

                if let Some(err) = &self.snapshot.last_error {
                    Text::new(format!("Notice: {err}")).role(TypeRole::Caption).show(ui);
                }
                if !self.feedback.is_empty() {
                    Text::new(self.feedback.clone()).role(TypeRole::Caption).show(ui);
                }
            });
        shown.output.closed.map(|_| DialogResult::Ok(()))
    }
}

impl CollabDialog {
    fn show_offline(&mut self, ui: &mut Ui) {
        GroupBox::new(tl!("Identity & Room Security").to_owned(), None).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                let author_label = tl!("Display name").to_owned();
                Field::new(author_label.clone()).show(ui, |ui, _| {
                    TextField::new(author_label.clone(), Bind::bound(&mut self.author)).show(ui);
                });
                let token_label = tl!("Room passcode (optional)").to_owned();
                Field::new(token_label.clone()).show(ui, |ui, _| {
                    TextField::new(token_label.clone(), Bind::bound(&mut self.token)).show(ui);
                });
            });
        });

        GroupBox::new(tl!("Host a New Session").to_owned(), None).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                let port_label = tl!("Port (0 = automatic)").to_owned();
                Field::new(port_label.clone()).show(ui, |ui, _| {
                    TextField::new(port_label.clone(), Bind::bound(&mut self.port)).show(ui);
                });
                if Button::new(tl!("Start Hosting").to_owned()).show(ui).clicked() {
                    self.pending =
                        Some(CollabAction::Host { author: self.author.clone(), port: self.port.clone(), token: self.token.clone() });
                }
            });
        });

        GroupBox::new(tl!("Join an Existing Session").to_owned(), None).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                let url_label = tl!("Host WebSocket URL").to_owned();
                Field::new(url_label.clone()).show(ui, |ui, _| {
                    TextField::new(url_label.clone(), Bind::bound(&mut self.join_url)).show(ui);
                });
                if Button::new(tl!("Join Session").to_owned()).enabled(!self.join_url.trim().is_empty()).show(ui).clicked() {
                    self.pending =
                        Some(CollabAction::Join { url: self.join_url.clone(), author: self.author.clone(), token: self.token.clone() });
                }
            });
        });
    }

    fn show_active(&mut self, ui: &mut Ui) {
        let role_text = match self.snapshot.role {
            CollabRole::Host => tl!("Hosting LAN Room"),
            CollabRole::Client => tl!("Connected to LAN Room"),
            CollabRole::Offline => tl!("Offline"),
        };
        GroupBox::new(format!("{role_text} · Rev {}", self.snapshot.rev), None).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                let url_label = tl!("Shareable Room URL").to_owned();
                Field::new(url_label.clone()).show(ui, |ui, _| {
                    TextField::new(url_label.clone(), Bind::bound(&mut self.share_url_buf)).mono().show(ui);
                });
                Row::new().gap(Gap::Tight).show(ui, |ui, _| {
                    if Button::new(tl!("Sync Now").to_owned()).show(ui).clicked() {
                        self.pending = Some(CollabAction::SyncNow);
                    }
                    let leave_label = if self.snapshot.role == CollabRole::Host { tl!("Stop Hosting") } else { tl!("Leave Session") };
                    if Button::new(leave_label.to_owned()).show(ui).clicked() {
                        self.pending = Some(CollabAction::Leave);
                    }
                });
            });
        });

        GroupBox::new(format!("{} ({})", tl!("Connected Co-Authors"), self.snapshot.peers.len()), None).show(ui, |ui, _| {
            Stack::new().gap(Gap::Tight).fill_width().show(ui, |ui, _| {
                for peer in &self.snapshot.peers {
                    let badge = if peer.is_host { " (Host)" } else { "" };
                    Text::new(format!("{}{} · Paragraph {}, offset {}", peer.author, badge, peer.para + 1, peer.off)).show(ui);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;
    use wordcraft_engine::Session;

    use crate::WordApp;

    #[test]
    fn collab_dialog_opens_via_ui_dialog() {
        let mut app = WordApp::new(Session::new(Document::from_text("Co-authoring test")), crate::Services::default());
        assert!(crate::dialogs::open(&mut app, "collab", &json!({})).is_some());
        assert!(app.dialog_host.open_dialogs().iter().any(|d| d.key.as_deref() == Some("collab")));
    }
}
