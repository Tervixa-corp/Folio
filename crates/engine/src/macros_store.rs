//! Persistent local Macros (`View › Macros`).
//!
//! Recorded and defined macros are saved as a compact JSON file inside Folio's local settings
//! folder (`<settings_dir>/macros.json`) so they survive application restarts. Headless/test
//! sessions leave `Session::macros_path` unset so they remain purely in-memory.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

/// Maximum number of named macros persisted to disk.
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_MACROS: usize = 200;

/// Maximum number of recorded command steps persisted per macro.
#[cfg(not(target_arch = "wasm32"))]
pub const MAX_STEPS_PER_MACRO: usize = 2_000;

#[cfg(not(target_arch = "wasm32"))]
const MAX_FILE_BYTES: u64 = 4 << 20;

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredStep {
    command: String,
    params: Value,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredMacro {
    name: String,
    #[serde(default)]
    steps: Vec<StoredStep>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    script: Option<String>,
}

/// Saves both recorded step macros and Folio Macro Scripts atomically to `path`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save_macros(
    path: &Path,
    macros: &BTreeMap<String, Vec<(String, Value)>>,
    scripts: &BTreeMap<String, String>,
) {
    if let Some(parent) = path.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return;
    }
    if macros.is_empty() && scripts.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let mut entries: Vec<StoredMacro> = macros
        .iter()
        .filter(|(name, _)| !name.trim().is_empty())
        .take(MAX_MACROS)
        .map(|(name, steps)| StoredMacro {
            name: name.clone(),
            steps: steps
                .iter()
                .take(MAX_STEPS_PER_MACRO)
                .map(|(command, params)| StoredStep { command: command.clone(), params: params.clone() })
                .collect(),
            script: scripts.get(name).cloned(),
        })
        .collect();
    for (name, script) in scripts {
        if entries.len() >= MAX_MACROS {
            break;
        }
        if name.trim().is_empty() || macros.contains_key(name) {
            continue;
        }
        entries.push(StoredMacro { name: name.clone(), steps: Vec::new(), script: Some(script.clone()) });
    }
    let Ok(bytes) = serde_json::to_vec_pretty(&entries) else {
        return;
    };
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return;
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, &bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if std::fs::rename(&tmp, path).is_err() {
        // Windows refuses rename over an existing file; remove then retry.
        let _ = std::fs::remove_file(path);
        if std::fs::rename(&tmp, path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// Loads persisted recorded macros and macro scripts from `path`.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_macros(path: &Path) -> (BTreeMap<String, Vec<(String, Value)>>, BTreeMap<String, String>) {
    let Ok(meta) = std::fs::metadata(path) else {
        return (BTreeMap::new(), BTreeMap::new());
    };
    if meta.len() > MAX_FILE_BYTES {
        return (BTreeMap::new(), BTreeMap::new());
    }
    let Ok(bytes) = std::fs::read(path) else {
        return (BTreeMap::new(), BTreeMap::new());
    };
    let Ok(entries) = serde_json::from_slice::<Vec<StoredMacro>>(&bytes) else {
        return (BTreeMap::new(), BTreeMap::new());
    };
    let mut out_steps = BTreeMap::new();
    let mut out_scripts = BTreeMap::new();
    for entry in entries.into_iter().take(MAX_MACROS) {
        if entry.name.trim().is_empty() {
            continue;
        }
        if let Some(script) = entry.script {
            out_scripts.insert(entry.name.clone(), script);
        }
        if !entry.steps.is_empty() || !out_scripts.contains_key(&entry.name) {
            let steps = entry.steps.into_iter().take(MAX_STEPS_PER_MACRO).map(|s| (s.command, s.params)).collect();
            out_steps.insert(entry.name, steps);
        }
    }
    (out_steps, out_scripts)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn save_macros(_path: &Path, _macros: &BTreeMap<String, Vec<(String, Value)>>, _scripts: &BTreeMap<String, String>) {}

#[cfg(target_arch = "wasm32")]
pub(crate) fn load_macros(_path: &Path) -> (BTreeMap<String, Vec<(String, Value)>>, BTreeMap<String, String>) {
    (BTreeMap::new(), BTreeMap::new())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;

    use crate::Session;

    #[test]
    fn macros_persist_across_restart_and_delete() {
        let base = std::env::temp_dir().join(format!("folio-macros-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let store = base.join("macros.json");

        // Record one macro and define a second macro in the first session.
        let mut s = Session::new(Document::new());
        s.set_macros_path(store.clone());
        s.run("tools.recordMacro", &json!({"name": "Greeting"})).unwrap();
        s.run("text.insert", &json!({"text": "Hello Folio"})).unwrap();
        s.run("tools.recordMacro", &json!({})).unwrap();
        s.run(
            "tools.macros",
            &json!({"define": {"name": "BoldCenter", "steps": [{"command": "para.alignCenter", "params": {}}]}}),
        )
        .unwrap();
        s.run(
            "tools.macros",
            &json!({"defineScript": {"name": "SignOff", "script": "insert(\" — Tervixa\")"}}),
        )
        .unwrap();
        assert!(store.exists(), "macros file should be written to disk");

        // Reopen in a fresh session and run both the persisted step macro and script macro.
        let mut reopened = Session::new(Document::new());
        reopened.set_macros_path(store.clone());
        assert!(reopened.macros.contains_key("Greeting"), "recorded macro should reload");
        assert!(reopened.macros.contains_key("BoldCenter"), "defined macro should reload");
        assert!(reopened.macro_scripts.contains_key("SignOff"), "macro script should reload");
        reopened.run("tools.macros", &json!({"run": "Greeting"})).unwrap();
        reopened.run("tools.macros", &json!({"run": "SignOff"})).unwrap();
        assert_eq!(reopened.doc.plain_text(wordcraft_doc::StoryRef::Body).trim(), "Hello Folio — Tervixa");

        // Delete one macro and verify the deletion persists on disk.
        reopened.run("tools.macros", &json!({"delete": "BoldCenter"})).unwrap();
        let mut after_delete = Session::new(Document::new());
        after_delete.set_macros_path(store);
        assert!(after_delete.macros.contains_key("Greeting"));
        assert!(!after_delete.macros.contains_key("BoldCenter"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
