//! OpenDocument Text (`.odt`, `.ott`, `.fodt`) import and export via `craft-odf`.

use folio_doc::{Document, SectionProps};

pub use craft_odf::text::{CryptError, TEMPLATE_MIME, TEXT_MIME, decrypt, encrypt, is_encrypted};

fn shared_section(page: &SectionProps) -> craft_wordmodel::SectionProps {
    let mut d = Document::new();
    d.last_section = page.clone();
    folio_docx::to_shared_model(&d).map(|s| s.last_section).unwrap_or_default()
}

pub fn import(bytes: &[u8]) -> Result<Document, String> {
    let shared = craft_odf::text::import(bytes)?;
    folio_docx::from_shared_model(shared).map_err(|e| e.to_string())
}

pub fn import_on(bytes: &[u8], page: &SectionProps) -> Result<Document, String> {
    let shared = craft_odf::text::import_on(bytes, &shared_section(page))?;
    folio_docx::from_shared_model(shared).map_err(|e| e.to_string())
}

pub fn import_flat(bytes: &[u8]) -> Result<Document, String> {
    let shared = craft_odf::text::import_flat(bytes)?;
    folio_docx::from_shared_model(shared).map_err(|e| e.to_string())
}

pub fn import_flat_on(bytes: &[u8], page: &SectionProps) -> Result<Document, String> {
    let shared = craft_odf::text::import_flat_on(bytes, &shared_section(page))?;
    folio_docx::from_shared_model(shared).map_err(|e| e.to_string())
}

/// The library stamps its own name into the files it writes (`<meta:generator>` and the
/// built-in arrow markers' names). Folio's files name Folio: rewrite those exact tokens in
/// the package's XML parts. Any failure returns the original bytes — rebranding must never
/// break an export.
fn rebrand(bytes: Vec<u8>) -> Vec<u8> {
    let rename = |data: &[u8]| -> Vec<u8> {
        String::from_utf8_lossy(data)
            .replace("<meta:generator>WordCraft</meta:generator>", "<meta:generator>Folio</meta:generator>")
            .replace("WordCraft_20_", "Folio_20_")
            .replace("WordCraft Arrow", "Folio Arrow")
            .into_bytes()
    };
    let limits = craft_zip::Limits { max_entries: 10_000, max_total_bytes: 512 << 20 };
    let Ok(mut archive) = craft_zip::Archive::open(&bytes, limits) else { return bytes };
    let mut writer = craft_zip::Writer::new();
    let mut changed = false;
    for index in 0..archive.len() {
        let Ok(Some(name)) = archive.entry_name(index) else { return bytes };
        if archive.entry_is_dir(index).ok().flatten() == Some(true) {
            if writer.add_directory(&name).is_err() {
                return bytes;
            }
            continue;
        }
        let Ok(Some(data)) = archive.read(&name, 512 << 20) else { return bytes };
        let data = if name.ends_with(".xml") || name.ends_with(".rels") {
            let renamed = rename(&data);
            changed |= renamed != data;
            renamed
        } else {
            data
        };
        let stored = name == "mimetype" || archive.is_stored(&name) == Some(true);
        let compression = if stored { craft_zip::Compression::Stored } else { craft_zip::Compression::Deflated };
        if writer.add(&name, &data, compression).is_err() {
            return bytes;
        }
    }
    // Nothing to rename: keep the library's package byte for byte.
    if !changed {
        return bytes;
    }
    writer.finish().unwrap_or(bytes)
}

pub fn export(doc: &Document) -> Result<Vec<u8>, String> {
    let shared = folio_docx::to_shared_model(doc).map_err(|e| e.to_string())?;
    craft_odf::text::export(&shared).map(rebrand)
}

pub fn export_template(doc: &Document) -> Result<Vec<u8>, String> {
    let shared = folio_docx::to_shared_model(doc).map_err(|e| e.to_string())?;
    craft_odf::text::export_template(&shared).map(rebrand)
}

pub fn export_flat(doc: &Document) -> Result<Vec<u8>, String> {
    let shared = folio_docx::to_shared_model(doc).map_err(|e| e.to_string())?;
    // The library names its built-in arrow markers after itself; in Folio's flat files they
    // carry Folio's name (definition and references alike — one token, replaced whole).
    let flat = craft_odf::text::export_flat(&shared)?;
    let text = String::from_utf8_lossy(&flat).replace("WordCraft_20_", "Folio_20_").replace("WordCraft Arrow", "Folio Arrow");
    Ok(text.into_bytes())
}
