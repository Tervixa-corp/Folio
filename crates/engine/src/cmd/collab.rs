//! Local LAN WebSocket real-time co-authoring commands (`collab.*`).

use serde_json::{Value, json};
use wordcraft_doc::StoryRef;

use super::p;
use crate::collab::snapshot_json;
use crate::doc_state::Selection;
use crate::{CmdError, CmdResult, CommandSpec, Session};

/// Builds the co-authoring command table (`collab.*`).
pub(super) fn commands() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("collab.host", "Host Co-Authoring Session", "Review › Share", host)
            .params(r#"{"bind"?: "0.0.0.0:0", "port"?: u16, "author"?: string, "token"?: string (optional room passcode)} → live session snapshot with LAN ws:// URL"#)
            .pure(),
        CommandSpec::new("collab.join", "Join Co-Authoring Session", "Review › Share", join)
            .params(r#"{"url": "ws://host:port", "author"?: string, "token"?: string (room passcode if required)} → live session snapshot after syncing host document"#),
        CommandSpec::new("collab.leave", "Leave Co-Authoring Session", "Review › Share", leave)
            .params(r#"{} → offline session snapshot"#)
            .pure(),
        CommandSpec::new("collab.status", "Co-Authoring Status", "Review › Share", status)
            .params(r#"{} → {active, role, url, bindAddr, port, peerId, author, rev, peers, lastError}"#)
            .pure(),
        CommandSpec::new("collab.sync", "Sync Co-Authoring Updates", "Review › Share", sync_now)
            .params(r#"{} → {applied: n, status: ...}"#)
            .pure(),
    ]
}

fn host(s: &mut Session, v: &Value) -> CmdResult {
    let author = p::str(v, "author")
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| a.chars().take(128).collect::<String>())
        .unwrap_or_else(|| s.author.clone());
    let bind = if let Some(b) = p::str(v, "bind").map(str::trim).filter(|b| !b.is_empty()) {
        if b.len() > 256 {
            return Err(CmdError::Params("`bind` address too long".into()));
        }
        b.to_string()
    } else if let Some(port) = p::u64(v, "port") {
        let port = u16::try_from(port).map_err(|_| CmdError::Params("`port` must be 0..=65535".into()))?;
        format!("0.0.0.0:{port}")
    } else {
        "0.0.0.0:0".to_string()
    };
    let token: String = p::str(v, "token").unwrap_or("").chars().take(128).collect();
    let snap = s.collab.start_host(&s.doc, &s.sel, author, &bind, token)?;
    s.status = format!("Hosting live co-authoring at {}", snap.url);
    Ok(snapshot_json(&snap))
}

fn join(s: &mut Session, v: &Value) -> CmdResult {
    let url = p::req_str(v, "url")?;
    if url.len() > 512 {
        return Err(CmdError::Params("WebSocket URL too long".into()));
    }
    let author = p::str(v, "author")
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| a.chars().take(128).collect::<String>())
        .unwrap_or_else(|| s.author.clone());
    let token: String = p::str(v, "token").unwrap_or("").chars().take(128).collect();
    let (doc, snap) = s.collab.join_session(url, author, token, &s.sel)?;
    s.doc = doc;
    s.doc.ensure_nonempty();
    s.sel = Selection::caret(s.doc.start_of(StoryRef::Body));
    s.clamp_selection();
    s.touch();
    s.status = format!("Joined live co-authoring at {}", snap.url);
    Ok(snapshot_json(&snap))
}

fn leave(s: &mut Session, _: &Value) -> CmdResult {
    s.collab.leave();
    s.status = "Left live co-authoring session".into();
    Ok(snapshot_json(&s.collab.snapshot()))
}

fn status(s: &mut Session, _: &Value) -> CmdResult {
    let _ = s.poll_collab();
    Ok(snapshot_json(&s.collab.snapshot()))
}

fn sync_now(s: &mut Session, _: &Value) -> CmdResult {
    let applied = s.poll_collab();
    Ok(json!({
        "applied": applied,
        "status": snapshot_json(&s.collab.snapshot()),
    }))
}
