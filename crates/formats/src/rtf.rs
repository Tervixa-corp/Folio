//! Rich Text Format (`.rtf`) import and export via `craft-rtf`.

use folio_doc::Document;

pub fn import(bytes: &[u8]) -> Result<Document, String> {
    let shared = craft_rtf::doc::import(bytes)?;
    folio_docx::from_shared_model(shared).map_err(|e| e.to_string())
}

pub fn parse(bytes: &[u8]) -> Result<crate::model::Flow, String> {
    let shared = craft_rtf::doc::import(bytes)?;
    Ok(craft_flow::from_doc(&shared))
}

pub fn export(doc: &Document) -> String {
    let Ok(shared) = folio_docx::to_shared_model(doc) else {
        return String::new();
    };
    // Stamp Folio as the generator (`{\*\generator Folio;}`), not the library default.
    craft_rtf::doc::export_with_generator(&shared, "Folio")
}
