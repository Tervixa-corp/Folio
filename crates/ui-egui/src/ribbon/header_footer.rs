//! Contextual Header & Footer tab: appears automatically when the caret is editing a header or
//! footer story (`session.in_header_footer()`), and closes cleanly back to the body.

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, ToggleButton};
use craft::ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::Divider;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::MenuItem;
use craft::ui::runtime::env::UnitKind;
use craft::ui::text::NumberField;
use wordcraft_doc::{PartKind, StoryRef};

use super::common::{menu_button, stack_button};
use super::{WordApp, json};
use crate::undo_marks::apply_edits;

/// Draws the contextual Header & Footer ribbon tab.
pub(super) fn header_footer(row: &mut RibbonRow<'_>, app: &mut WordApp) {
    let sect = wordcraft_engine::cmd::page::sect(&app.session);
    let in_footer = matches!(
        app.session.sel.focus.story,
        StoryRef::Part(id) if app.session.doc.parts.get(&id).is_some_and(|p| p.kind == PartKind::Footer)
    );
    let odd_even = app.session.doc.settings.even_odd_headers;

    row.group(RibbonGroup::new("hf.hf", tl!("Header & Footer").to_owned(), IconId::new("header").into()), |ui| {
        menu_button(
            ui,
            Button::new(tl!("Header").to_owned()).icon(IconId::new("header")).arrangement(Arrangement::Stacked),
            tl!("Header").to_owned(),
            Some("insert.header"),
            |ui, _| {
                for (label, preset) in [("Blank", "blank"), ("Blank (Three Columns)", "blankThree"), ("Document Title", "title")] {
                    MenuItem::command(CommandRef::with_params("insert.header", json!({"preset": preset})))
                        .label(tl!(label).to_owned())
                        .show(ui);
                }
                Divider::horizontal().show(ui);
                MenuItem::command(CommandRef::new("insert.removeHeader")).label(tl!("Remove Header").to_owned()).show(ui);
            },
        );
        menu_button(
            ui,
            Button::new(tl!("Footer").to_owned()).icon(IconId::new("footer")).arrangement(Arrangement::Stacked),
            tl!("Footer").to_owned(),
            Some("insert.footer"),
            |ui, _| {
                for (label, preset) in [("Blank", "blank"), ("Blank (Three Columns)", "blankThree"), ("Page Number", "pageNumber")] {
                    MenuItem::command(CommandRef::with_params("insert.footer", json!({"preset": preset})))
                        .label(tl!(label).to_owned())
                        .show(ui);
                }
                Divider::horizontal().show(ui);
                MenuItem::command(CommandRef::new("insert.removeFooter")).label(tl!("Remove Footer").to_owned()).show(ui);
            },
        );
        menu_button(
            ui,
            Button::new(tl!("Page\nNumber").to_owned()).icon(crate::icons::spec("pageNumber")).arrangement(Arrangement::Stacked),
            tl!("Page Number").to_owned(),
            Some("insert.pageNumber"),
            |ui, _| {
                MenuItem::command(CommandRef::with_params("insert.pageNumber", json!({"position": "top", "align": "center"})))
                    .label(tl!("Top of Page").to_owned())
                    .show(ui);
                MenuItem::command(CommandRef::with_params("insert.pageNumber", json!({"position": "bottom", "align": "center"})))
                    .label(tl!("Bottom of Page").to_owned())
                    .show(ui);
                MenuItem::command(CommandRef::with_params("insert.pageNumber", json!({"position": "current"})))
                    .label(tl!("Current Position").to_owned())
                    .show(ui);
                Divider::horizontal().show(ui);
                MenuItem::command(CommandRef::with_params("ui.dialog", json!({"name": "pageNumbers"})))
                    .label(tl!("Format Page Numbers…").to_owned())
                    .show(ui);
            },
        );
    });

    row.group(RibbonGroup::new("hf.insert", tl!("Insert").to_owned(), crate::icons::spec("dateTime")), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            stack_button(
                Button::command(CommandRef::with_params("ui.dialog", json!({"name": "dateTime"})))
                    .label(tl!("Date & Time").to_owned())
                    .icon(crate::icons::spec("dateTime")),
            )
            .show(ui);
            stack_button(
                Button::command(CommandRef::with_params("ui.dialog", json!({"name": "field"})))
                    .label(tl!("Field…").to_owned())
                    .icon(IconId::new("quickParts")),
            )
            .show(ui);
            stack_button(
                Button::command(CommandRef::new("insert.picture"))
                    .label(tl!("Pictures").to_owned())
                    .icon(IconId::new("picture")),
            )
            .show(ui);
        });
    });

    row.group(RibbonGroup::new("hf.navigation", tl!("Navigation").to_owned(), IconId::new("next").into()), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            stack_button(
                Button::command(CommandRef::new("insert.editHeader"))
                    .label(tl!("Go to Header").to_owned())
                    .icon(IconId::new("header")),
            )
            .show(ui);
            stack_button(
                Button::command(CommandRef::new("insert.editFooter"))
                    .label(tl!("Go to Footer").to_owned())
                    .icon(IconId::new("footer")),
            )
            .show(ui);
            stack_button(
                Button::command(CommandRef::with_params("layout.linkToPrevious", json!({"footer": in_footer})))
                    .label(tl!("Link to Previous").to_owned())
                    .icon(IconId::new("wordcraft.link")),
            )
            .show(ui);
        });
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            stack_button(
                Button::command(CommandRef::new("hf.previous"))
                    .label(tl!("Previous").to_owned())
                    .icon(IconId::new("previous")),
            )
            .show(ui);
            stack_button(
                Button::command(CommandRef::new("hf.next"))
                    .label(tl!("Next").to_owned())
                    .icon(IconId::new("next")),
            )
            .show(ui);
        });
    });

    row.group(RibbonGroup::new("hf.options", tl!("Options").to_owned(), IconId::new("properties").into()), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            ToggleButton::command(CommandRef::with_params("layout.differentFirstPage", json!({"value": !sect.title_page})))
                .label(tl!("Different First Page").to_owned())
                .selected(sect.title_page)
                .show(ui);
            ToggleButton::command(CommandRef::with_params("layout.differentOddEven", json!({"value": !odd_even})))
                .label(tl!("Different Odd & Even Pages").to_owned())
                .selected(odd_even)
                .show(ui);
        });
    });

    row.group(RibbonGroup::new("hf.position", tl!("Position").to_owned(), crate::icons::spec("size")), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            let mut hdr = Some(f64::from(sect.header));
            let mut ftr = Some(f64::from(sect.footer));
            Row::new().show(ui, |ui, _| {
                let out = NumberField::new(tl!("Header from Top").to_owned(), Bind::bound(&mut hdr))
                    .unit_kind(UnitKind::Length)
                    .range(0.0..=300.0)
                    .show(ui);
                apply_edits(app, out.edit.events, |app, v: Option<f64>| {
                    if let Some(pt) = v {
                        let _ = app.run("hf.position", json!({"header": pt}));
                    }
                });
            });
            Row::new().show(ui, |ui, _| {
                let out = NumberField::new(tl!("Footer from Bottom").to_owned(), Bind::bound(&mut ftr))
                    .unit_kind(UnitKind::Length)
                    .range(0.0..=300.0)
                    .show(ui);
                apply_edits(app, out.edit.events, |app, v: Option<f64>| {
                    if let Some(pt) = v {
                        let _ = app.run("hf.position", json!({"footer": pt}));
                    }
                });
            });
        });
    });

    row.group(RibbonGroup::new("hf.close", tl!("Close").to_owned(), IconId::new("close").into()), |ui| {
        Button::command(CommandRef::new("insert.closeHeader"))
            .label(tl!("Close Header\nand Footer").to_owned())
            .icon(IconId::new("close"))
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
}
