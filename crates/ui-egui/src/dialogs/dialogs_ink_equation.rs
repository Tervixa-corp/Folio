//! Insert › Symbols › Ink Equation & Equation › Tools › Ink Equation (`"inkEquation"`):
//! interactive drawing pad that converts hand-drawn ink strokes into a live UnicodeMath equation
//! preview and inserts a native Folio equation object into the document.

use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::runtime::env::Label;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::{Color32, Context, Pos2, Sense, Shape, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use wordcraft_engine::cmd::ink_math::recognise_math;

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// Opens the Ink Equation dialog (`"inkEquation"`).
pub(crate) fn open(app: &mut WordApp, name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "inkEquation" {
        return None;
    }
    let linear = params.get("linear").and_then(Value::as_str).unwrap_or("").to_owned();
    let display = params.get("display").and_then(Value::as_bool).unwrap_or(false);
    let dialog = InkEquationDialog {
        state: InkEquationState { linear, display },
        strokes: Vec::new(),
        active_stroke: Vec::new(),
    };
    Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_ink_equation }))
}

fn settle_ink_equation(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<InkEquationDialog>(id) {
        Some(DialogResult::Ok(params)) => {
            let _ = app.run("insert.inkEquation", params);
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct InkEquationState {
    linear: String,
    display: bool,
}

impl InkEquationState {
    fn to_params(&self) -> Value {
        json!({
            "linear": self.linear.trim(),
            "display": self.display,
            "edit": true,
        })
    }
}

pub(crate) struct InkEquationDialog {
    state: InkEquationState,
    strokes: Vec<Vec<[f32; 2]>>,
    active_stroke: Vec<[f32; 2]>,
}

impl StackDialog for InkEquationDialog {
    type Result = Value;

    fn id(&self) -> DialogId {
        dialog_id("inkEquation")
    }

    fn key(&self) -> Option<&str> {
        Some("inkEquation")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Value> {
        (!self.state.linear.trim().is_empty()).then(|| self.state.to_params())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Value>> {
        let Self { state, strokes, active_stroke } = self;
        let out = FormDialog::new(Label::from(tl!("Ink Equation").to_string()), Bind::bound(state))
            .ok_label(Label::from(tl!("Insert").to_string()))
            .show(ui, |ui, _, form| {
                ink_equation_body(ui, form, strokes, active_stroke);
                !form.linear.trim().is_empty()
            });
        match (out.accepted, out.closed) {
            (Some(accepted), _) => Some(DialogResult::Ok(accepted.to_params())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

fn ink_equation_body(ui: &mut Ui, state: &mut InkEquationState, strokes: &mut Vec<Vec<[f32; 2]>>, active_stroke: &mut Vec<[f32; 2]>) {
    Text::new(tl!("Write math on the pad below or edit the recognized UnicodeMath expression.").to_string())
        .role(TypeRole::Caption)
        .shade(Shade::Muted)
        .show(ui);

    let changed = draw_ink_pad(ui, strokes, active_stroke);
    if changed {
        state.linear = recognise_math(strokes).unwrap_or_default();
    }

    Row::new().gap(Gap::Inline).show(ui, |ui, _| {
        if Button::new(tl!("Undo Stroke").to_string()).enabled(!strokes.is_empty()).show(ui).clicked() {
            let _ = strokes.pop();
            state.linear = recognise_math(strokes).unwrap_or_default();
        }
        if Button::new(tl!("Clear").to_string()).enabled(!strokes.is_empty() || !state.linear.is_empty()).show(ui).clicked() {
            strokes.clear();
            active_stroke.clear();
            state.linear.clear();
        }
    });

    Divider::horizontal().show(ui);

    let eq_label = Label::from(tl!("Recognized equation:").to_string());
    Field::new(eq_label.clone()).show(ui, |ui, _| {
        TextField::new(eq_label.clone(), Bind::bound(&mut state.linear)).show(ui);
    });

    Stack::new().fill_width().show(ui, |ui, _| {
        Checkbox::new(Bind::bound(&mut state.display))
            .label(Label::from(tl!("Display equation (centered on its own line)").to_string()))
            .id_salt("inkEquationDisplay")
            .show(ui);
    });
}

fn draw_ink_pad(ui: &mut Ui, strokes: &mut Vec<Vec<[f32; 2]>>, active_stroke: &mut Vec<[f32; 2]>) -> bool {
    let desired = vec2(ui.available_width().clamp(280.0, 460.0), 164.0);
    if ui.is_sizing_pass() {
        let _ = ui.allocate_space(desired);
        return false;
    }
    let (_, rect) = ui.allocate_space(desired);
    let response = ui.interact(rect, ui.make_persistent_id("folio_ink_equation_pad"), Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    let dark = ui.visuals().dark_mode;
    let bg = if dark { Color32::from_rgb(28, 32, 38) } else { Color32::from_rgb(252, 253, 255) };
    let grid = if dark { Color32::from_rgba_unmultiplied(255, 255, 255, 18) } else { Color32::from_rgba_unmultiplied(15, 108, 189, 22) };
    let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let ink = if dark { Color32::from_rgb(122, 188, 255) } else { Color32::from_rgb(15, 108, 189) };

    painter.rect(rect, 6.0, bg, Stroke::new(1.0, border), egui::StrokeKind::Inside);

    let step = 22.0;
    let mut x = rect.min.x + step;
    while x < rect.max.x {
        painter.line_segment([pos2(x, rect.min.y + 1.0), pos2(x, rect.max.y - 1.0)], Stroke::new(1.0, grid));
        x += step;
    }
    let mut y = rect.min.y + step;
    while y < rect.max.y {
        painter.line_segment([pos2(rect.min.x + 1.0, y), pos2(rect.max.x - 1.0, y)], Stroke::new(1.0, grid));
        y += step;
    }

    let mut finished = false;
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let local = [(pos.x - rect.min.x).clamp(0.0, rect.width()), (pos.y - rect.min.y).clamp(0.0, rect.height())];
        let keep = active_stroke.last().is_none_or(|prev| (prev[0] - local[0]).hypot(prev[1] - local[1]) >= 2.0);
        if keep {
            active_stroke.push(local);
        }
    }
    if response.drag_stopped() && active_stroke.len() >= 2 {
        strokes.push(std::mem::take(active_stroke));
        finished = true;
    } else if !response.dragged() && !active_stroke.is_empty() {
        active_stroke.clear();
    }

    let stroke_style = Stroke::new(2.4, ink);
    for poly in strokes.iter().chain(std::iter::once(&*active_stroke)) {
        if poly.len() >= 2 {
            let pts: Vec<Pos2> = poly.iter().map(|p| pos2(rect.min.x + p[0], rect.min.y + p[1])).collect();
            painter.add(Shape::line(pts, stroke_style));
        }
    }

    finished
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::{Document, StoryRef, para::InlineObject};
    use wordcraft_engine::Session;

    use crate::{Services, WordApp};

    #[test]
    fn ink_equation_dialog_inserts_native_equation_on_confirm() {
        let mut app = WordApp::new(Session::new(Document::new()), Services::default());
        app.ui.language = "en".into();
        let id = crate::dialogs::open(&mut app, "inkEquation", &json!({"linear": "a^2 + b^2 = c^2"})).expect("inkEquation dialog opens");

        let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        crate::test_harness::frames(&mut h, 3);
        let ctx = h.ctx.clone();
        h.state_mut().dialog_host.confirm_by_id(&ctx, id);
        crate::test_harness::frames(&mut h, 3);

        let has_eq = h
            .state()
            .session
            .doc
            .para_paths(StoryRef::Body)
            .into_iter()
            .filter_map(|p| h.state().session.doc.para(StoryRef::Body, &p))
            .flat_map(|p| p.objects.iter())
            .any(|o| matches!(o, InlineObject::Equation { .. }));
        assert!(has_eq, "confirming Ink Equation dialog should insert a native equation");
    }
}
