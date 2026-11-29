//! Contextual Immersive Reader ribbon tab (`View › Immersive Reader`): provides distraction-free
//! reading controls — Column Width, Page Color, Line Focus (None / 1 / 3 / 5 lines), Text Spacing,
//! Syllables, Read Aloud, and Close Immersive Reader.

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, ToggleButton};
use craft::ui::contract::{Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::layout_components::Stack;
use craft::ui::menu::MenuItem;
use wordcraft_engine::cmd::view::ReadPageColor;

use super::common::menu_button;
use super::{WordApp, json};

/// Draws the contextual Immersive Reader ribbon tab.
pub(super) fn immersive_reader(row: &mut RibbonRow<'_>, app: &mut WordApp) {
    let v = app.session.view.clone();
    let col_label = match v.read_column_width {
        None => "Auto",
        Some(w) if w <= 180.0 => "Very Narrow",
        Some(w) if w <= 240.0 => "Narrow",
        Some(w) if w <= 350.0 => "Moderate",
        _ => "Wide",
    };

    row.group(RibbonGroup::new("immersive.layout", tl!("Reading Layout").to_owned(), IconId::new("immersive").into()), |ui| {
        let col_btn = Button::new(tl!("Column\nWidth").to_owned())
            .icon(IconId::new("columns"))
            .tooltip(tl!("Adjust reading column width").to_owned())
            .arrangement(Arrangement::Stacked);
        menu_button(ui, col_btn, tl!("Column Width").to_owned(), Some("view.readColumnWidth"), |ui, _| {
            for (label, val) in [("Very Narrow", "narrow"), ("Narrow", "medium"), ("Moderate", "wide"), ("Wide", "page"), ("Auto", "auto")] {
                MenuItem::command(CommandRef::with_params("view.readColumnWidth", json!({"value": val})))
                    .label(tl!(label).to_owned())
                    .radio_mark(col_label == label)
                    .show(ui);
            }
        });

        let color_btn = Button::new(tl!("Page\nColor").to_owned())
            .icon(IconId::new("pageColor"))
            .tooltip(tl!("Choose a comfortable reading background").to_owned())
            .arrangement(Arrangement::Stacked);
        menu_button(ui, color_btn, tl!("Page Color").to_owned(), Some("view.readPageColor"), |ui, _| {
            for (color, label, val) in [
                (ReadPageColor::None, "None", "none"),
                (ReadPageColor::Sepia, "Sepia", "sepia"),
                (ReadPageColor::Inverse, "Inverse", "inverse"),
            ] {
                MenuItem::command(CommandRef::with_params("view.readPageColor", json!({"value": val})))
                    .label(tl!(label).to_owned())
                    .radio_mark(v.read_page_color == color)
                    .show(ui);
            }
        });

        let focus_btn = Button::new(tl!("Line\nFocus").to_owned())
            .icon(IconId::new("focus"))
            .tooltip(tl!("Focus on 1, 3, or 5 lines at a time").to_owned())
            .arrangement(Arrangement::Stacked);
        menu_button(ui, focus_btn, tl!("Line Focus").to_owned(), Some("view.immersiveLineFocus"), |ui, _| {
            for (lines, label) in [(0u8, "None"), (1u8, "One Line"), (3u8, "Three Lines"), (5u8, "Five Lines")] {
                MenuItem::command(CommandRef::with_params("view.immersiveLineFocus", json!({"lines": lines})))
                    .label(tl!(label).to_owned())
                    .radio_mark(v.immersive_line_focus == lines)
                    .show(ui);
            }
        });
    });

    row.group(RibbonGroup::new("immersive.text", tl!("Text Options").to_owned(), crate::icons::spec("lineSpacing")), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            ToggleButton::command(CommandRef::new("view.immersiveTextSpacing"))
                .label(tl!("Text Spacing").to_owned())
                .tooltip(tl!("Increase line spacing for easier reading").to_owned())
                .selected(v.read_line_spacing.is_some())
                .show(ui);
            ToggleButton::command(CommandRef::new("view.immersiveSyllables"))
                .label(tl!("Syllables").to_owned())
                .tooltip(tl!("Highlight syllable rhythm while reading").to_owned())
                .selected(v.immersive_syllables)
                .show(ui);
        });
    });

    row.group(RibbonGroup::new("immersive.speech", tl!("Speech").to_owned(), crate::icons::spec("readAloud")), |ui| {
        Button::command(CommandRef::new("review.readAloud"))
            .label(tl!("Read\nAloud").to_owned())
            .icon(crate::icons::spec("readAloud"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });

    row.group(RibbonGroup::new("immersive.close", tl!("Close").to_owned(), crate::icons::spec("close")), |ui| {
        Button::command(CommandRef::with_params("view.immersive", json!({"value": false})))
            .label(tl!("Close Immersive\nReader").to_owned())
            .icon(crate::icons::spec("close"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
}
