//! Floating Voice Dictation pill (`Home › Voice › Dictate`): shown over the canvas while
//! `app.session.dictation.is_active()` is true, with language selector, live listening status,
//! and one-click Stop.

use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::Dialog;
use craft::ui::display::{Shade, Text};
use craft::ui::pickers::Select;
use craft::ui::primitives::IconId;
use craft::ui::runtime::env::Label;
use craft::ui::style::TypeRole;
use egui::{Align2, Ui, vec2};
use serde_json::json;

use crate::WordApp;

/// Common BCP-47 speech recognition locales offered in the floating Dictation pill.
const DICTATE_LOCALES: &[(&str, &str)] = &[
    ("en-US", "English (US)"),
    ("en-GB", "English (UK)"),
    ("en-IN", "English (India)"),
    ("es-ES", "Spanish"),
    ("fr-FR", "French"),
    ("de-DE", "German"),
    ("hi-IN", "Hindi"),
    ("ml-IN", "Malayalam"),
    ("pt-BR", "Portuguese"),
    ("ja-JP", "Japanese"),
];

/// Draws the modeless floating Dictation pill while voice dictation is active.
pub(crate) fn show(app: &mut WordApp, ui: &mut Ui) {
    if !app.session.dictation.is_active() {
        return;
    }
    if app.windows.native()
        && let Some(d) = app.session.dictation.document
        && d != app.session.document_id()
        && app.session.is_open(d)
    {
        return;
    }
    let current_lang = app.session.dictation.language.clone();
    let lang_idx = DICTATE_LOCALES
        .iter()
        .position(|(code, _)| code.eq_ignore_ascii_case(&current_lang))
        .unwrap_or(0);
    let mut stop_now = false;
    let mut new_lang: Option<&'static str> = None;

    let pad = f32::from(ui.style().spacing.window_margin.left);
    let at = app
        .canvas
        .canvas_rect()
        .map_or(ui.ctx().content_rect().center_bottom() + vec2(0.0, -pad * 2.0), |r| r.center_bottom() + vec2(0.0, -pad * 2.0));
    let mut open = true;
    Dialog::new(tl!("Dictate")).modeless().first_place(at, Align2::CENTER_BOTTOM).opened(Bind::bound(&mut open)).show(ui, |ui, _| {
        Bar::new(tl!("Dictate"), BarKind::Options).tab_stops().show(ui, |ui, _| {
            if IconButton::new(crate::icons::spec("dictate"))
                .label(tl!("Stop Dictation"))
                .tooltip(tl!("Stop Dictation"))
                .show(ui)
                .clicked()
            {
                stop_now = true;
            }
            Text::new(tl!("Listening…").to_owned()).role(TypeRole::Body).show(ui);
            let entries: Vec<Entry<usize>> = DICTATE_LOCALES.iter().enumerate().map(|(i, (_, name))| Entry::new(i, tl!(name).to_owned())).collect();
            if let Some(i) = Select::new(Label::from(tl!("Spoken language").to_owned()), Bind::given(lang_idx), &entries).show(ui).value().copied()
                && i != lang_idx
                && let Some((code, _)) = DICTATE_LOCALES.get(i)
            {
                new_lang = Some(*code);
            }
            if IconButton::new(IconId::new("square")).label(tl!("Stop")).tooltip(tl!("Stop Dictation")).show(ui).clicked() {
                stop_now = true;
            }
        });
        Text::new(tl!("Speak naturally — say \"period\", \"comma\", or \"new paragraph\".").to_owned())
            .role(TypeRole::Caption)
            .shade(Shade::Muted)
            .show(ui);
    });

    if stop_now || !open {
        let _ = app.run("tools.dictate", json!({"stop": true}));
    } else if let Some(code) = new_lang {
        let _ = app.run("tools.dictate", json!({"start": true, "language": code}));
    }
}
