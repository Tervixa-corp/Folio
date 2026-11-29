//! Version History Pane (File › Info › Version History): save named snapshots of the document,
//! persist them locally for saved files, and restore or remove any prior checkpoint.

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

/// Persistent draft label for saving a new checkpoint.
#[derive(Clone, Default)]
struct VersionDraft {
    label: String,
}

/// Draws the Version History task pane body.
pub(super) fn versions(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let mut save_label: Option<String> = None;
    let mut restore_idx: Option<usize> = None;
    let mut delete_idx: Option<usize> = None;

    let persisted = app.session.versions_dir.is_some() && app.session.path.is_some();
    let snapshots: Vec<(usize, String, String, usize)> = app
        .session
        .versions
        .iter()
        .enumerate()
        .rev()
        .map(|(i, (lbl, ts, doc))| (i, lbl.clone(), ts.clone(), doc.word_count()))
        .collect();

    Stack::new().fill_width().show(ui, |ui, cx| {
        let draft = &mut cx.keep::<VersionDraft>();
        let field = TextField::new(tl!("Version label").to_owned(), Bind::bound(&mut draft.label))
            .placeholder(tl!("Snapshot name…").to_owned())
            .submits()
            .show(ui);
        let save_clicked = Row::new()
            .wrap(true)
            .show(ui, |ui, _| {
                Button::new(tl!("Save Snapshot").to_owned())
                    .icon(crate::icons::spec("save"))
                    .show(ui)
                    .clicked()
            })
            .inner
            .unwrap_or(false);
        if field.submitted || save_clicked {
            let trimmed = draft.label.trim().to_owned();
            let next_num = app.session.versions.len() + 1;
            save_label = Some(if trimmed.is_empty() { format!("Version {next_num}") } else { trimmed });
            draft.label.clear();
        }

        let storage_note = if persisted {
            tl!("Snapshots are saved locally for this document and restored when reopened.").to_owned()
        } else {
            tl!("Save this document to disk to keep snapshots across restarts.").to_owned()
        };
        Text::new(storage_note).role(TypeRole::Caption).shade(Shade::Muted).show(ui);

        if snapshots.is_empty() {
            Text::new(tl!("No saved versions yet. Save a snapshot above to keep a restore point.").to_owned())
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
        } else {
            for (idx, lbl, ts, words) in &snapshots {
                GroupBox::new(lbl.clone(), None).id_salt(("ver-card", *idx)).show(ui, |ui, _| {
                    Text::new(format!("{ts} · {words} {}", tl!("words")))
                        .role(TypeRole::Caption)
                        .shade(Shade::Muted)
                        .show(ui);
                    Row::new().wrap(true).show(ui, |ui, _| {
                        if Button::new(tl!("Restore").to_owned())
                            .id_salt(("ver-restore", *idx))
                            .icon(crate::icons::spec("undo"))
                            .show(ui)
                            .clicked()
                        {
                            restore_idx = Some(*idx);
                        }
                        if Button::new(tl!("Delete").to_owned())
                            .id_salt(("ver-delete", *idx))
                            .icon(crate::icons::spec("close"))
                            .show(ui)
                            .clicked()
                        {
                            delete_idx = Some(*idx);
                        }
                    });
                });
            }
        }
    });

    if let Some(lbl) = save_label {
        let _ = app.run("file.versions", json!({"save": lbl}));
    }
    if let Some(idx) = restore_idx {
        let _ = app.run("file.versions", json!({"restore": idx}));
        app.canvas.focus_page(&ctx);
    }
    if let Some(idx) = delete_idx {
        let _ = app.run("file.versions", json!({"delete": idx}));
    }
}
