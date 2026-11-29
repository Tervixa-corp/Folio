//! Reviewing Pane (Review › Tracking › Reviewing Pane): lists every tracked insertion,
//! deletion, move, formatting change, and comment with jump-to and Accept / Reject actions.

use craft::ui::buttons::Button;
use craft::ui::contract::{Props, Show, ShowContainer};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::{Value, json};
use wordcraft_doc::{Path, Pos, StoryRef};

use super::WordApp;

/// Draws the Reviewing Pane body.
pub(super) fn reviewing(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let changes = wordcraft_engine::cmd::review::change_items(&app.session);
    let comment_count = app.session.doc.comments.len();
    let (ins, del, fmt) = count_kinds(&changes);
    let mut action: Option<ReviewAction> = None;

    Stack::new().fill_width().show(ui, |ui, _| {
        GroupBox::new(tl!("Summary").to_owned(), None).show(ui, |ui, _| {
            Text::new(format!("{}: {}", tl!("Revisions"), changes.len())).role(TypeRole::Caption).show(ui);
            Text::new(format!("{}: {ins} · {}: {del}", tl!("Insertions"), tl!("Deletions")))
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
            Text::new(format!("{}: {fmt} · {}: {comment_count}", tl!("Formatting"), tl!("Comments")))
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
            if !changes.is_empty() {
                Row::new().wrap(true).show(ui, |ui, _| {
                    if Button::new(tl!("Accept All").to_owned())
                        .icon(crate::icons::spec("accept"))
                        .show(ui)
                        .clicked()
                    {
                        action = Some(ReviewAction::AcceptAll);
                    }
                    if Button::new(tl!("Reject All").to_owned())
                        .icon(crate::icons::spec("reject"))
                        .show(ui)
                        .clicked()
                    {
                        action = Some(ReviewAction::RejectAll);
                    }
                });
            }
        });

        if changes.is_empty() {
            Text::new(tl!("No tracked changes in this document.").to_owned())
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
        } else {
            for (idx, item) in changes.iter().take(200).enumerate() {
                if let Some(a) = change_card(ui, idx, item) {
                    action = Some(a);
                }
            }
        }
    });

    if let Some(a) = action {
        apply_review_action(app, a);
        app.canvas.focus_page(&ctx);
    }
}

enum ReviewAction {
    Jump(Pos, Pos),
    Accept(Pos, Pos),
    Reject(Pos, Pos),
    AcceptAll,
    RejectAll,
}

fn count_kinds(changes: &[Value]) -> (usize, usize, usize) {
    let (mut ins, mut del, mut fmt) = (0, 0, 0);
    for c in changes {
        match c.get("kind").and_then(Value::as_str).unwrap_or("") {
            "insert" | "moveTo" => ins += 1,
            "delete" | "moveFrom" => del += 1,
            "format" => fmt += 1,
            _ => {}
        }
    }
    (ins, del, fmt)
}

fn change_card(ui: &mut Ui, idx: usize, item: &Value) -> Option<ReviewAction> {
    let kind = item.get("kind").and_then(Value::as_str).unwrap_or("change");
    let badge = match kind {
        "insert" => tl!("Inserted"),
        "delete" => tl!("Deleted"),
        "format" => tl!("Formatted"),
        "moveFrom" => tl!("Moved from"),
        "moveTo" => tl!("Moved to"),
        _ => tl!("Change"),
    };
    let author = item.get("author").and_then(Value::as_str).unwrap_or("");
    let raw_text = item
        .get("description")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or_else(|| item.get("text").and_then(Value::as_str))
        .unwrap_or("");
    let snippet: String = raw_text.chars().take(90).collect();
    let heading = if author.is_empty() { badge.to_owned() } else { format!("{badge} — {author}") };
    let range = parse_pos(item.get("start")).zip(parse_pos(item.get("end")));
    let mut out = None;

    GroupBox::new(heading, None).id_salt(("rev-item", idx)).show(ui, |ui, _| {
        if !snippet.is_empty() {
            Text::new(snippet.clone()).role(TypeRole::Caption).show(ui);
        }
        if let Some((a, b)) = &range {
            Row::new().wrap(true).show(ui, |ui, _| {
                if Button::new(tl!("Go To").to_owned()).id_salt(("rev-go", idx)).show(ui).clicked() {
                    out = Some(ReviewAction::Jump(a.clone(), b.clone()));
                }
                if Button::new(tl!("Accept").to_owned())
                    .id_salt(("rev-acc", idx))
                    .icon(crate::icons::spec("accept"))
                    .show(ui)
                    .clicked()
                {
                    out = Some(ReviewAction::Accept(a.clone(), b.clone()));
                }
                if Button::new(tl!("Reject").to_owned())
                    .id_salt(("rev-rej", idx))
                    .icon(crate::icons::spec("reject"))
                    .show(ui)
                    .clicked()
                {
                    out = Some(ReviewAction::Reject(a.clone(), b.clone()));
                }
            });
        }
    });
    out
}

fn parse_pos(v: Option<&Value>) -> Option<Pos> {
    let v = v?;
    let path: Vec<u32> = v.get("path")?.as_array()?.iter().filter_map(|n| n.as_u64().map(|x| x as u32)).collect();
    let off = v.get("offset").or_else(|| v.get("off")).and_then(Value::as_u64)? as usize;
    let story = match v.get("part").and_then(Value::as_u64) {
        Some(id) => StoryRef::Part(id as u32),
        None => StoryRef::Body,
    };
    Some(Pos { story, path: Path(path), off })
}

fn apply_review_action(app: &mut WordApp, action: ReviewAction) {
    match action {
        ReviewAction::Jump(a, b) => {
            app.session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
            app.canvas.scroll_to_caret = true;
        }
        ReviewAction::Accept(a, b) => {
            app.session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
            let _ = app.run("review.accept", json!({}));
        }
        ReviewAction::Reject(a, b) => {
            app.session.sel = wordcraft_engine::Selection { anchor: a, focus: b };
            let _ = app.run("review.reject", json!({}));
        }
        ReviewAction::AcceptAll => {
            let _ = app.run("review.acceptAll", json!({}));
        }
        ReviewAction::RejectAll => {
            let _ = app.run("review.rejectAll", json!({}));
        }
    }
}
