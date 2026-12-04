//! LaTeX (`.tex`) import and export via `craft-latex`.

use folio_doc::{Document, SectionProps};

pub use craft_latex::{escape_text, latex_to_linear, linear_to_latex};

pub fn import(bytes: &[u8]) -> Document {
    folio_docx::from_shared_model(craft_latex::import(bytes)).unwrap_or_default()
}

pub fn import_on(bytes: &[u8], page: &SectionProps) -> Document {
    let mut d = import(bytes);
    d.last_section = page.clone();
    d
}

pub fn parse(text: &str) -> craft_flow::Flow {
    craft_latex::parse(text)
}

pub fn export(doc: &Document) -> String {
    match folio_docx::to_shared_model(doc) {
        // The library's header line names itself; Folio's files name Folio.
        Ok(shared) => craft_latex::export(&shared).replace("% Written by WordCraft (https://getartcraft.com/apps/wordcraft).", "% Written by Folio (https://tervixa.in)."),
        Err(_) => String::new(),
    }
}
