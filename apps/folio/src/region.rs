//! The system region new documents follow (#838): the paper File › New starts on, the default
//! measurement unit and the decimal separator.
//!
//! `FOLIO_REGION` names a region outright; otherwise it is the system's regional format,
//! read once for desktop and web by [`folio_ui_egui::i18n::system_region`].

/// The system region.
pub fn system() -> folio_engine::Region {
    let named = std::env::var("FOLIO_REGION").ok().filter(|v| !v.trim().is_empty());
    // Runs without preferences (agents' and screenshot runs) behave the same on every machine:
    // en-US unless `FOLIO_REGION` says otherwise.
    if std::env::var_os("FOLIO_NO_PREFS").is_some() && named.is_none() {
        return folio_engine::Region::default();
    }
    if let Some(tag) = named {
        return folio_engine::Region::from_tag(&tag);
    }
    folio_ui_egui::i18n::system_region()
}
