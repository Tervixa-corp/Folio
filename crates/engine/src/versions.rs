//! Local persistent Version History (`File › Info › Version History`).
//!
//! Snapshots for saved documents are stored as compact JSON sidecar files inside Folio's local
//! versions directory (`<settings_dir>/versions/<path-hash>.json`) so version checkpoints survive
//! application restarts without modifying the user's `.docx` or leaving clutter next to their files.
//! Headless/test sessions leave `Session::versions_dir` unset so they remain purely in-memory.

use std::path::Path;

use wordcraft_doc::Document;

/// Maximum number of snapshots retained per document on disk.
pub const MAX_VERSIONS: usize = 25;

#[cfg(not(target_arch = "wasm32"))]
const MAX_FILE_BYTES: u64 = 64 << 20;

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Serialize, serde::Deserialize)]
struct StoredVersion {
    label: String,
    date: String,
    doc: Document,
}

/// Deterministic 128-bit FNV-1a digest of a canonicalized (or normalized) path as 32 hex chars.
#[cfg(not(target_arch = "wasm32"))]
fn path_key(path: &Path) -> String {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = canonical.to_string_lossy();
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for &b in text.as_bytes() {
        h1 ^= u64::from(b);
        h1 = h1.wrapping_mul(0x0000_0100_0000_01b3);
        h2 ^= u64::from(b.rotate_left(3));
        h2 = h2.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h1:016x}{h2:016x}")
}

/// Saves `versions` for `doc_path` inside `dir`. Errors are logged and ignored so an in-memory
/// snapshot never fails on read-only media.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn save_versions(dir: &Path, doc_path: &Path, versions: &[(String, String, Document)]) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let key = path_key(doc_path);
    let target = dir.join(format!("{key}.json"));
    if versions.is_empty() {
        let _ = std::fs::remove_file(&target);
        return;
    }
    let start = versions.len().saturating_sub(MAX_VERSIONS);
    let entries: Vec<StoredVersion> = versions
        .get(start..)
        .unwrap_or_default()
        .iter()
        .map(|(label, date, doc)| StoredVersion { label: label.clone(), date: date.clone(), doc: doc.clone() })
        .collect();
    let Ok(bytes) = serde_json::to_vec(&entries) else {
        return;
    };
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return;
    }
    let tmp = dir.join(format!("{key}.json.tmp"));
    if std::fs::write(&tmp, &bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return;
    }
    if std::fs::rename(&tmp, &target).is_err() {
        // Windows refuses rename over an existing file; remove then retry.
        let _ = std::fs::remove_file(&target);
        if std::fs::rename(&tmp, &target).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// Loads persisted snapshots for `doc_path` from `dir`, returning empty on missing or corrupt data.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn load_versions(dir: &Path, doc_path: &Path) -> Vec<(String, String, Document)> {
    let target = dir.join(format!("{}.json", path_key(doc_path)));
    let Ok(meta) = std::fs::metadata(&target) else {
        return Vec::new();
    };
    if meta.len() > MAX_FILE_BYTES {
        return Vec::new();
    }
    let Ok(bytes) = std::fs::read(&target) else {
        return Vec::new();
    };
    let Ok(entries) = serde_json::from_slice::<Vec<StoredVersion>>(&bytes) else {
        return Vec::new();
    };
    let start = entries.len().saturating_sub(MAX_VERSIONS);
    entries
        .into_iter()
        .skip(start)
        .map(|e| (e.label, e.date, e.doc))
        .collect()
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn save_versions(_dir: &Path, _doc_path: &Path, _versions: &[(String, String, Document)]) {}

#[cfg(target_arch = "wasm32")]
pub(crate) fn load_versions(_dir: &Path, _doc_path: &Path) -> Vec<(String, String, Document)> {
    Vec::new()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef};

    use crate::Session;

    #[test]
    fn versions_persist_across_reopen_and_delete() {
        let base = std::env::temp_dir().join(format!("folio-versions-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let versions_dir = base.join("versions");
        let doc_path = base.join("report.docx");

        let mut s = Session::new(Document::new());
        s.set_versions_dir(versions_dir.clone());
        s.run("document.setText", &json!({"text": "First draft content"})).unwrap();
        s.run("file.save", &json!({"path": doc_path.to_string_lossy()})).unwrap();
        s.run("file.versions", &json!({"save": "Draft 1"})).unwrap();

        s.run("document.setText", &json!({"text": "Second revised content"})).unwrap();
        s.run("file.versions", &json!({"save": "Draft 2"})).unwrap();
        assert_eq!(s.versions.len(), 2);

        // Fresh session opening the same saved document loads both persisted snapshots.
        let mut reopened = Session::new(Document::new());
        reopened.set_versions_dir(versions_dir.clone());
        reopened.run("file.open", &json!({"path": doc_path.to_string_lossy()})).unwrap();
        assert_eq!(reopened.versions.len(), 2);
        assert_eq!(reopened.versions[0].0, "Draft 1");
        assert_eq!(reopened.versions[1].0, "Draft 2");

        // Restore Draft 1 and verify body text rolled back cleanly.
        reopened.run("file.versions", &json!({"restore": 0})).unwrap();
        assert!(reopened.doc.plain_text(StoryRef::Body).contains("First draft content"));

        // Delete Draft 1 and verify deletion persists on next open.
        reopened.run("file.versions", &json!({"delete": 0})).unwrap();
        assert_eq!(reopened.versions.len(), 1);
        assert_eq!(reopened.versions[0].0, "Draft 2");

        let mut after_delete = Session::new(Document::new());
        after_delete.set_versions_dir(versions_dir);
        after_delete.run("file.open", &json!({"path": doc_path.to_string_lossy()})).unwrap();
        assert_eq!(after_delete.versions.len(), 1);
        assert_eq!(after_delete.versions[0].0, "Draft 2");

        let _ = std::fs::remove_dir_all(&base);
    }
}
