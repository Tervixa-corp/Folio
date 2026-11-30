//! The caret and the input method's composition, painted after the tool host ran, so this
//! pass's press and keys have moved the caret before it is looked at. The marks are an app
//! canvas control, so they paint through the pipeline's `Draw` with theme stroke widths.

use craft::behavior::kurbo::Point;
use craft::behavior::motion::MotionMode;
use craft::behavior::{Input, Metrics};
use craft::pages::ui::{PageBody, PlacedPage};
use craft::ui::canvas::ToolPass;
use craft::ui::contract::{Access, Common, Component, Cx, MeasureCx, NoValue, Outcome, PaintUi, Props as _, Role, Show as _};
use craft::ui::fonts::FaceBytes;
use craft::ui::primitives::{Draw, FaceRun, PaintShape, StrokeWidth, TextRun};
use craft::ui::runtime::env::Label;
use craft::ui::style::{ComponentStyle, DataColor, StyleColor, StyleCx, TypeRole};
use egui::{Color32, CornerRadius, Pos2, Rect, Response, Ui, pos2, vec2};
use wordcraft_doc::{Path, Pos, StoryRef};
use wordcraft_layout::DocLayout;

use super::cursor::{caret_color_at, preedit_cursor_chars};
use super::story::dims_body;
use super::{WordApp, preview_sel};
use crate::caret_glide::{Bar, Look, LookRequest, blink_fading, look};

/// Where the caret stands on screen in this pass's placement, and what the painters need of it.
struct Placement {
    /// The caret's bar, pixel-snapped.
    bar: Bar,
    /// The page the caret is on.
    page: usize,
    /// The page point whose paper colour the caret contrasts with.
    probe: (f32, f32),
    /// The caret's height on screen.
    height: f32,
    /// The caret's left edge before snapping: where a composition starts.
    left: f32,
    /// The caret's bottom edge.
    bottom: f32,
    /// The caret is inside the equation being edited.
    in_equation: bool,
    /// The selection is collapsed, so a caret is drawn.
    collapsed: bool,
    /// The face, size and baseline on screen text typed at the caret takes, which a composition is drawn in. `None`
    /// in an equation, in turned text and without a style run.
    typing: Option<TypingFace>,
}

/// The face text typed at the caret asks for, its size and its baseline on screen (`DocLayout::typing_style`).
#[derive(Clone, Copy)]
struct TypingFace {
    /// The face the run's font resolves to, not a fallback face that drew the character before the caret.
    face: wordcraft_fonts::FaceRef,
    /// The run's size times the page's scale on screen.
    size: f32,
    /// The run's baseline on screen.
    baseline: f32,
}

/// The one rule for where the caret is, for the candidate window and the painter alike. `None`
/// without a caret on a placed page.
fn place(app: &WordApp, doc: &DocLayout, pages: &[PlacedPage]) -> Option<Placement> {
    if let Some(m) = app.session.math.clone()
        && let Some(bx) = doc.equation_box(&m.at, app.session.page_hint)
        && let Some(pr) = pages.iter().find(|p| p.page == bx.page)
        && let Some(slot) = bx.math.slot(&m.pos.path, m.pos.off)
    {
        let s = pr.scale as f32;
        let x = (pr.rect.min.x + (bx.x + slot.x) * s).round() + 0.5;
        let y0 = pr.rect.min.y + (bx.base - slot.y - slot.a) * s;
        let y1 = pr.rect.min.y + (bx.base - slot.y + slot.d) * s;
        return Some(Placement {
            bar: [pos2(x, y0), pos2(x, y1)],
            page: bx.page,
            probe: (bx.x + slot.x, bx.base - slot.y + (slot.d - slot.a) / 2.0),
            height: y1 - y0,
            left: x,
            bottom: y1,
            in_equation: true,
            collapsed: true,
            typing: None,
        });
    }
    let sel = preview_sel(app).unwrap_or(&app.session.sel);
    let c = doc.caret_on(&sel.focus, app.session.page_hint)?;
    // A caret whose page is scrolled out of view still has a place: the input method keeps its context and
    // surroundings there (production placed it from every laid page), from the page's rect in the whole layout.
    let unplaced;
    let pr = match pages.iter().find(|p| p.page == c.page) {
        Some(pr) => pr,
        None => {
            let rect = *app.canvas.shown.laid.get(c.page)?;
            let scale = match pages.first() {
                Some(p) => p.scale,
                None => f64::from(rect.width() / doc.pages.get(c.page)?.w.max(1.0)),
            };
            unplaced = PlacedPage::new(c.page, rect, scale, (0.0, rect.height()));
            &unplaced
        }
    };
    let scale = pr.scale as f32;
    let x = pr.rect.min.x + c.x * scale;
    let y0 = pr.rect.min.y + c.top * scale;
    let y1 = y0 + c.height * scale;
    let bar = if c.width > 0.0 {
        // Turned text (a table cell's text direction): the caret lies across the page.
        [pos2(x, y0.round() + 0.5), pos2(x + c.width * scale, y0.round() + 0.5)]
    } else {
        [pos2(x.round() + 0.5, y0), pos2(x.round() + 0.5, y1)]
    };
    // Word draws a composition in the font and size of the text it goes into; not in turned text, whose lines aren't
    // horizontal.
    let typing = if c.width > 0.0 {
        None
    } else {
        doc.typing_style(&sel.focus, app.session.page_hint)
            .filter(|(run, base)| run.size.is_finite() && run.size > 0.0 && base.is_finite())
            .map(|(run, base)| TypingFace { face: run.requested_face, size: run.size * scale, baseline: pr.rect.min.y + base * scale })
    };
    Some(Placement {
        bar,
        page: c.page,
        probe: (c.x + c.width / 2.0, c.top + c.height / 2.0),
        height: y1 - y0,
        left: x,
        bottom: y1,
        in_equation: false,
        collapsed: sel.is_collapsed(),
        typing,
    })
}

/// The candidate window's rect for a caret bar: at least a point across each way.
fn report_rect(bar: Bar) -> Rect {
    let r = Rect::from_two_pos(bar[0], bar[1]);
    Rect::from_min_max(r.min, pos2(r.max.x.max(r.min.x + 1.0), r.max.y.max(r.min.y + 1.0)))
}

fn step(app: &mut WordApp, request: LookRequest) -> Look {
    let mut glide = std::mem::take(&mut app.canvas.glide);
    let l = look(&mut glide, app, request);
    app.canvas.glide = glide;
    l
}

/// Default fallback accent color for remote co-author carets (Folio blue).
const FALLBACK_PEER_COLOR: Color32 = Color32::from_rgb(0x15, 0x60, 0x82);

/// Maximum Unicode scalar values shown in a remote co-author's on-canvas name flag.
const MAX_PEER_FLAG_CHARS: usize = 24;

/// One remote LAN co-author's on-canvas caret bar and colored author name flag.
#[derive(Clone, Debug, PartialEq)]
struct RemoteCaret {
    /// Caret bar in screen coordinates (pixel-snapped, horizontal or turned vertical text).
    bar: Bar,
    /// Placed page rectangle containing this caret, used to keep the author flag inside the page.
    page_rect: Rect,
    /// Distinct peer badge color parsed from `#RRGGBB`.
    color: Color32,
    /// Trimmed, bounded author name painted inside the flag pill.
    author: String,
}

/// Parses a `#RRGGBB` or `RRGGBB` peer presence color, falling back to Folio blue on invalid input.
fn parse_peer_color(hex: &str) -> Color32 {
    let raw = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if raw.len() != 6 || !raw.is_ascii() {
        return FALLBACK_PEER_COLOR;
    }
    let Ok(r) = u8::from_str_radix(&raw[0..2], 16) else { return FALLBACK_PEER_COLOR };
    let Ok(g) = u8::from_str_radix(&raw[2..4], 16) else { return FALLBACK_PEER_COLOR };
    let Ok(b) = u8::from_str_radix(&raw[4..6], 16) else { return FALLBACK_PEER_COLOR };
    Color32::from_rgb(r, g, b)
}

/// Formats a remote peer's display name for the on-canvas flag pill (defaults to `"Guest"` and bounds length).
fn peer_flag_label(author: &str) -> String {
    let trimmed = author.trim();
    if trimmed.is_empty() {
        return "Guest".to_string();
    }
    let mut chars = trimmed.chars();
    let head: String = chars.by_ref().take(MAX_PEER_FLAG_CHARS).collect();
    if chars.next().is_some() { format!("{head}…") } else { head }
}

/// Resolves a remote peer's `(para, off)` against the local body story, clamping `off` to a valid UTF-8 boundary.
fn clamped_peer_pos(doc: &wordcraft_doc::Document, para: usize, off: usize) -> Option<Pos> {
    if u32::try_from(para).is_err() {
        return None;
    }
    let path = Path::top(para);
    let p = doc.para(StoryRef::Body, &path)?;
    let mut safe_off = off.min(p.text.len());
    while safe_off > 0 && !p.text.is_char_boundary(safe_off) {
        safe_off -= 1;
    }
    Some(Pos { story: StoryRef::Body, path, off: safe_off })
}

/// Places a remote co-author's name flag above their caret (or below when near the page top),
/// clamped horizontally inside `page_rect` so the pill stays legible on screen.
fn peer_flag_rect(bar: Bar, page_rect: Rect, flag_w: f32, flag_h: f32) -> Rect {
    let margin = 2.0;
    let top_x = bar[0].x.min(bar[1].x);
    let top_y = bar[0].y.min(bar[1].y);
    let bot_y = bar[0].y.max(bar[1].y);
    let min_x = page_rect.min.x + margin;
    let max_x = (page_rect.max.x - flag_w - margin).max(min_x);
    let flag_x = top_x.clamp(min_x, max_x);
    let flag_y = if top_y - flag_h >= page_rect.min.y + margin { top_y - flag_h } else { bot_y + 1.0 };
    Rect::from_min_size(pos2(flag_x, flag_y), vec2(flag_w, flag_h))
}

/// Projects all active remote LAN co-authors onto currently placed pages.
/// Returns immediately without allocation when co-authoring is offline.
fn remote_carets(app: &WordApp, doc: &DocLayout, pages: &[PlacedPage]) -> Vec<RemoteCaret> {
    if !app.session.collab.is_active() {
        return Vec::new();
    }
    let snap = app.session.collab.snapshot();
    let mut out = Vec::new();
    for peer in &snap.peers {
        if peer.peer_id == snap.peer_id {
            continue;
        }
        let Some(pos) = clamped_peer_pos(&app.session.doc, peer.para, peer.off) else { continue };
        let Some(c) = doc.caret(&pos) else { continue };
        let Some(pr) = pages.iter().find(|p| p.page == c.page) else { continue };
        let scale = pr.scale as f32;
        let x = pr.rect.min.x + c.x * scale;
        let y0 = pr.rect.min.y + c.top * scale;
        let y1 = y0 + c.height * scale;
        let bar = if c.width > 0.0 {
            [pos2(x, y0.round() + 0.5), pos2(x + c.width * scale, y0.round() + 0.5)]
        } else {
            [pos2(x.round() + 0.5, y0), pos2(x.round() + 0.5, y1)]
        };
        out.push(RemoteCaret {
            bar,
            page_rect: pr.rect,
            color: parse_peer_color(&peer.color),
            author: peer_flag_label(&peer.author),
        });
    }
    out
}

/// Paints the caret, remote co-author carets, glide/fade, and composition over the pages of `body`;
/// reports the editor to the input method with this pass's final caret.
pub(crate) fn paint_caret(app: &mut WordApp, ui: &mut Ui, pass: &ToolPass, body: &PageBody<'_>, motion: MotionMode) {
    let ctx = ui.ctx().clone();
    let focused = app.canvas.focused(&ctx);
    crate::dialogs_smart_art::end_typing_run(app, focused);
    let doc = app.session.layout();
    let peers = remote_carets(app, &doc, body.pages);
    let Some(pl) = place(app, &doc, body.pages) else {
        if !peers.is_empty() {
            CaretMarks::new(tl!("Text cursor").to_string(), Vec::new(), peers, None).show_at(ui, pass.rect);
        }
        return;
    };

    let zoom_key = body.view.zoom.to_bits();
    // The glide runs in content space: where the document's origin lands on screen.
    let content_origin = body.view.to_screen(Point::ZERO);
    let now = craft::ui::runtime::pointer::frame(&ctx).time;
    let since_ms = app.canvas.glide.since_restart_ms(craft::platform::clock::monotonic_ms());
    let on = ((since_ms / 530.0) as u64).is_multiple_of(2);
    let dim_body = dims_body(app, &doc);
    let frame_nr = ctx.cumulative_frame_nr();
    let keys = !pass.editor_input.is_empty();
    // PLAN: assumed `ToolPass::press.phase` readable here (`PressPhase::Idle` when no button is involved).
    let pointer = !matches!(pass.press.phase, craft::behavior::press::PressPhase::Idle);
    // The view this pass shows: the page view reports its view on every pass, changed or not, so the glide compares
    // where the document lies on screen and at what zoom with the last pass's.
    let view = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (zoom_key, content_origin.x.to_bits(), content_origin.y.to_bits()).hash(&mut h);
        h.finish()
    };
    let request = |target: Bar, shown: bool| LookRequest {
        content_origin,
        target,
        shown,
        since_ms,
        on,
        now,
        frame_nr,
        viewport: pass.rect,
        keys,
        pointer,
        motion,
        view,
    };
    let ink = |app: &mut WordApp| caret_color_at(app, &doc, pl.page, pl.probe.0, pl.probe.1, zoom_key, dim_body);

    let shown = pl.collapsed && focused;
    let mut bars: Vec<(Bar, Color32)> = Vec::new();
    let mut composition = None;
    if focused && !pl.in_equation && !app.canvas.ime_preedit.is_empty() {
        // The caret is steady inside the composition, so the glide stands down while it shows.
        app.canvas.glide.reset();
        let text = app.canvas.ime_preedit.clone();
        let cursor = preedit_cursor_chars(&text, app.canvas.ime_preedit_range.as_ref());
        composition = Some(Composition {
            left: pl.left,
            bottom: pl.bottom,
            height: pl.height,
            room: (pass.rect.right() - pl.left).max(0.0),
            text,
            cursor,
            color: ink(app),
            typing: pl.typing,
        });
    } else {
        let look = step(app, request(pl.bar, shown));
        if shown && look.opacity > 0.0 {
            bars.push((look.bar, ink(app).gamma_multiply(look.opacity)));
        }
        if look.moving {
            ctx.request_repaint();
        } else if shown && blink_fading(since_ms / 1000.0, app.canvas.glide.secs()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        } else if focused {
            ctx.request_repaint_after(std::time::Duration::from_millis(530 - (since_ms as u64 % 530)));
        }
    }
    let mut report = report_rect(pl.bar);
    if !bars.is_empty() || !peers.is_empty() || composition.is_some() {
        // Over the whole view, as the other marks on the page: the marks measure nothing, so a flow placement would give
        // them an empty rect that clips their strokes away.
        let out = CaretMarks::new(tl!("Text cursor").to_string(), bars, peers, composition).show_at(ui, pass.rect);
        // The candidate window sits at the input method's cursor inside the composition, as production placed it.
        if let Some(x) = out.composition_caret {
            report = Rect::from_min_max(pos2(x, report.min.y), pos2(x + 1.0, report.max.y));
        }
    }
    // Reported after the marks, which lay the composition out: this pass's final caret for the input method.
    crate::keys::report_editor(app, pass, &ctx, report);
}

/// An input method's composition drawn from the caret.
struct Composition {
    left: f32,
    bottom: f32,
    height: f32,
    /// The width from `left` to the canvas's right edge.
    room: f32,
    text: String,
    /// Where the caret stands in the composition, in characters from its start.
    cursor: usize,
    color: Color32,
    /// The face, size and baseline it is drawn in; without them, the interface font from the caret's bottom.
    typing: Option<TypingFace>,
}

/// The style of the caret marks: the composition's ink and remote co-author flag ink.
#[derive(Clone, Debug, PartialEq, ComponentStyle)]
#[non_exhaustive]
pub(crate) struct CaretMarksStyle {
    #[style(metrics)]
    metrics: Metrics,
    /// The composition's text.
    ink: StyleColor,
    /// High-contrast text color drawn inside colored remote co-author name flags.
    peer_ink: StyleColor,
}

/// The caret bars, remote co-author carets/flags, and composition underline painted over the page.
#[derive(craft::ui::contract::Component, craft::ui::contract::Props)]
#[component(canvas_control)]
pub(crate) struct CaretMarks {
    #[common]
    common: Common,
    bars: Vec<(Bar, Color32)>,
    peers: Vec<RemoteCaret>,
    composition: Option<Composition>,
    /// Where the paint put the caret inside the composition (screen x), measured from the laid-out text.
    composition_caret: Option<f32>,
}

impl CaretMarks {
    /// The marks named `label`: local caret bars, remote co-author carets, and a composition.
    fn new(label: impl Into<Label>, bars: Vec<(Bar, Color32)>, peers: Vec<RemoteCaret>, composition: Option<Composition>) -> Self {
        CaretMarks { common: Common::new(), bars, peers, composition, composition_caret: None }.label(label)
    }
}

/// What the marks report: the caret's place inside the composition they drew, for the candidate window.
pub(crate) struct CaretMarksOutput {
    response: Response,
    composition_caret: Option<f32>,
}

impl Outcome for CaretMarksOutput {
    type Value = NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

/// The key a document face is drawn under among the context's document faces: one per loaded face, whose id is unique
/// in the process and stands for its file, index and variation setting.
pub(crate) fn face_key(face: wordcraft_fonts::FaceRef) -> String {
    format!("wordcraft-face:{}", face.id())
}

/// The bytes, index and variation setting of `face`, read the first time it is drawn. The framework's document-face
/// registry keeps the faces within its byte budget.
fn face_bytes(face: wordcraft_fonts::FaceRef) -> Option<FaceBytes> {
    let data = face.data();
    Some(FaceBytes::new(std::sync::Arc::from(data), face.index()).coords(face.coords.iter().copied()))
}

/// Paints one remote co-author's colored caret bar and rounded author name flag, avoiding overlap with earlier flags.
fn paint_remote_caret(draw: &Draw<'_>, peer: &RemoteCaret, peer_ink: StyleColor, placed_flags: &mut Vec<Rect>) {
    let accent = DataColor::new(peer.color);
    draw.stroke(&PaintShape::Path(peer.bar.to_vec()), StrokeWidth::Medium, accent);
    let run = TextRun::new(peer.author.as_str()).role(TypeRole::Caption).color(peer_ink);
    let measured = draw.layout(&run, f32::INFINITY).galley.size();
    let (pad_x, pad_y) = (4.0, 1.0);
    let flag_w = (measured.x + 2.0 * pad_x).min((peer.page_rect.width() - 4.0).max(24.0));
    let flag_h = (measured.y + 2.0 * pad_y).max(14.0);
    let mut flag = peer_flag_rect(peer.bar, peer.page_rect, flag_w, flag_h);
    // Offset colliding flags stacked on the same line so every collaborator name stays legible.
    for _ in 0..4 {
        if !placed_flags.iter().any(|prev| prev.intersects(flag)) {
            break;
        }
        let shifted_up = flag.translate(vec2(0.0, -(flag_h + 2.0)));
        flag = if shifted_up.min.y >= peer.page_rect.min.y + 2.0 {
            shifted_up
        } else {
            flag.translate(vec2(0.0, flag_h + 2.0))
        };
    }
    placed_flags.push(flag);
    draw.data_fill(&PaintShape::Rect(flag, CornerRadius::same(3)), accent);
    draw.text(flag.shrink2(vec2(pad_x, pad_y)), &run);
}

impl Component for CaretMarks {
    const ROLE: Role = Role::GRAPHICS_OBJECT;
    const ALT_ROLES: &'static [Role] = &[Role::None];
    const INPUT: Input = Input::Display;
    const PARTS: bool = false;
    const STOPS: bool = false;
    const OVERLAYS: bool = false;
    type Style = CaretMarksStyle;
    type Output = CaretMarksOutput;

    fn style(cx: &StyleCx<'_>, _: CaretMarksStyleKey) -> CaretMarksStyle {
        // Without a typing face the composition is an interface text run, which takes a theme colour: its glyphs use the
        // overlay ink while its underline and caret use the paper contrast.
        CaretMarksStyle {
            metrics: Metrics::new(),
            ink: cx.color(cx.tokens.color.overlay.stroke),
            peer_ink: cx.color(cx.tokens.color.text.on_strong),
        }
    }

    fn measure(&mut self, _: &MeasureCx<'_, Self>) -> egui::Vec2 {
        egui::Vec2::ZERO
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let draw = ui.draw();
        // Paint remote LAN co-author carets and colored author name flags first so the local caret stays on top.
        let mut placed_flags: Vec<Rect> = Vec::with_capacity(self.peers.len());
        for peer in &self.peers {
            paint_remote_caret(&draw, peer, cx.style.peer_ink, &mut placed_flags);
        }
        for (bar, color) in &self.bars {
            draw.stroke(&PaintShape::Path(bar.to_vec()), StrokeWidth::Medium, DataColor::new(*color));
        }
        let Some(c) = &self.composition else { return };
        let color = DataColor::new(c.color);
        let (layout, top, bottom) = match &c.typing {
            // In the text's own face and size, its first baseline on the line's, as typed text would sit. Characters the
            // face lacks (CJK in a Latin font) come from the interface fonts; a size past the font atlas is capped.
            Some(t) => {
                let key = face_key(t.face);
                let layout = draw.face_run(pos2(c.left, t.baseline), &FaceRun::new(c.text.as_str(), &key, t.size, color), || face_bytes(t.face));
                let top = t.baseline - layout.first_baseline;
                let bottom = top + layout.size().y;
                (layout, top, bottom)
            }
            None => {
                let rect = Rect::from_min_size(pos2(c.left, c.bottom - c.height), vec2(c.room, c.height));
                (draw.text(rect, &TextRun::new(c.text.as_str()).color(cx.style.ink)), c.bottom - c.height, c.bottom)
            }
        };
        let width = layout.size().x;
        let underline: Vec<Pos2> = vec![pos2(c.left, bottom), pos2(c.left + width, bottom)];
        draw.stroke(&PaintShape::Path(underline), StrokeWidth::Thin, color);
        let x = (c.left + layout.char_x(c.cursor)).round() + 0.5;
        draw.stroke(&PaintShape::Path(vec![pos2(x, top), pos2(x, bottom)]), StrokeWidth::Medium, color);
        self.composition_caret = Some(x);
    }

    fn access(&self, access: &mut Access, _: &Cx<'_, Self>) {
        access.role(Role::None);
    }

    fn finish(self, cx: Cx<'_, Self>) -> CaretMarksOutput {
        CaretMarksOutput { response: cx.response.clone(), composition_caret: self.composition_caret }
    }
}

#[cfg(test)]
mod tests {
    use super::{FALLBACK_PEER_COLOR, MAX_PEER_FLAG_CHARS, clamped_peer_pos, parse_peer_color, peer_flag_label, peer_flag_rect};
    use egui::{Color32, Rect, pos2, vec2};

    #[test]
    fn parse_peer_color_parses_hex_and_falls_back_gracefully() {
        assert_eq!(parse_peer_color("#156082"), Color32::from_rgb(0x15, 0x60, 0x82));
        assert_eq!(parse_peer_color("C04F15"), Color32::from_rgb(0xC0, 0x4F, 0x15));
        assert_eq!(parse_peer_color(" #196b24 "), Color32::from_rgb(0x19, 0x6B, 0x24));
        assert_eq!(parse_peer_color(""), FALLBACK_PEER_COLOR);
        assert_eq!(parse_peer_color("#ZZ0000"), FALLBACK_PEER_COLOR);
        assert_eq!(parse_peer_color("#123"), FALLBACK_PEER_COLOR);
    }

    #[test]
    fn peer_flag_label_trims_defaults_and_truncates_utf8() {
        assert_eq!(peer_flag_label("  Alice  "), "Alice");
        assert_eq!(peer_flag_label(""), "Guest");
        assert_eq!(peer_flag_label("   "), "Guest");
        let long = "Éléonore-Marie-Joséphine-Claire";
        let shortened = peer_flag_label(long);
        assert!(shortened.ends_with('…'), "expected ellipsis on long name: {shortened}");
        assert_eq!(shortened.chars().count(), MAX_PEER_FLAG_CHARS + 1);
    }

    #[test]
    fn clamped_peer_pos_clamps_offset_to_valid_utf8_boundary() {
        let doc = wordcraft_doc::Document::from_text("héllo world");
        let exact = clamped_peer_pos(&doc, 0, 3).expect("valid paragraph");
        assert_eq!(exact.off, 3);
        // Byte 2 falls in the middle of 'é' (bytes 1..3), so clamping must back up to byte 1.
        let mid_utf8 = clamped_peer_pos(&doc, 0, 2).expect("mid-utf8 clamps cleanly");
        assert_eq!(mid_utf8.off, 1);
        let past_end = clamped_peer_pos(&doc, 0, 999).expect("past-end clamps to len");
        assert_eq!(past_end.off, "héllo world".len());
        assert!(clamped_peer_pos(&doc, 5, 0).is_none(), "missing paragraph returns None");
    }

    #[test]
    fn peer_flag_rect_places_above_caret_flips_at_top_and_clamps_right_edge() {
        let page = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 600.0));
        // Normal line: flag sits directly above the caret.
        let mid_bar = [pos2(180.5, 200.0), pos2(180.5, 218.0)];
        let mid = peer_flag_rect(mid_bar, page, 60.0, 16.0);
        assert_eq!(mid.min, pos2(180.5, 184.0));
        assert_eq!(mid.max.y, 200.0);

        // Near top edge of page: flag flips below the caret so it stays inside the page.
        let top_bar = [pos2(180.5, 56.0), pos2(180.5, 74.0)];
        let top = peer_flag_rect(top_bar, page, 60.0, 16.0);
        assert_eq!(top.min.y, 75.0);

        // Near right margin: flag clamps horizontally within page bounds.
        let right_bar = [pos2(490.5, 200.0), pos2(490.5, 218.0)];
        let right = peer_flag_rect(right_bar, page, 60.0, 16.0);
        assert_eq!(right.max.x, 498.0);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn remote_carets_projects_active_lan_peer_onto_page_and_excludes_self() {
        use super::{PlacedPage, WordApp, remote_carets};
        use serde_json::json;
        use std::thread;
        use std::time::Duration;
        use wordcraft_engine::Session;

        let mut host = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Hello Folio co-authors!")), crate::Services::default());
        let hosted = host.session.run("collab.host", &json!({"author": "Alice", "bind": "127.0.0.1:0"})).expect("host starts");
        let url = hosted["url"].as_str().expect("ws url").to_string();

        let mut client = WordApp::new(Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        client.session.run("collab.join", &json!({"url": url, "author": "Bob"})).expect("client joins");

        // Poll until the host has observed Bob's Hello presence frame.
        for _ in 0..40 {
            let _ = host.session.run("collab.sync", &json!({}));
            let _ = client.session.run("collab.sync", &json!({}));
            if host.session.collab.peer_count() >= 2 {
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }

        let layout = host.session.layout();
        let page = layout.pages.first().expect("at least one page");
        let page_rect = Rect::from_min_size(pos2(40.0, 20.0), vec2(page.w, page.h));
        let placed = [PlacedPage::new(0, page_rect, 1.0, (0.0, page.h))];

        let marks = remote_carets(&host, &layout, &placed);
        assert_eq!(marks.len(), 1, "expected exactly 1 remote peer caret (Bob), excluding local host (Alice)");
        assert_eq!(marks[0].author, "Bob");
        assert!(page_rect.contains(marks[0].bar[0]), "remote caret top {:?} lies inside page {page_rect:?}", marks[0].bar[0]);
        assert!(marks[0].bar[1].y > marks[0].bar[0].y, "remote caret bar has positive height");

        let _ = client.session.run("collab.leave", &json!({}));
        let _ = host.session.run("collab.leave", &json!({}));
        assert!(remote_carets(&host, &layout, &placed).is_empty(), "leaving clears remote carets");
    }
}
