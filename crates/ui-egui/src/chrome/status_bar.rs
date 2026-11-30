//! The status bar: page, counts, part being edited, language, missing fonts, Overtype, the message, and the
//! view and zoom controls.

use std::cell::RefCell;

use craft::behavior::IconId;
use craft::keymap::CommandRef;
use craft::theme::ControlSize;
use craft::theme::variant::Variant;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{Button, ButtonOutput, IconButton, ToggleButton};
use craft::ui::contract::overlay::Anchor;
use craft::ui::contract::{Bind, BodyCx, Gap, Props as _, Show as _, ShowContainer as _, TooltipSpec, Trigger};
use craft::ui::display::{Divider, Text};
use craft::ui::layout_components::Row;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::value_drag::{Slider, SliderScale};
use egui::Ui;
use serde_json::json;
use wordcraft_doc::{PartKind, StoryRef};

use super::{dictionary_problem, status_count_text};
use crate::WordApp;

/// The largest zoom `view.zoom` takes, in percent (its range in `crates/engine/src/cmd/view.rs`): the zoom button
/// keeps the room of this value's text, so the controls before it hold still as the percentage changes (#1975).
const MOST_ZOOM_PERCENT: u32 = 500;

/// Fills the shell's status slot; with no document it shows nothing (#1129).
pub(crate) fn show(ui: &mut Ui, _cx: &mut BodyCx<'_>, app: &mut WordApp) {
    if !app.has_document() {
        return;
    }
    // The controls give way in a narrow window (#5886): the step that fits the room the page left them in the last
    // pass.
    let step = app.chrome.status_fit.step();
    // The bar runs its body and its trailing region one after the other, never one inside the other, so each
    // borrow below succeeds.
    let app = RefCell::new(app);
    let (page, count_rect, group) = (std::cell::Cell::new(None), std::cell::Cell::new(None), std::cell::Cell::new(None));
    let bar = Bar::new(tl!("Status Bar").to_string(), BarKind::Status)
        .trailing(|ui, _| {
            if let Ok(mut a) = app.try_borrow_mut() {
                group.set(controls(&mut a, ui, step));
            }
        })
        .show(ui, |ui, _| {
            if let Ok(mut a) = app.try_borrow_mut() {
                let (p, c) = readouts(&mut a, ui);
                page.set(Some(p));
                count_rect.set(c);
            }
        });
    if let Ok(mut a) = app.try_borrow_mut() {
        customize_menu(&mut a, ui, &bar.output.response, count_rect.get());
    }
    if let (Some(page), Some(group), Ok(mut a)) = (page.get(), group.get(), app.try_borrow_mut()) {
        // The texts scroll under the controls, and one shown only in part isn't drawn; the page is always shown, so
        // the controls have the bar less the page and the bar's pads and gaps.
        let room = bar.output.response.rect.width() - page.width() - STATUS_FIT_GAP;
        if a.chrome.status_fit.note(step, group.width(), room) {
            ui.ctx().request_repaint();
        }
    }
}

/// Right-click menu on the Status Bar: toggles which indicators and controls appear.
/// Right-clicking the word-count readout opens its own `"Status count"` menu instead.
fn customize_menu(app: &mut WordApp, ui: &mut Ui, anchor: &egui::Response, count_rect: Option<egui::Rect>) {
    let menu_id = ui.make_persistent_id("folio.status_bar.customize_menu");
    let (mut open, mut pos) = ui.ctx().data(|d| d.get_temp::<(bool, egui::Pos2)>(menu_id)).unwrap_or((false, anchor.rect.center()));
    if anchor.secondary_clicked() {
        let click_pos = anchor.interact_pointer_pos().unwrap_or(anchor.rect.center());
        if !count_rect.is_some_and(|r| r.contains(click_pos)) {
            open = true;
            pos = click_pos;
        }
    }
    if open {
        let sb = &mut app.ui.status_bar;
        Menu::new(tl!("Customize Status Bar").to_string())
            .opened_by(anchor, Trigger::Manual)
            .anchor(Anchor::Point(pos))
            .open(Bind::bound(&mut open))
            .show(ui, |ui, _| {
                MenuItem::heading(tl!("Customize Status Bar").to_string()).show(ui);
                for (label, flag) in [
                    ("Page Number", &mut sb.page_number),
                    ("Word Count", &mut sb.word_count),
                    ("Reading Time", &mut sb.reading_time),
                    ("Language", &mut sb.language),
                    ("Track Changes", &mut sb.track_changes),
                    ("Overtype", &mut sb.overtype),
                    ("Dictation", &mut sb.dictation),
                    ("View Shortcuts", &mut sb.view_shortcuts),
                    ("Zoom Slider", &mut sb.zoom_slider),
                ] {
                    if MenuItem::new(tl!(label).to_string()).check(*flag).show(ui).ran {
                        *flag = !*flag;
                    }
                }
            });
    }
    ui.ctx().data_mut(|d| d.insert_temp(menu_id, (open, pos)));
}

/// The room the status bar keeps beside the page and the controls: its pads at both ends and the gaps before and
/// after its end region.
const STATUS_FIT_GAP: f32 = 38.0;

/// A status item: a ghost button of `text`, with an optional tooltip.
fn item(ui: &mut Ui, text: String, tip: Option<String>) -> ButtonOutput {
    let mut button = Button::new(text).variant(Variant::GHOST);
    if let Some(tip) = tip {
        button = button.tooltip(TooltipSpec::new(tip));
    }
    button.show(ui)
}

/// The page in view (#3880), as the scrollbar's tip names it.
fn page_in_view(app: &mut WordApp) -> (usize, usize) {
    let l = app.session.layout();
    let last = l.pages.len().saturating_sub(1);
    let page = if let Some(p) = app.canvas.viewed_page {
        p.min(last) + 1
    } else if app.session.selects_whole_story() {
        app.session.page_hint.min(last) + 1
    } else {
        l.caret_on(&app.session.sel.focus, app.session.page_hint).map(|c| c.page + 1).unwrap_or(1)
    };
    (page, l.pages.len())
}

/// The members before the controls: what the document is and where the caret is. Returns the page item's rect
/// and (when visible) the word-count item's rect.
fn readouts(app: &mut WordApp, ui: &mut Ui) -> (egui::Rect, Option<egui::Rect>) {
    let sb = app.ui.status_bar.clone();
    let page_rect = if sb.page_number {
        let (page, pages) = page_in_view(app);
        let text = crate::i18n::fmt(tl!("Page {page} of {pages}"), &[("page", &page.to_string()), ("pages", &pages.to_string())]);
        // Bound to Go To, which opens its tab: the tooltip ends with Go To's key as this platform writes it
        // ("Go To (Ctrl+Alt+G)", "Go To (⌘⌥G)" on macOS, #3172).
        Button::command(CommandRef::new("edit.goto")).label(text).variant(Variant::GHOST).tooltip(tl!("Go To").to_string()).show(ui).response.rect
    } else {
        egui::Rect::NOTHING
    };
    let count_rect = sb.word_count.then(|| count(app, ui));
    if sb.reading_time {
        reading_time(app, ui);
    }
    if app.session.sel.focus.story != StoryRef::Body && !crate::canvas::in_text_box(app) {
        let label = match crate::canvas::part_kind(app, app.session.sel.focus.story) {
            Some(PartKind::Footnote) => tl!("Editing footnote"),
            Some(PartKind::Endnote) => tl!("Editing endnote"),
            _ => tl!("Editing header/footer"),
        };
        Text::new(label.to_string()).show(ui);
    }
    if sb.language {
        language(app, ui);
    }
    if sb.track_changes && app.session.doc.settings.track_changes {
        Text::new(tl!("Track Changes: On").to_string()).show(ui);
    }
    if sb.dictation
        && app.session.dictation.is_active()
        && item(ui, tl!("Dictating…").to_string(), Some(tl!("Voice dictation active — click to stop").to_string())).clicked()
    {
        let _ = app.run("tools.dictate", json!({"stop": true}));
    }
    if app.session.collab.is_active() {
        let count = app.session.collab.peer_count();
        let pill = if count == 1 { format!("Live · {count} peer") } else { format!("Live · {count} peers") };
        if item(ui, pill, Some(tl!("LAN WebSocket co-authoring active — click to manage peers").to_string())).clicked() {
            let _ = app.run("ui.dialog", json!({"name": "collab"}));
        }
    }
    missing_fonts(app, ui);
    if sb.overtype
        && app.session.prefs.overtype
        && item(ui, tl!("Overtype").to_string(), Some(tl!("Click to switch back to inserting").to_string())).clicked()
    {
        let _ = app.run("text.overtype", json!({"value": false}));
    }
    if let Some(message) = app.status_message() {
        // The whole message is in the tooltip; the bar has room for the beginning of it (#2402).
        let text = message.text.clone();
        message.tooltip(text).show(ui);
    }
    (page_rect, count_rect)
}

/// The live count: words (the default, as Word's status bar counts), characters with spaces, or characters
/// without spaces, whichever was chosen (#2797). A click opens Word Count; a right click the choice.
fn count(app: &mut WordApp, ui: &mut Ui) -> egui::Rect {
    let unit = app.ui.status_count;
    let counts = app.cached_status_counts();
    // A selected picture/shape/text box isn't a text selection: show the total.
    let text = if app.session.sel.is_collapsed() || crate::objects::selected(app).is_some() {
        status_count_text(unit, counts.in_unit(unit), None)
    } else {
        let selected = crate::count_in_unit(&app.session.selected_text(), unit);
        status_count_text(unit, counts.in_unit(unit), Some(selected))
    };
    let tip = format!(
        "{} words · {} characters ({} no spaces) — {}",
        counts.words,
        counts.chars,
        counts.chars_no_spaces,
        tl!("Click for Word Count & Document Insights")
    );
    let out = item(ui, text, Some(tip));
    if out.clicked() {
        let _ = app.run("ui.dialog", json!({"name": "wordCount"}));
    }
    // No `open` binding: with one the framework leaves the opening to the app, without it the opener opens the menu.
    Menu::context(tl!("Status count").to_string(), &out.response).values().show(ui, |ui, _| {
        for c in crate::StatusCount::ALL {
            MenuItem::command(CommandRef::with_params("ui.statusCount", json!({"value": c.code()})))
                .label(tl!(c.label()).to_string())
                .entry_checked(unit == c)
                .show(ui);
        }
    });
    out.response.rect
}

/// Live silent reading-time estimate beside the word count; clicking opens Word Count & Document Insights.
fn reading_time(app: &mut WordApp, ui: &mut Ui) {
    let words = app.cached_status_counts().words;
    if words == 0 {
        return;
    }
    let read_secs = wordcraft_engine::cmd::review::reading_time_seconds(words);
    let read_mins = wordcraft_engine::cmd::review::reading_time_minutes(words);
    let speak_mins = wordcraft_engine::cmd::review::speaking_time_minutes(words);
    let label = if read_secs < 60 { tl!("< 1 min read").to_string() } else { format!("~{read_mins} min read") };
    let tip = format!(
        "{} (~{} WPM) · {}: ~{speak_mins} min (~{} WPM)",
        tl!("Estimated reading time"),
        wordcraft_engine::cmd::review::READING_WPM,
        tl!("Speaking time"),
        wordcraft_engine::cmd::review::SPEAKING_WPM,
    );
    if item(ui, label, Some(tip)).clicked() {
        let _ = app.run("ui.dialog", json!({"name": "wordCount"}));
    }
}

/// The language at the caret; a click sets the proofing language (Review › Language).
fn language(app: &mut WordApp, ui: &mut Ui) {
    let lang = crate::ribbon::caret_language(app);
    let missing = crate::ribbon::caret_missing_dictionary(app);
    let unreadable = crate::ribbon::caret_unreadable_dictionary(app);
    let shown = if unreadable.is_some() {
        crate::i18n::fmt(tl!("{language} (dictionary unreadable)"), &[("language", &lang)])
    } else if missing.is_some() {
        crate::i18n::fmt(tl!("{language} (no dictionary)"), &[("language", &lang)])
    } else {
        lang.clone()
    };
    // The tooltip names the language in full: in a narrow window the item's text is shortened (#5886).
    let tip = dictionary_problem(&lang, &unreadable, missing).unwrap_or_else(|| shown.clone());
    let out = item(ui, shown, Some(tip));
    let menu =
        Menu::new(tl!("Language").to_string()).opened_by(&out.response, Trigger::Click).show(ui, |ui, _| crate::ribbon::language_menu(ui, app));
    // Dismissed, the menu hands focus back to this item; the page takes the keyboard back, so typing goes on in the
    // document (#1093). A press that closed it on a field leaves the field its focus.
    use craft::ui::runtime::overlay::CloseReason;
    if matches!(menu.closed, Some(CloseReason::Outside | CloseReason::Escape)) {
        app.canvas.focus_page_after_menu(ui.ctx(), out.response.id);
    }
}

/// Fonts the document uses that aren't installed: they're drawn in other fonts, so the text can wrap and
/// paginate unlike where the document was made.
fn missing_fonts(app: &mut WordApp, ui: &mut Ui) {
    let layout = app.session.layout();
    let missing = app.cached_missing_fonts(&layout).0;
    let count = missing.iter().filter(|f| !f.metric_compatible).count();
    if count == 0 {
        return;
    }
    // A hostile file can name thousands of fonts: list the first few.
    const SHOWN: usize = 20;
    let label = crate::i18n::tn(count as u64, "{n} font not installed", "{n} fonts not installed");
    // The warning sign before the count, as the old bar's (prod `chrome.rs:843`).
    let out = Button::new(label)
        .icon(IconId::new("fontMissing"))
        .variant(Variant::GHOST)
        .tooltip(TooltipSpec::new(tl!("Shown in substitute fonts. Click for details.").to_string()))
        .show(ui);
    Menu::new(tl!("Missing fonts").to_string()).opened_by(&out.response, Trigger::Click).show(ui, |ui, _| {
        MenuItem::heading(tl!("Not installed — shown as").to_string()).show(ui);
        for f in missing.iter().filter(|f| !f.metric_compatible).take(SHOWN) {
            MenuItem::heading(format!("{} → {}", f.font, f.shown_as.join(", "))).show(ui);
        }
        if count > SHOWN {
            MenuItem::heading(crate::i18n::tn((count - SHOWN) as u64, "…and {n} more", "…and {n} more")).show(ui);
        }
        Divider::horizontal().show(ui);
        if missing.iter().any(|f| f.download.is_some()) {
            MenuItem::command(CommandRef::with_params("ui.dialog", json!({"name": "fontDownload"})))
                .label(tl!("Get the Missing Fonts…").to_string())
                .show(ui);
        }
        MenuItem::command(CommandRef::new("font.add")).label(tl!("Add Font…").to_string()).show(ui);
    });
}

/// The view, zoom and Focus controls, which stay at the reading end outside the bar's scroll; returns the rect they
/// took. In a narrow window they give way by `fit` (#5886) so the page keeps its room: at 1 the zoom slider is left
/// out (Zoom Out, Zoom In and the percentage stay), at 2 Focus shows its icon alone as well.
fn controls(app: &mut WordApp, ui: &mut Ui, fit: usize) -> Option<egui::Rect> {
    use craft::ui::contract::Outcome as _;
    let sb = app.ui.status_bar.clone();
    let mut rects = Vec::new();
    let _ = Row::new().gap(Gap::Section).show(ui, |ui, _| {
        if sb.view_shortcuts {
            let focus = if fit >= 2 {
                IconButton::command(IconId::new("focus"), CommandRef::new("view.focus")).label(tl!("Focus").to_string()).show(ui).response
            } else {
                Button::command(CommandRef::new("view.focus"))
                    .label(tl!("Focus").to_string())
                    .icon(IconId::new("focus"))
                    .variant(Variant::GHOST)
                    .show(ui)
                    .response
            };
            rects.push(focus.rect);
            // Icons only, Read Mode first and Web Layout last, each named in its tooltip, the current view on (prod
            // `chrome.rs:925-943`).
            let _ = Row::new().gap(Gap::Item).show(ui, |ui, _| {
                let (mode, read) = (app.session.view.mode, app.session.view.read_mode);
                for (id, icon, name, on) in [
                    ("view.readMode", "readMode", tl!("Read Mode"), read),
                    ("view.printLayout", "printLayout", tl!("Print Layout"), mode == wordcraft_layout::ViewMode::Print && !read),
                    ("view.webLayout", "webLayout", tl!("Web Layout"), mode == wordcraft_layout::ViewMode::Web),
                ] {
                    // No command carries a checked state, so the view is given at the button (S-L415).
                    let out = ToggleButton::new(name.to_string(), Bind::given(on))
                        .command(CommandRef::new(id))
                        .icon(crate::icons::spec(icon))
                        .icon_only()
                        .tooltip(TooltipSpec::new(name.to_string()))
                        .show(ui);
                    rects.push(out.response().rect);
                }
            });
        }
        if !sb.zoom_slider {
            return;
        }
        let reading = app.session.view.read_mode;
        // Reading zoom changes only reading presentation, never the normal view zoom.
        let current = if reading { f64::from(app.session.view.read_zoom) } else { app.canvas.zoom() };
        let percent = (current * 100.0).round();
        let step = |app: &mut WordApp, plus: bool| {
            if reading {
                let value = if plus { (percent + 10.0).min(150.0) } else { (percent - 10.0).max(75.0) };
                let _ = app.run("view.readTextSize", json!({"value": value}));
            } else {
                let _ = app.run(if plus { "view.zoomIn" } else { "view.zoomOut" }, json!({}));
            }
        };
        let _ = Row::new().show(ui, |ui, _| {
            let out = IconButton::new(IconId::new("wordcraft.minus"))
                .label(tl!("Zoom Out").to_string())
                .tooltip(TooltipSpec::new(tl!("Zoom Out").to_string()))
                .show(ui);
            rects.push(out.response.rect);
            if out.response.clicked() {
                step(app, false);
            }
            if fit < 1 {
                let mut value = current;
                let range = if reading { 0.75..=1.5 } else { 0.1..=5.0 };
                let name = if reading { tl!("Text Size") } else { tl!("Zoom") };
                let slider = Slider::new(Bind::bound(&mut value), range)
                    .size(ControlSize::Md)
                    .scale(if reading { SliderScale::Linear } else { SliderScale::Log })
                    // A plain rail, as the old zoom slider's (prod `chrome.rs:911`): no fill up to the thumb.
                    .fill(false)
                    .label(name.to_string())
                    .show(ui);
                rects.push(slider.response().rect);
                if let Some(v) = slider.value() {
                    let command = if reading { "view.readTextSize" } else { "view.zoom" };
                    let _ = app.run(command, json!({"value": (*v * 100.0).round()}));
                }
            }
            let out = IconButton::new(IconId::new("wordcraft.plus"))
                .label(tl!("Zoom In").to_string())
                .tooltip(TooltipSpec::new(tl!("Zoom In").to_string()))
                .show(ui);
            rects.push(out.response.rect);
            if out.response.clicked() {
                step(app, true);
            }
            if !reading {
                // PLAN: assumed Button::room_for (ribbon-w2, S-L418)
                let out = Button::new(format!("{percent}%")).variant(Variant::GHOST).room_for(format!("{MOST_ZOOM_PERCENT}%")).show(ui);
                rects.push(out.response.rect);
                if out.clicked() {
                    let _ = app.run("ui.dialog", json!({"name": "zoom"}));
                }
            }
        });
    });
    super::union(rects)
}
