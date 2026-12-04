//! Folio's floating Quick-Action Dock: a rounded, elevated pill dock anchored above the bottom
//! center of the document canvas, giving instant one-click access to command search, core formatting,
//! inserts, review/track changes, PDF export, and view modes without cluttering the writing surface.

use craft::behavior::overlay::{Align, Side};
use craft::behavior::{IconId, Metrics, Sense};
use craft::keymap::CommandRef;
use craft::theme::variant::Tone;
use craft::theme::{CustomVariant, Emphasis, RadiusStep, Tokens, Variant, VariantLook};
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::button::ButtonStyleKey;
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::contract::overlay::{Anchor, Overlay, Place};
use craft::ui::runtime::focus::FocusPolicy;
use craft::ui::contract::{
    Bind, Common, Component, Container, ContainerProps, Cx, Gap, Mount, NoValue, Outcome, Pad, Props as _, Role, Show as _, ShowContainer as _,
    Sizing, TooltipSpec,
};
use craft::ui::display::Divider;
use craft::ui::layout_components::Row;
use craft::ui::style::{ComponentStyle, StyleCx, SurfaceKind};
use egui::{Align2, Response, Ui};
use serde_json::{Value, json};

use crate::WordApp;

/// Rounded accent pill look for the dock's Command Search trigger.
fn search_pill_look(tokens: &Tokens) -> VariantLook {
    VariantLook::of(Emphasis::Solid, Tone::Accent, tokens).radius(RadiusStep::Pill)
}

const DOCK_SEARCH_PILL: CustomVariant = CustomVariant::new::<ButtonStyleKey>("folio.dock-search-pill", search_pill_look);

/// Whether the floating Quick-Action Dock should display in the current window state.
pub(crate) fn visible(app: &WordApp) -> bool {
    if !app.ui.floating_dock || !app.has_document() {
        return false;
    }
    if app.ui.backstage || app.modal_open() {
        return false;
    }
    if app.session.view.read_mode || app.session.view.focus_mode || app.session.view.full_screen_view {
        return false;
    }
    // Ink Replay uses the bottom-center anchor; yield to it while replaying strokes.
    if app.session.view.draw.replay {
        return false;
    }
    app.session.md_source.is_none()
}

/// Shows Folio's floating Quick-Action Dock above the bottom-center of the document area.
pub(crate) fn show(app: &mut WordApp, ui: &mut Ui) {
    if !visible(app) {
        // Away: say so, so the next appearance fades in instead of popping (see `crate::motion`).
        crate::motion::hidden(ui, "quick-dock");
        return;
    }
    // The dock fades in where it lands rather than appearing whole (see `crate::motion`).
    let appear = crate::motion::fade(ui, app, "quick-dock", "shown", 0.0);
    let Some(rect) = app.canvas.canvas_rect().filter(|r| {
        r.min.x.is_finite() && r.min.y.is_finite() && r.max.x.is_finite() && r.max.y.is_finite() && r.is_positive() && r.width() >= 560.0
    }) else {
        return;
    };
    // No focus scope of its own: the framework counts every focus-scoped layer as taking the
    // window's keys, and the dock is up whenever a document is, so with the pane scope Escape
    // stopped leaving Full Screen, Focus and Read Mode anywhere in the window.
    let overlay = Overlay::floating()
        .modeless()
        .focus(FocusPolicy::NONE)
        .place(Place::anchored(Anchor::Corner(rect, Align2::CENTER_BOTTOM), Side::Above, Align::Center));
    let mut open_search = false;
    let mut hide_dock = false;
    let _ = QuickDockLayer::new(overlay).show(ui, |ui, _| {
        if appear < 1.0 {
            ui.set_opacity(appear);
        }
        let _ = Bar::new(tl!("Folio Quick Dock").to_string(), BarKind::Tool).show(ui, |ui, _| {
            let _ = Row::new().gap(Gap::Inline).show(ui, |ui, _| {
                open_search = show_search_pill(ui);
                let _ = IconButton::command(IconId::new("folio.save"), CommandRef::new("file.save"))
                    .label(tl!("Quick Save").to_string())
                    .tooltip(TooltipSpec::new(tl!("Save document (Ctrl+S)").to_string()))
                    .show(ui);
                let _ = Divider::vertical().show(ui);
                show_format_group(app, ui);
                let _ = Divider::vertical().show(ui);
                show_insert_group(ui);
                let _ = Divider::vertical().show(ui);
                show_review_and_view_group(app, ui);
                let _ = Divider::vertical().show(ui);
                hide_dock = show_hide_button(ui);
            });
        });
    });
    if open_search {
        app.chrome.search = true;
        ui.ctx().request_repaint();
    }
    if hide_dock {
        let _ = app.run("ui.floatingDock", json!({"value": false}));
        ui.ctx().request_repaint();
    }
}

fn show_search_pill(ui: &mut Ui) -> bool {
    let tip = TooltipSpec::new(tl!("Search all 510+ Folio commands, tools and styles").to_string());
    Button::new(tl!("Search").to_string())
        .icon(IconId::new("folio.search"))
        .variant(Variant::Custom(DOCK_SEARCH_PILL))
        .tooltip(tip)
        .show(ui)
        .clicked()
}

fn format_flag(state: &Value, key: &str) -> bool {
    match state.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty() && s != "none",
        _ => false,
    }
}

fn show_format_group(app: &WordApp, ui: &mut Ui) {
    let st = folio_engine::cmd::format::state(&app.session);
    for (cmd, icon, label, active) in [
        ("format.bold", "bold", tl!("Bold"), format_flag(&st, "bold")),
        ("format.italic", "italic", tl!("Italic"), format_flag(&st, "italic")),
        ("format.underline", "underline", tl!("Underline"), format_flag(&st, "underline")),
    ] {
        let _ = ToggleButton::new(label.to_string(), Bind::given(active))
            .command(CommandRef::new(cmd))
            .icon(crate::icons::spec(icon))
            .icon_only()
            .tooltip(TooltipSpec::new(label.to_string()))
            .show(ui);
    }
    let _ = IconButton::command(IconId::new("highlight"), CommandRef::new("format.highlight"))
        .label(tl!("Highlight").to_string())
        .tooltip(TooltipSpec::new(tl!("Text Highlight Color").to_string()))
        .show(ui);
    let _ = IconButton::command(IconId::new("bullets"), CommandRef::with_params("para.bullets", json!({})))
        .label(tl!("Bullets").to_string())
        .tooltip(TooltipSpec::new(tl!("Bulleted List").to_string()))
        .show(ui);
    let _ = IconButton::command(crate::icons::spec("numbering"), CommandRef::with_params("para.numbering", json!({})))
        .label(tl!("Numbering").to_string())
        .tooltip(TooltipSpec::new(tl!("Numbered List").to_string()))
        .show(ui);
}

fn show_insert_group(ui: &mut Ui) {
    let _ = IconButton::command(IconId::new("table"), CommandRef::with_params("ui.dialog", json!({"name": "insertTable"})))
        .label(tl!("Insert Table").to_string())
        .tooltip(TooltipSpec::new(tl!("Insert Table…").to_string()))
        .show(ui);
    let _ = IconButton::command(IconId::new("picture"), CommandRef::with_params("insert.picture", json!({})))
        .label(tl!("Insert Picture").to_string())
        .tooltip(TooltipSpec::new(tl!("Insert Picture…").to_string()))
        .show(ui);
    let _ = IconButton::command(crate::icons::spec("equation"), CommandRef::with_params("insert.equation", json!({})))
        .label(tl!("Insert Equation").to_string())
        .tooltip(TooltipSpec::new(tl!("Insert Equation").to_string()))
        .show(ui);
    let _ = IconButton::command(IconId::new("newComment"), CommandRef::with_params("review.newComment", json!({})))
        .label(tl!("New Comment").to_string())
        .tooltip(TooltipSpec::new(tl!("New Comment").to_string()))
        .show(ui);
}

fn show_review_and_view_group(app: &WordApp, ui: &mut Ui) {
    let tracking = app.session.doc.settings.track_changes;
    let _ = ToggleButton::new(tl!("Track Changes").to_string(), Bind::given(tracking))
        .command(CommandRef::new("review.trackChanges"))
        .icon(crate::icons::spec("trackChanges"))
        .icon_only()
        .tooltip(TooltipSpec::new(tl!("Track Changes").to_string()))
        .show(ui);
    let nav = app.session.view.nav_pane;
    let _ = ToggleButton::new(tl!("Navigation Pane").to_string(), Bind::given(nav))
        .command(CommandRef::new("view.navigationPane"))
        .icon(crate::icons::spec("navPane"))
        .icon_only()
        .tooltip(TooltipSpec::new(tl!("Navigation Pane").to_string()))
        .show(ui);
    let _ = IconButton::command(crate::icons::spec("spelling"), CommandRef::new("review.spelling"))
        .label(tl!("Spelling & Grammar").to_string())
        .tooltip(TooltipSpec::new(tl!("Check Spelling & Grammar").to_string()))
        .show(ui);
    let _ = IconButton::command(crate::icons::spec("wordCount"), CommandRef::with_params("ui.dialog", json!({"name": "wordCount"})))
        .label(tl!("Document Insights").to_string())
        .tooltip(TooltipSpec::new(tl!("Word Count, Reading Time & Readability Insights").to_string()))
        .show(ui);
    let _ = IconButton::command(IconId::new("export"), CommandRef::with_params("ui.backstage", json!({"value": true, "page": "export"})))
        .label(tl!("Quick Export").to_string())
        .tooltip(TooltipSpec::new(tl!("Export to PDF, DOCX, ODT, HTML or Markdown").to_string()))
        .show(ui);
    let dark_page = app.session.view.dark_mode;
    let _ = ToggleButton::new(tl!("Dark Page").to_string(), Bind::given(dark_page))
        .command(CommandRef::new("view.darkMode"))
        .icon(crate::icons::spec("darkMode"))
        .icon_only()
        .tooltip(TooltipSpec::new(tl!("Switch Page Dark Mode").to_string()))
        .show(ui);
}

fn show_hide_button(ui: &mut Ui) -> bool {
    IconButton::new(IconId::new("folio.close"))
        .label(tl!("Hide Quick Dock").to_string())
        .tooltip(TooltipSpec::new(tl!("Hide Quick Dock (re-enable in View › Show › Quick Dock)").to_string()))
        .show(ui)
        .clicks
        > 0
}

/// The floating container layer for Folio's Quick-Action Dock.
#[derive(Component)]
#[component(container, unregistered)]
struct QuickDockLayer {
    #[common]
    common: Common,
    #[container]
    props: ContainerProps,
}

impl QuickDockLayer {
    fn new(overlay: Overlay) -> Self {
        let props = ContainerProps::new().mount(Mount::Layer(overlay)).surface(SurfaceKind::Floating).pad(Pad::Tight).sizing(Sizing::Content);
        QuickDockLayer { common: Common::new(), props }.label(tl!("Folio Quick Dock").to_string()).id_salt("folio-quick-dock")
    }
}

#[derive(Clone, Debug, Default, PartialEq, ComponentStyle)]
#[non_exhaustive]
struct QuickDockLayerStyle {
    #[style(metrics)]
    metrics: Metrics,
}

#[derive(Debug)]
struct QuickDockLayerOutput {
    response: Response,
}

impl Outcome for QuickDockLayerOutput {
    type Value = NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

impl Component for QuickDockLayer {
    const ROLE: Role = Role::GROUP;
    const PARTS: bool = false;
    const STOPS: bool = false;
    type Style = QuickDockLayerStyle;
    type Output = QuickDockLayerOutput;

    fn style(_: &StyleCx<'_>, _: QuickDockLayerStyleKey) -> QuickDockLayerStyle {
        QuickDockLayerStyle::default()
    }

    fn sense(&self) -> Sense {
        Sense::empty()
    }

    fn finish(self, cx: Cx<'_, Self>) -> QuickDockLayerOutput {
        QuickDockLayerOutput { response: cx.response.clone() }
    }
}

impl Container for QuickDockLayer {}
