//! The File pages with a form or a list of their own: Info, Save As, Export (and Print) and Recover.

use craft::i18n::Direction;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Gap, LeastWidth, Props as _, Show as _, ShowContainer as _, Sizing, clicked};
use craft::ui::display::Text;
use craft::ui::form::{Field, FieldGroup};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::runtime::env::Label;
use craft::ui::text::TextField;
use egui::Ui;
use serde_json::json;

use super::{error_line, heading, label, subheading};
use crate::WordApp;

/// Recovery is a separate copy. Leaving this page never discards it.
pub(super) fn recovery(ui: &mut Ui, app: &mut WordApp) {
    heading(ui, "Recover documents");
    let _ = Text::new(label("Restore opens an unsaved copy. Your original file stays unchanged.")).show(ui);
    if app.session.password.is_some() {
        let _ = Text::new(label("Recovery is disabled while this document has a password.")).show(ui);
    }
    if let Some(error) = app.session.recovery_error() {
        error_line(ui, error);
    }
    if !app.session.recovery_ready() {
        let _ = Text::new(label("Local recovery is unavailable or still loading.")).show(ui);
    }
    let documents = app.session.recovery_documents();
    if documents.is_empty() && app.session.recovery_ready() {
        let _ = Text::new(label("No recovery copies.")).show(ui);
    }
    let busy = app.session.recovery_busy();
    for (at, doc) in documents.iter().enumerate() {
        let _ = Row::new().gap(Gap::Section).show(ui, |ui, _| {
            let _ = Text::new(doc.name.clone()).show(ui);
            let _ = Text::new(doc.saved_at.clone()).show(ui);
            if clicked(&Button::new(label("Restore")).id_salt(("restore", at)).enabled(!busy).show(ui)) {
                let _ = app.run("file.recover", json!({"restore": doc.id}));
            }
            if clicked(&Button::new(label("Discard…")).id_salt(("discard", at)).enabled(!busy).show(ui)) {
                let _ = app.run("ui.recoveryDiscard", json!({"id": doc.id}));
            }
        });
    }
    let _ = Row::new().gap(Gap::Tight).show(ui, |ui, _| {
        if clicked(&Button::new(label("Continue without restoring")).id_salt("recover-continue").show(ui)) {
            let _ = app.run("ui.backstage", json!({"value": false}));
            app.canvas.focus_page_after_pass();
        }
        if clicked(&Button::new(label("Refresh")).id_salt("recover-refresh").enabled(!busy && app.session.recovery_ready()).show(ui)) {
            let _ = app.run("file.recover", json!({"refresh": true}));
        }
    });
}

/// Save As: Browse… asks where to save. It has no recent-documents list: clicking one of those
/// opens it, which is not what Save As is for.
pub(super) fn save_as(ui: &mut Ui, app: &mut WordApp) {
    heading(ui, "Save As");
    if let Some(error) = app.backstage_state.save_as_error.clone() {
        error_line(ui, &error);
    }
    if clicked(&Button::new(label("Browse…")).id_salt("save-as-browse").show(ui)) {
        app.save_as_dialog();
    }
    // Linux and the BSDs (#3535): Folio's own browser when the system dialog doesn't appear.
    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    if clicked(&Button::new(label("Browse in Folio…")).id_salt("save-as-browse-own").show(ui)) {
        let _ = app.run("ui.fileBrowser", json!({"purpose": "save"}));
    }
    // A Word template in the user templates folder, which File › New lists under Personal (#2852).
    if clicked(
        &Button::new(label("Save as Word Template…"))
            .id_salt("save-as-template")
            .tooltip(tl!("Saves a .dotx template in your templates folder. It shows up in File › New under Personal.").to_owned())
            .show(ui),
    ) {
        let _ = app.run("ui.saveAsTemplate", json!({}));
    }
}

/// Info: the document's properties beside its statistics.
pub(super) fn info(ui: &mut Ui, app: &mut WordApp) {
    heading(ui, "Info");
    let info = app.session.run("file.info", &json!({})).unwrap_or_default();
    // The row starts at the reading start, so Properties are at the right in a mirrored interface.
    // Two equal columns across the page, as production's `ui.columns(2)`.
    let _ = Row::new().fill_width().gap(Gap::Section).show(ui, |ui, _| {
        // Protect Document stands a section apart from the properties above it (production's 18 pt).
        let _ = Stack::new().fill_width().gap(Gap::Section).show(ui, |ui, _| {
            let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| properties(ui, app, &info));
            let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| protect(ui, app, &info));
        });
        let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| statistics(ui, &info));
    });
}

/// The editable properties and the password controls.
fn properties(ui: &mut Ui, app: &mut WordApp, _info: &serde_json::Value) {
    subheading(ui, "Properties");
    // The fields edit a copy of the document's properties that is read afresh every pass, so each
    // change goes into the document as it is typed (#260): waiting for the field to lose focus
    // dropped the keystrokes, and leaving File with Escape never loses it at all. The keystrokes
    // of one visit to a field are a single undo step.
    let mut props = app.session.doc.core.clone();
    let mut edited = false;
    // A typing visit to a field is one gesture: its `Begin` starts an undo step and the updates
    // after it join that step. A value that arrives whole (`Set`) is a step of its own.
    let mut join = false;
    // PLAN: the `info_editing` field of `WordApp`/`WindowUi` (lib.rs, window_ui.rs, app.rs; app-hub) is unused now and goes.
    // Each field shows its name beside it, the names in one column so the fields line up (production's two-column table).
    let _ = FieldGroup::new(label("Properties")).show(ui, |ui, _| {
        for (name, value) in [
            ("Title", &mut props.title),
            ("Subject", &mut props.subject),
            ("Author", &mut props.creator),
            ("Keywords", &mut props.keywords),
            ("Category", &mut props.category),
        ] {
            let _ = Field::new(label(name)).show(ui, |ui, _| {
                let out = TextField::new(label(name), Bind::bound(&mut *value)).id_salt(("info-prop", name)).show(ui);
                if out.value().is_some() {
                    edited = true;
                    join = !out.events.began() && out.events.ended().is_none();
                }
            });
        }
    });
    if edited {
        if join {
            app.session.join_next_undo();
        }
        let _ = app.run(
            "file.properties",
            json!({"title": props.title, "subject": props.subject, "author": props.creator, "keywords": props.keywords, "category": props.category}),
        );
    }
    // Advanced Properties › Custom (#2982): view and edit the document's custom properties.
    if clicked(
        &Button::new(label("Advanced Properties…"))
            .id_salt("info-advanced")
            // Across the column, as production's button in its justified column.
            .sizing(Sizing::FillWidth)
            .tooltip(tl!("View and edit the document's custom properties.").to_owned())
            .show(ui),
    ) {
        let _ = app.run("ui.dialog", json!({"name": "customProperties"}));
    }
}

/// Protect Document, Inspect Document, and Version History controls on File › Info.
fn protect(ui: &mut Ui, app: &mut WordApp, info: &serde_json::Value) {
    subheading(ui, "Protect Document");
    let encrypted = info.get("encrypted").and_then(|v| v.as_bool()).unwrap_or(false);
    let is_final = app.session.doc.settings.protection.as_deref() == Some("readOnly")
        && app.session.doc.settings.protect_hash.is_empty();
    let _ = Text::new(if encrypted {
        label("A password is required to open this document.")
    } else if is_final {
        label("This document is marked as final (read-only). Click below to resume editing.")
    } else {
        label("Anyone can open this document. Encrypt it, mark it as final, or restrict editing.")
    })
    .show(ui);
    let _ = Row::new().wrap(true).gap(Gap::Tight).show(ui, |ui, _| {
        let name = if encrypted { label("Change Password…") } else { label("Encrypt with Password…") };
        if clicked(&Button::new(name).id_salt("info-encrypt").show(ui)) {
            let _ = app.run("file.encrypt", json!({}));
        }
        if encrypted && clicked(&Button::new(label("Remove Password")).id_salt("info-unencrypt").show(ui)) {
            let _ = app.run("file.encrypt", json!({"password": null}));
        }
        let final_label = if is_final { label("Edit Anyway (Unmark Final)") } else { label("Mark as Final") };
        if clicked(&Button::new(final_label).id_salt("info-mark-final").show(ui)) {
            let _ = app.run("file.markFinal", json!({"value": !is_final}));
        }
        if clicked(&Button::new(label("Restrict Editing…")).id_salt("info-restrict").show(ui)) {
            app.ui.backstage = false;
            let _ = app.run("ui.dialog", json!({"name": "restrictEditing"}));
        }
    });

    subheading(ui, "Inspect & Manage Document");
    let ver_count = app.session.versions.len();
    let ver_label = if ver_count == 0 {
        tl!("Version History…").to_owned()
    } else {
        format!("{} ({ver_count})", tl!("Version History…"))
    };
    let _ = Row::new().wrap(true).gap(Gap::Tight).show(ui, |ui, _| {
        if clicked(
            &Button::new(label("Inspect Document…"))
                .id_salt("info-inspect")
                .tooltip(tl!("Check the document for hidden metadata, comments, revisions, and personal information.").to_owned())
                .show(ui),
        ) {
            let _ = app.run("file.inspect", json!({}));
        }
        if clicked(
            &Button::new(label("Check Compatibility…"))
                .id_salt("info-compatibility")
                .tooltip(tl!("Check for features that behave differently in older Word versions or other export formats.").to_owned())
                .show(ui),
        ) {
            app.ui.backstage = false;
            let _ = app.run("ui.dialog", json!({"name": "compatibility"}));
        }
        if clicked(
            &Button::new(Label::from(ver_label.clone()))
                .id_salt("info-versions")
                .tooltip(tl!("View, save, and restore document version snapshots.").to_owned())
                .show(ui),
        ) {
            let _ = app.run("file.versions", json!({}));
        }
        let collab_label = if app.session.collab.is_active() {
            format!("{} ({})…", tl!("Live Co-Authoring"), app.session.collab.peer_count())
        } else {
            tl!("Live Co-Authoring (LAN)…").to_owned()
        };
        if clicked(
            &Button::new(Label::from(collab_label))
                .id_salt("info-collab")
                .tooltip(tl!("Host or join a local-first LAN WebSocket real-time co-authoring room.").to_owned())
                .show(ui),
        ) {
            app.ui.backstage = false;
            let _ = app.run("ui.dialog", json!({"name": "collab"}));
        }
    });
}

/// Account / Folio page: product edition, author profile, theme preference, and update actions.
pub(super) fn account(ui: &mut Ui, app: &mut WordApp) {
    heading(ui, "Account");
    let _ = Row::new().fill_width().gap(Gap::Section).show(ui, |ui, _| {
        let _ = Stack::new().fill_width().gap(Gap::Section).show(ui, |ui, _| {
            let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                subheading(ui, "Author Profile");
                let mut name = app.session.author.clone();
                let mut initials = app.session.initials.clone();
                let name_edited = Field::new(label("User name"))
                    .show(ui, |ui, _| TextField::new(label("User name"), Bind::bound(&mut name)).show(ui).value().is_some())
                    .inner
                    .unwrap_or(false);
                if name_edited {
                    let _ = app.run("file.setAuthor", json!({"author": name}));
                }
                let initials_edited = Field::new(label("Initials"))
                    .show(ui, |ui, _| TextField::new(label("Initials"), Bind::bound(&mut initials)).show(ui).value().is_some())
                    .inner
                    .unwrap_or(false);
                if initials_edited {
                    let _ = app.run("file.options", json!({"initials": initials}));
                }
            });

            let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
                subheading(ui, "Folio Theme");
                let _ = Row::new().wrap(true).gap(Gap::Tight).show(ui, |ui, _| {
                    for appearance in crate::theme::Appearance::ALL {
                        if clicked(
                            &Button::new(label(appearance.label()))
                                .id_salt(("account-theme", appearance.code()))
                                .selected(app.ui.theme == appearance)
                                .show(ui),
                        ) {
                            let _ = app.run("view.interfaceTheme", json!({"value": appearance.code()}));
                        }
                    }
                });
            });
        });

        let _ = Stack::new().fill_width().gap(Gap::Tight).show(ui, |ui, _| {
            subheading(ui, "Product Information");
            let _ = Text::new(format!("Folio {}", env!("CARGO_PKG_VERSION"))).show(ui);
            let _ = Text::new(label("By Tervixa Corp (https://tervixa.in)")).show(ui);
            let _ = Text::new(label("Standalone privacy-first word processor with full OOXML, ODF, PDF, and Markdown support.")).show(ui);
            let _ = Row::new().wrap(true).gap(Gap::Tight).show(ui, |ui, _| {
                if clicked(&Button::new(label("Check for Updates…")).id_salt("account-updates").show(ui)) {
                    let _ = app.run("ui.checkForUpdates", json!({}));
                }
                if clicked(&Button::new(label("About Folio")).id_salt("account-about").show(ui)) {
                    let _ = app.run("ui.dialog", json!({"name": "about"}));
                }
                if clicked(&Button::new(label("Options…")).id_salt("account-options").show(ui)) {
                    app.ui.backstage_page = "options".into();
                }
            });
        });
    });
}

/// The document's counts and its location.
fn statistics(ui: &mut Ui, info: &serde_json::Value) {
    subheading(ui, "Statistics");
    for (name, key) in [("Pages", "pages"), ("Words", "words"), ("Paragraphs", "paragraphs"), ("Sections", "sections"), ("Comments", "comments")] {
        let _ = Text::new(format!("{}: {}", tl!(name), info.get(key).map(|v| v.to_string()).unwrap_or_default())).show(ui);
    }
    let path = info.get("path").and_then(|v| v.as_str()).unwrap_or(tl!("Not saved yet"));
    // A path reads left to right whatever its folders are called, so it is set apart from the words
    // around it; a left-to-right interface gets it unchanged.
    let direction = if crate::i18n::current().rtl() { Direction::Rtl } else { Direction::Ltr };
    let shown = craft::i18n::path(path, direction);
    let _ = Text::new(tl!("Location: {path}").replace("{path}", &shown)).show(ui);
}

/// Export, and the Print page that shares its function: formats to save a copy in, or the print
/// settings with their preview.
pub(super) fn export(ui: &mut Ui, app: &mut WordApp) {
    if app.ui.backstage_page == "print" {
        heading(ui, "Print");
        // Print Markup (a print setting, as in Word): the comments beside each page.
        let mut markup = app.session.prefs.print_markup;
        let out = Checkbox::new(Bind::bound(&mut markup))
            .label(label("Print Markup"))
            .tooltip(
                tl!("Comments beside each page and tracked changes in PDFs, prints and images; a comment list at the end of web pages, Markdown and text.")
                    .to_owned(),
            )
            .show(ui);
        if out.value().is_some() {
            let _ = app.run("file.printMarkup", json!({"value": markup}));
        }
        crate::print_page::show(app, ui);
        return;
    }
    heading(ui, "Export");
    let _ = Text::new(label("Save a copy in another format. Printing goes through a PDF you can print from any viewer.")).show(ui);
    // The Print page's settings column: the format buttons fill it, not the page (as production's 320 pt rows).
    // The row keeps the page's width from reaching the column, so the column is as wide as its least width.
    let _ = Row::new().show(ui, |ui, _| {
        let _ = Stack::new().least_width(LeastWidth::Dialog).gap(Gap::Stack).show(ui, |ui, _| crate::print_page::export_formats(app, ui));
    });
}
