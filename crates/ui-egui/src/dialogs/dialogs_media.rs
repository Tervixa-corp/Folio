//! Insert › Illustrations (Online Pictures, 3D Models), Insert › Media (Online Video),
//! and Insert › Add-ins (Get Add-ins) dialogs.

use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Show as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, StackDialog, dialog_id};
use craft::ui::display::{Divider, Shade, Text};
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::number::NumberField;
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::style::TypeRole;
use craft::ui::text::TextField;
use egui::{Context, Ui};
use serde_json::{Value, json};
use wordcraft_engine::cmd::insert::media::{ADDINS, MODELS_3D, STOCK_PICTURES};

use super::host::{DialogHooks, Settle, open_with};
use crate::WordApp;

/// Opens `"onlinePicture"`, `"model3d"`, `"onlineVideo"`, or `"addins"`.
pub(crate) fn open(app: &mut WordApp, name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    match name {
        "onlinePicture" => {
            let preset_idx = params
                .get("id")
                .and_then(Value::as_str)
                .and_then(|id| STOCK_PICTURES.iter().position(|p| p.id.eq_ignore_ascii_case(id)))
                .unwrap_or(0);
            let url = params.get("url").and_then(Value::as_str).unwrap_or("").to_owned();
            let alt = params.get("alt").and_then(Value::as_str).unwrap_or("").to_owned();
            let width = params.get("width").and_then(Value::as_f64).unwrap_or(240.0);
            let dialog = OnlinePictureDialog { state: OnlinePictureState { preset_idx, url, alt, width } };
            Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_online_picture }))
        }
        "model3d" => {
            let preset_idx = params
                .get("model")
                .or_else(|| params.get("id"))
                .and_then(Value::as_str)
                .and_then(|id| MODELS_3D.iter().position(|m| m.id.eq_ignore_ascii_case(id)))
                .unwrap_or(0);
            let path = params.get("path").and_then(Value::as_str).unwrap_or("").to_owned();
            let yaw = params.get("yaw").and_then(Value::as_f64).unwrap_or(32.0);
            let pitch = params.get("pitch").and_then(Value::as_f64).unwrap_or(24.0);
            let color = params.get("color").and_then(Value::as_str).unwrap_or("1F75CB").to_owned();
            let dialog = Model3dDialog { state: Model3dState { preset_idx, path, yaw, pitch, color } };
            Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_model_3d }))
        }
        "onlineVideo" => {
            let url = params.get("url").and_then(Value::as_str).unwrap_or("").to_owned();
            let title = params.get("title").and_then(Value::as_str).unwrap_or("").to_owned();
            let width = params.get("width").and_then(Value::as_f64).unwrap_or(320.0);
            let dialog = OnlineVideoDialog { state: OnlineVideoState { url, title, width } };
            Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_online_video }))
        }
        "addins" => {
            let enabled: Vec<bool> = ADDINS.iter().map(|a| !app.session.disabled_addins.contains(a.id)).collect();
            let dialog = AddinsDialog { state: AddinsState { enabled } };
            Some(open_with(app, parent, dialog, DialogHooks { prepare: None, settle: settle_addins }))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 1. Online Pictures / Stock Illustrations Dialog
// ---------------------------------------------------------------------------

fn settle_online_picture(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<OnlinePictureDialog>(id) {
        Some(DialogResult::Ok(params)) => {
            let _ = app.run("insert.onlinePicture", params);
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct OnlinePictureState {
    preset_idx: usize,
    url: String,
    alt: String,
    width: f64,
}

impl Default for OnlinePictureState {
    fn default() -> Self {
        Self { preset_idx: 0, url: String::new(), alt: String::new(), width: 240.0 }
    }
}

impl OnlinePictureState {
    fn to_params(&self) -> Value {
        let id = STOCK_PICTURES.get(self.preset_idx).map_or("landscape", |p| p.id);
        let mut obj = json!({"id": id, "width": self.width});
        if !self.url.trim().is_empty() {
            obj["url"] = json!(self.url.trim());
        }
        if !self.alt.trim().is_empty() {
            obj["alt"] = json!(self.alt.trim());
        }
        obj
    }
}

pub(crate) struct OnlinePictureDialog {
    state: OnlinePictureState,
}

impl StackDialog for OnlinePictureDialog {
    type Result = Value;

    fn id(&self) -> DialogId {
        dialog_id("onlinePicture")
    }

    fn key(&self) -> Option<&str> {
        Some("onlinePicture")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Value> {
        Some(self.state.to_params())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Value>> {
        let out = FormDialog::new(Label::from(tl!("Online Pictures").to_string()), Bind::bound(&mut self.state))
            .ok_label(Label::from(tl!("Insert").to_string()))
            .show(ui, |ui, _, state| {
                let entries: Vec<Entry<usize>> = STOCK_PICTURES
                    .iter()
                    .enumerate()
                    .map(|(i, p)| Entry::new(i, format!("{} ({})", tl!(p.title), tl!(p.category))))
                    .collect();
                let pick_label = Label::from(tl!("Illustration:").to_string());
                let picked = Field::new(pick_label.clone())
                    .show(ui, |ui, _| Select::new(pick_label.clone(), Bind::given(state.preset_idx), &entries).show(ui).value().copied())
                    .inner
                    .flatten();
                if let Some(i) = picked {
                    state.preset_idx = i.min(STOCK_PICTURES.len().saturating_sub(1));
                }
                if let Some(desc) = STOCK_PICTURES.get(state.preset_idx).map(|p| p.description) {
                    Text::new(tl!(desc).to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                }

                let mut width = Some(state.width);
                let width_label = Label::from(tl!("Width (pt):").to_string());
                Field::new(width_label.clone()).show(ui, |ui, _| {
                    NumberField::new(width_label.clone(), Bind::bound(&mut width)).range(48.0..=468.0).step(12.0).show(ui);
                });
                state.width = width.unwrap_or(state.width);

                let url_label = Label::from(tl!("Link URL (optional):").to_string());
                Field::new(url_label.clone()).show(ui, |ui, _| {
                    TextField::new(url_label.clone(), Bind::bound(&mut state.url)).show(ui);
                });

                let alt_label = Label::from(tl!("Alt text:").to_string());
                Field::new(alt_label.clone()).show(ui, |ui, _| {
                    TextField::new(alt_label.clone(), Bind::bound(&mut state.alt)).show(ui);
                });

                let trimmed_url = state.url.trim();
                trimmed_url.is_empty() || trimmed_url.starts_with("https://") || trimmed_url.starts_with("http://")
            });
        match (out.accepted, out.closed) {
            (Some(s), _) => Some(DialogResult::Ok(s.to_params())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 2. 3D Models Dialog
// ---------------------------------------------------------------------------

fn settle_model_3d(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<Model3dDialog>(id) {
        Some(DialogResult::Ok(params)) => {
            let _ = app.run("insert.model3d", params);
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Model3dState {
    preset_idx: usize,
    path: String,
    yaw: f64,
    pitch: f64,
    color: String,
}

impl Default for Model3dState {
    fn default() -> Self {
        Self { preset_idx: 0, path: String::new(), yaw: 32.0, pitch: 24.0, color: "1F75CB".to_owned() }
    }
}

impl Model3dState {
    fn to_params(&self) -> Value {
        let model = MODELS_3D.get(self.preset_idx).map_or("cube", |m| m.id);
        let mut obj = json!({
            "model": model,
            "yaw": self.yaw,
            "pitch": self.pitch,
            "color": self.color.trim(),
        });
        if !self.path.trim().is_empty() {
            obj["path"] = json!(self.path.trim());
        }
        obj
    }
}

pub(crate) struct Model3dDialog {
    state: Model3dState,
}

impl StackDialog for Model3dDialog {
    type Result = Value;

    fn id(&self) -> DialogId {
        dialog_id("model3d")
    }

    fn key(&self) -> Option<&str> {
        Some("model3d")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Value> {
        Some(self.state.to_params())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Value>> {
        let out = FormDialog::new(Label::from(tl!("3D Models").to_string()), Bind::bound(&mut self.state))
            .ok_label(Label::from(tl!("Insert").to_string()))
            .show(ui, |ui, _, state| {
                let entries: Vec<Entry<usize>> = MODELS_3D.iter().enumerate().map(|(i, m)| Entry::new(i, tl!(m.title).to_string())).collect();
                let model_label = Label::from(tl!("Built-in model:").to_string());
                let picked = Field::new(model_label.clone())
                    .show(ui, |ui, _| Select::new(model_label.clone(), Bind::given(state.preset_idx), &entries).show(ui).value().copied())
                    .inner
                    .flatten();
                if let Some(i) = picked {
                    state.preset_idx = i.min(MODELS_3D.len().saturating_sub(1));
                }
                if let Some(desc) = MODELS_3D.get(state.preset_idx).map(|m| m.description) {
                    Text::new(tl!(desc).to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                }

                let path_label = Label::from(tl!("Wavefront .obj path (optional):").to_string());
                Field::new(path_label.clone()).show(ui, |ui, _| {
                    TextField::new(path_label.clone(), Bind::bound(&mut state.path)).show(ui);
                });

                let (mut yaw, mut pitch) = (Some(state.yaw), Some(state.pitch));
                let angles_label = Label::from(tl!("Rotation (°):").to_string());
                Field::new(angles_label).show(ui, |ui, _| {
                    Row::new().gap(Gap::Inline).show(ui, |ui, _| {
                        Text::new(tl!("Yaw:").to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                        NumberField::new(Label::from(tl!("Yaw").to_string()), Bind::bound(&mut yaw))
                            .range(-180.0..=180.0)
                            .step(5.0)
                            .id_salt("model3dYaw")
                            .show(ui);
                        Text::new(tl!("Pitch:").to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                        NumberField::new(Label::from(tl!("Pitch").to_string()), Bind::bound(&mut pitch))
                            .range(-90.0..=90.0)
                            .step(5.0)
                            .id_salt("model3dPitch")
                            .show(ui);
                    });
                });
                state.yaw = yaw.unwrap_or(state.yaw);
                state.pitch = pitch.unwrap_or(state.pitch);

                let color_label = Label::from(tl!("Accent color (hex):").to_string());
                Field::new(color_label.clone()).show(ui, |ui, _| {
                    TextField::new(color_label.clone(), Bind::bound(&mut state.color)).show(ui);
                });
                true
            });
        match (out.accepted, out.closed) {
            (Some(s), _) => Some(DialogResult::Ok(s.to_params())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Online Video Dialog
// ---------------------------------------------------------------------------

fn settle_online_video(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<OnlineVideoDialog>(id) {
        Some(DialogResult::Ok(params)) => {
            let _ = app.run("insert.video", params);
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, PartialEq)]
struct OnlineVideoState {
    url: String,
    title: String,
    width: f64,
}

impl Default for OnlineVideoState {
    fn default() -> Self {
        Self { url: String::new(), title: String::new(), width: 320.0 }
    }
}

impl OnlineVideoState {
    fn is_valid(&self) -> bool {
        let u = self.url.trim();
        u.starts_with("https://") || u.starts_with("http://")
    }

    fn to_params(&self) -> Value {
        let mut obj = json!({"url": self.url.trim(), "width": self.width});
        if !self.title.trim().is_empty() {
            obj["title"] = json!(self.title.trim());
        }
        obj
    }
}

pub(crate) struct OnlineVideoDialog {
    state: OnlineVideoState,
}

impl StackDialog for OnlineVideoDialog {
    type Result = Value;

    fn id(&self) -> DialogId {
        dialog_id("onlineVideo")
    }

    fn key(&self) -> Option<&str> {
        Some("onlineVideo")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Value> {
        self.state.is_valid().then(|| self.state.to_params())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Value>> {
        let out = FormDialog::new(Label::from(tl!("Online Video").to_string()), Bind::bound(&mut self.state))
            .ok_label(Label::from(tl!("Insert").to_string()))
            .show(ui, |ui, _, state| {
                Text::new(tl!("Paste the web address for a YouTube, Vimeo, Loom, or other online video.").to_string())
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);

                let url_label = Label::from(tl!("Video URL:").to_string());
                Field::new(url_label.clone()).show(ui, |ui, _| {
                    TextField::new(url_label.clone(), Bind::bound(&mut state.url)).show(ui);
                });

                let title_label = Label::from(tl!("Title (optional):").to_string());
                Field::new(title_label.clone()).show(ui, |ui, _| {
                    TextField::new(title_label.clone(), Bind::bound(&mut state.title)).show(ui);
                });

                let mut width = Some(state.width);
                let width_label = Label::from(tl!("Card width (pt):").to_string());
                Field::new(width_label.clone()).show(ui, |ui, _| {
                    NumberField::new(width_label.clone(), Bind::bound(&mut width)).range(120.0..=468.0).step(12.0).show(ui);
                });
                state.width = width.unwrap_or(state.width);

                state.is_valid()
            });
        match (out.accepted, out.closed) {
            (Some(s), _) => Some(DialogResult::Ok(s.to_params())),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Folio Add-ins & Integrations Dialog
// ---------------------------------------------------------------------------

fn settle_addins(app: &mut WordApp, _: &Context, id: DialogId) -> Settle {
    match app.dialog_host.take_by_id::<AddinsDialog>(id) {
        Some(DialogResult::Ok(enabled)) => {
            for (idx, info) in ADDINS.iter().enumerate() {
                if let Some(&want) = enabled.get(idx) {
                    let action = if want { "enable" } else { "disable" };
                    let _ = app.run("addins.get", json!({"action": action, "id": info.id}));
                }
            }
            Settle::Done
        }
        Some(_) => Settle::Done,
        None => Settle::Keep,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct AddinsState {
    enabled: Vec<bool>,
}

pub(crate) struct AddinsDialog {
    state: AddinsState,
}

impl StackDialog for AddinsDialog {
    type Result = Vec<bool>;

    fn id(&self) -> DialogId {
        dialog_id("addins")
    }

    fn key(&self) -> Option<&str> {
        Some("addins")
    }

    fn confirm(&mut self, _ctx: &Context) -> Option<Vec<bool>> {
        Some(self.state.enabled.clone())
    }

    fn show(&mut self, ui: &mut Ui, _stack: &DialogStack) -> Option<DialogResult<Vec<bool>>> {
        let out = FormDialog::new(Label::from(tl!("Folio Add-ins").to_string()), Bind::bound(&mut self.state))
            .ok_label(Label::from(tl!("Apply").to_string()))
            .show(ui, |ui, _, state| {
                Text::new(tl!("Manage built-in Folio integrations and offline document extensions.").to_string())
                    .role(TypeRole::Caption)
                    .shade(Shade::Muted)
                    .show(ui);
                Divider::horizontal().show(ui);
                Stack::new().fill_width().show(ui, |ui, _| {
                    for (idx, info) in ADDINS.iter().enumerate() {
                        if let Some(flag) = state.enabled.get_mut(idx) {
                            Checkbox::new(Bind::bound(flag))
                                .label(Label::from(format!("{} — {}", tl!(info.name), tl!(info.category))))
                                .id_salt(info.id)
                                .show(ui);
                            Text::new(tl!(info.description).to_string()).role(TypeRole::Caption).shade(Shade::Muted).show(ui);
                        }
                    }
                });
                true
            });
        match (out.accepted, out.closed) {
            (Some(s), _) => Some(DialogResult::Ok(s.enabled)),
            (None, Some(_)) => Some(DialogResult::Cancel),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;
    use wordcraft_engine::Session;

    use crate::{Services, WordApp};

    fn confirm_dialog(name: &str, params: serde_json::Value) -> WordApp {
        let mut app = WordApp::new(Session::new(Document::new()), Services::default());
        let id = crate::dialogs::open(&mut app, name, &params).unwrap_or_else(|| panic!("{name} dialog should open"));
        let mut h = crate::test_harness::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(3);
        let ctx = h.ctx.clone();
        h.state_mut().dialog_host.confirm_by_id(&ctx, id);
        h.run_steps(3);
        let mut out = WordApp::new(Session::new(Document::new()), Services::default());
        std::mem::swap(&mut out, h.state_mut());
        out
    }

    #[test]
    fn media_dialogs_insert_online_picture_3d_model_video_and_update_addins() {
        let pic_app = confirm_dialog("onlinePicture", json!({"id": "diagram"}));
        assert_eq!(pic_app.session.doc.media.len(), 1);

        let m3d_app = confirm_dialog("model3d", json!({"model": "octahedron"}));
        assert_eq!(m3d_app.session.doc.media.len(), 1);

        let vid_app = confirm_dialog("onlineVideo", json!({"url": "https://vimeo.com/12345", "title": "Launch"}));
        assert_eq!(vid_app.session.doc.media.len(), 1);

        let addins_app = confirm_dialog("addins", json!({}));
        assert!(addins_app.session.disabled_addins.is_empty());
    }
}
