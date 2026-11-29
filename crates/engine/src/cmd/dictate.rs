//! Home › Voice › Dictate (`tools.dictate`): live voice dictation and direct dictated phrase
//! insertion with smart sentence capitalization and spoken punctuation.

use serde_json::{Value, json};

use super::{delete_selection, split_para, type_text};
use crate::dictate::format_dictated_text;
use crate::{CmdError, CmdResult, CommandSpec, Selection, Session, p};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("tools.dictate", "Dictate", "Home › Voice", dictate)
            .params(r#"{"text"?: string, "action"?: "toggle|start|stop|status", "language"?: string}"#),
    ]
}

fn status_json(s: &Session) -> Value {
    json!({
        "active": s.dictation.is_active(),
        "language": s.dictation.language,
        "pending": s.dictation.pending_count(),
        "error": s.dictation.error(),
    })
}

fn dictate(s: &mut Session, v: &Value) -> CmdResult {
    if let Some(phrase) = p::str(v, "text") {
        let before = text_before_caret(s);
        let formatted = format_dictated_text(&before, phrase);
        if formatted == "\n" {
            let at = delete_selection(s)?;
            let next = split_para(s, &at)?;
            s.sel = Selection::caret(next);
        } else if !formatted.is_empty() {
            type_text(s, &formatted)?;
        }
        let mut out = status_json(s);
        out["inserted"] = json!(formatted);
        return Ok(out);
    }

    let action = p::str(v, "action").unwrap_or("toggle");
    let language = p::str(v, "language");
    match action {
        "status" => Ok(status_json(s)),
        "start" => {
            s.dictation.document = Some(s.document_id());
            s.dictation.start(language);
            Ok(status_json(s))
        }
        "stop" => {
            s.dictation.stop();
            Ok(status_json(s))
        }
        "toggle" => {
            if s.dictation.is_active() {
                s.dictation.stop();
            } else {
                s.dictation.document = Some(s.document_id());
                s.dictation.start(language);
            }
            Ok(status_json(s))
        }
        other => Err(CmdError::Params(format!("unknown dictation action `{other}` (use start, stop, toggle or status)"))),
    }
}

/// Plain text in the current paragraph up to the start of the selection, used for smart spacing
/// and sentence-start capitalization.
fn text_before_caret(s: &Session) -> String {
    let (start, _) = s.sel.ordered();
    let Some(para) = s.doc.para_at(&start) else { return String::new() };
    let end = para.clamp(start.off);
    para.text.get(..end).unwrap_or("").to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef};

    use crate::Session;
    use crate::dictate::DictateBackend;

    #[test]
    fn dictate_command_inserts_smart_text_and_toggles_cleanly() {
        let mut s = Session::new(Document::new());
        s.dictation.backend = DictateBackend::Hold;

        let r = s.run("tools.dictate", &json!({"action": "start", "language": "en-US"})).unwrap();
        assert_eq!(r["active"], true);

        let r1 = s.run("tools.dictate", &json!({"text": "hello folio"})).unwrap();
        assert_eq!(r1["inserted"], "Hello folio");

        let r2 = s.run("tools.dictate", &json!({"text": "period"})).unwrap();
        assert_eq!(r2["inserted"], ".");

        let r3 = s.run("tools.dictate", &json!({"text": "next sentence"})).unwrap();
        assert_eq!(r3["inserted"], " Next sentence");

        assert_eq!(s.doc.plain_text(StoryRef::Body), "Hello folio. Next sentence");

        let stop = s.run("tools.dictate", &json!({"action": "toggle"})).unwrap();
        assert_eq!(stop["active"], false);
    }
}
