//! Insert › Illustrations (Online Pictures, 3D Models, Screenshot), Insert › Media (Online Video),
//! and Insert › Add-ins (Get Add-ins): pure-Rust, zero-`unsafe` media synthesis, 3D Wavefront OBJ
//! & parametric solid rasterization, OS screen capture, hyperlinked video preview cards, and
//! built-in extension management.

use std::f32::consts::PI;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use wordcraft_doc::{Pos, para::OBJ};

use super::objects::{base64_decode, place_picture};
use crate::{CmdError, CmdResult, Session, p};

/// One curated stock illustration offered by `insert.onlinePicture`.
#[derive(Clone, Copy, Debug)]
pub struct StockPicture {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

/// Curated offline stock illustrations rendered procedurally at high DPI.
pub const STOCK_PICTURES: &[StockPicture] = &[
    StockPicture {
        id: "landscape",
        title: "Mountain Sunrise",
        category: "Nature",
        description: "Layered mountain peaks over a sunrise horizon",
    },
    StockPicture {
        id: "architecture",
        title: "Modern Skyline",
        category: "Business",
        description: "Geometric skyline towers with illuminated windows",
    },
    StockPicture {
        id: "diagram",
        title: "Process Flow",
        category: "Diagrams",
        description: "Three-stage connected workflow card",
    },
    StockPicture {
        id: "banner",
        title: "Editorial Banner",
        category: "Headers",
        description: "Wide accent gradient header ribbon",
    },
    StockPicture {
        id: "chart-card",
        title: "Analytics Snapshot",
        category: "Business",
        description: "Clean dashboard bar and trend summary card",
    },
    StockPicture {
        id: "badge",
        title: "Verified Seal",
        category: "Icons",
        description: "Circular Folio emblem badge",
    },
    StockPicture {
        id: "workspace",
        title: "Studio Desk",
        category: "Technology",
        description: "Minimal desk monitor and document layout",
    },
    StockPicture {
        id: "world-map",
        title: "Global Grid",
        category: "Business",
        description: "Latitude-longitude globe illustration",
    },
];

/// One built-in 3D solid offered by `insert.model3d`.
#[derive(Clone, Copy, Debug)]
pub struct Model3dPreset {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
}

/// Built-in 3D parametric solids rendered with directional shading and silhouette edges.
pub const MODELS_3D: &[Model3dPreset] = &[
    Model3dPreset { id: "cube", title: "Cube", description: "Six-faced isometric unit cube" },
    Model3dPreset { id: "pyramid", title: "Pyramid", description: "Square-based architectural pyramid" },
    Model3dPreset { id: "octahedron", title: "Octahedron", description: "Eight-faced faceted diamond polyhedron" },
    Model3dPreset { id: "prism", title: "Hexagonal Prism", description: "Six-sided extruded geometric column" },
    Model3dPreset { id: "cylinder", title: "Cylinder", description: "Smooth faceted cylindrical column" },
    Model3dPreset { id: "torus", title: "Torus Ring", description: "3D geometric ring surface" },
];

/// One built-in Folio add-in / integration managed by `addins.get`.
#[derive(Clone, Copy, Debug)]
pub struct AddinInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

/// Native Folio add-ins and integrations available offline without external store accounts.
pub const ADDINS: &[AddinInfo] = &[
    AddinInfo {
        id: "folio.zotero",
        name: "Zotero Citation Bridge",
        category: "References",
        description: "Insert live academic citations and bibliographies from local Zotero libraries",
    },
    AddinInfo {
        id: "folio.mcp",
        name: "MCP Automation Server",
        category: "Developer",
        description: "Expose safe document commands to local AI agents via Model Context Protocol",
    },
    AddinInfo {
        id: "folio.cli",
        name: "Folio CLI Batch Converter",
        category: "Productivity",
        description: "Convert DOCX, ODT, RTF, Markdown, HTML, and PDF from scripts and pipelines",
    },
    AddinInfo {
        id: "folio.proofing",
        name: "Multilingual Proofing Packs",
        category: "Review",
        description: "Offline spellcheck, hyphenation, and synonym dictionaries across locales",
    },
    AddinInfo {
        id: "folio.templates",
        name: "Personal Template Gallery",
        category: "Templates",
        description: "Manage reusable Folio document templates and cover styles",
    },
    AddinInfo {
        id: "folio.ink-math",
        name: "Ink Math & Voice Dictation",
        category: "Input",
        description: "Convert hand-drawn ink strokes into UnicodeMath equations and dictate text",
    },
];

// ---------------------------------------------------------------------------
// 1. Insert › Illustrations › Online Pictures (`insert.onlinePicture`)
// ---------------------------------------------------------------------------

pub(super) fn online_picture(s: &mut Session, v: &Value) -> CmdResult {
    if p::bool(v, "list") == Some(true) || (p::str(v, "query").is_some() && p::str(v, "id").is_none()) {
        let query = p::str(v, "query").unwrap_or("").trim().to_ascii_lowercase();
        let items: Vec<Value> = STOCK_PICTURES
            .iter()
            .filter(|pic| {
                query.is_empty()
                    || pic.id.contains(&query)
                    || pic.title.to_ascii_lowercase().contains(&query)
                    || pic.category.to_ascii_lowercase().contains(&query)
                    || pic.description.to_ascii_lowercase().contains(&query)
            })
            .map(|pic| json!({"id": pic.id, "title": pic.title, "category": pic.category, "description": pic.description}))
            .collect();
        return Ok(json!({"items": items}));
    }

    let id = p::str(v, "id");
    let path = p::str(v, "path");
    let data = p::str(v, "data");
    let url = p::str(v, "url").map(str::trim).filter(|u| !u.is_empty());

    if id.is_none() && path.is_none() && data.is_none() && url.is_none() {
        s.push_ui_request(json!({"open": "onlinePicture"}));
        return Ok(json!({"opened": "onlinePicture"}));
    }

    let width = p::f32(v, "width");
    let accent = parse_hex_color(p::str(v, "color")).unwrap_or([15, 108, 189]);

    let (bytes, default_alt) = if let Some(b64) = data {
        let raw = base64_decode(b64).ok_or_else(|| CmdError::Params("bad base64 data".into()))?;
        (raw, "Online Picture".to_owned())
    } else if let Some(file_path) = path {
        let raw = crate::io::read_file(file_path).map_err(CmdError::Failed)?;
        (raw, format!("Picture ({file_path})"))
    } else {
        let preset_id = id.unwrap_or("landscape");
        let preset = STOCK_PICTURES
            .iter()
            .find(|p_item| p_item.id.eq_ignore_ascii_case(preset_id))
            .ok_or_else(|| CmdError::Params(format!("unknown stock picture `{preset_id}`")))?;
        let png = render_stock_picture(preset.id, accent)?;
        let alt = match url {
            Some(u) => format!("{} ({u})", preset.title),
            None => preset.title.to_owned(),
        };
        (png, alt)
    };

    let alt = p::str(v, "alt").filter(|a| !a.is_empty()).map_or(default_alt, str::to_owned);
    let mut res = place_picture(s, bytes, width.or(Some(240.0)), &alt)?;
    if let Some(link_url) = url {
        validate_http_url(link_url)?;
        attach_link_to_previous_object(s, link_url)?;
        res["url"] = json!(link_url);
    }
    if let Some(preset_id) = id {
        res["id"] = json!(preset_id);
    }
    Ok(res)
}

// ---------------------------------------------------------------------------
// 2. Insert › Illustrations › 3D Models (`insert.model3d`)
// ---------------------------------------------------------------------------

pub(super) fn model_3d(s: &mut Session, v: &Value) -> CmdResult {
    if p::bool(v, "list") == Some(true) {
        let presets: Vec<Value> = MODELS_3D.iter().map(|m| json!({"id": m.id, "title": m.title, "description": m.description})).collect();
        return Ok(json!({"models": presets}));
    }

    let model_id = p::str(v, "model").or_else(|| p::str(v, "id"));
    let path = p::str(v, "path");
    let obj_src = p::str(v, "obj");

    if model_id.is_none() && path.is_none() && obj_src.is_none() {
        s.push_ui_request(json!({"open": "model3d"}));
        return Ok(json!({"opened": "model3d"}));
    }

    let yaw = p::f32(v, "yaw").unwrap_or(32.0).to_radians();
    let pitch = p::f32(v, "pitch").unwrap_or(24.0).to_radians();
    let accent = parse_hex_color(p::str(v, "color")).unwrap_or([31, 117, 203]);
    let width = p::f32(v, "width").or(Some(210.0));

    let (mesh, label) = if let Some(raw_obj) = obj_src {
        let mesh = parse_obj(raw_obj)?;
        (mesh, "Custom 3D Model".to_owned())
    } else if let Some(file_path) = path {
        let bytes = crate::io::read_file(file_path).map_err(CmdError::Failed)?;
        let text = String::from_utf8(bytes).map_err(|_| CmdError::Failed("3D model file must be UTF-8 Wavefront .obj text".into()))?;
        let mesh = parse_obj(&text)?;
        (mesh, format!("3D Model ({file_path})"))
    } else {
        let id = model_id.unwrap_or("cube");
        let mesh = build_primitive_mesh(id).ok_or_else(|| CmdError::Params(format!("unknown 3D model `{id}`")))?;
        let title = MODELS_3D.iter().find(|m| m.id.eq_ignore_ascii_case(id)).map_or(id, |m| m.title);
        (mesh, format!("3D Model: {title}"))
    };

    let vert_count = mesh.vertices.len();
    let face_count = mesh.faces.len();
    let png = render_mesh_png(&mesh, yaw, pitch, accent)?;
    let alt = p::str(v, "alt").filter(|a| !a.is_empty()).map_or(label, str::to_owned);
    let mut res = place_picture(s, png, width, &alt)?;
    res["vertices"] = json!(vert_count);
    res["faces"] = json!(face_count);
    Ok(res)
}

// ---------------------------------------------------------------------------
// 3. Insert › Illustrations › Screenshot (`insert.screenshot`)
// ---------------------------------------------------------------------------

pub(super) fn screenshot(s: &mut Session, v: &Value) -> CmdResult {
    let width = p::f32(v, "width");
    let alt = p::str(v, "alt").filter(|a| !a.is_empty()).unwrap_or("Screenshot");

    let bytes = if let Some(b64) = p::str(v, "data") {
        base64_decode(b64).ok_or_else(|| CmdError::Params("bad base64 screenshot data".into()))?
    } else if let Some(file_path) = p::str(v, "path") {
        crate::io::read_file(file_path).map_err(CmdError::Failed)?
    } else {
        capture_screen_png()?
    };

    let mut res = place_picture(s, bytes, width.or(Some(360.0)), alt)?;
    res["source"] = json!("screenshot");
    Ok(res)
}

#[cfg(target_os = "windows")]
fn capture_screen_png() -> Result<Vec<u8>, CmdError> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let temp = std::env::temp_dir().join(format!("folio-screenshot-{}-{stamp}.png", std::process::id()));
    let escaped = temp.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference='Stop'; \
         Add-Type -AssemblyName System.Windows.Forms,System.Drawing; \
         $bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen; \
         $bmp = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height); \
         $gfx = [System.Drawing.Graphics]::FromImage($bmp); \
         $gfx.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size); \
         $bmp.Save('{escaped}', [System.Drawing.Imaging.ImageFormat]::Png); \
         $gfx.Dispose(); $bmp.Dispose()"
    );
    let status = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|err| CmdError::Failed(format!("could not start Windows screen capture: {err}")))?;
    if !status.success() {
        let _ = std::fs::remove_file(&temp);
        return Err(CmdError::Failed("Windows screen capture failed (check display session permissions)".into()));
    }
    let bytes = std::fs::read(&temp).map_err(|err| CmdError::Failed(format!("could not read captured screenshot: {err}")))?;
    let _ = std::fs::remove_file(&temp);
    Ok(bytes)
}

#[cfg(all(not(target_os = "windows"), not(target_arch = "wasm32")))]
fn capture_screen_png() -> Result<Vec<u8>, CmdError> {
    use std::process::{Command, Stdio};

    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let temp = std::env::temp_dir().join(format!("folio-screenshot-{}-{stamp}.png", std::process::id()));
    let path_str = temp.to_string_lossy().into_owned();

    let attempts: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("screencapture", &["-x", &path_str])]
    } else {
        &[("grim", &[&path_str]), ("gnome-screenshot", &["-f", &path_str]), ("scrot", &[&path_str])]
    };

    for (bin, args) in attempts {
        if let Ok(st) = Command::new(bin).args(*args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()
            && st.success()
            && let Ok(bytes) = std::fs::read(&temp)
            && !bytes.is_empty()
        {
            let _ = std::fs::remove_file(&temp);
            return Ok(bytes);
        }
    }
    let _ = std::fs::remove_file(&temp);
    Err(CmdError::Failed("no desktop screen-capture tool was available; pass {\"path\": \"...\"} or {\"data\": \"<base64>\"}".into()))
}

#[cfg(target_arch = "wasm32")]
fn capture_screen_png() -> Result<Vec<u8>, CmdError> {
    Err(CmdError::Failed("screen capture is unavailable on web; pass {\"data\": \"<base64>\"}".into()))
}

// ---------------------------------------------------------------------------
// 4. Insert › Media › Online Video (`insert.video`)
// ---------------------------------------------------------------------------

pub(super) fn online_video(s: &mut Session, v: &Value) -> CmdResult {
    let Some(raw_url) = p::str(v, "url").map(str::trim).filter(|u| !u.is_empty()) else {
        s.push_ui_request(json!({"open": "onlineVideo"}));
        return Ok(json!({"opened": "onlineVideo"}));
    };
    validate_http_url(raw_url)?;
    let provider = video_provider(raw_url);
    let title = p::str(v, "title").map(str::trim).filter(|t| !t.is_empty()).unwrap_or(provider);
    let width = p::f32(v, "width").or(Some(320.0));
    let png = render_video_card_png(provider)?;
    let alt = format!("Online Video: {title} ({raw_url})");

    let mut res = place_picture(s, png, width, &alt)?;
    attach_link_to_previous_object(s, raw_url)?;
    res["url"] = json!(raw_url);
    res["provider"] = json!(provider);
    res["title"] = json!(title);
    Ok(res)
}

fn validate_http_url(url: &str) -> Result<(), CmdError> {
    if url.len() > 4096 {
        return Err(CmdError::Params("URL must be at most 4096 bytes".into()));
    }
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(CmdError::Params("URL must start with https:// or http://".into()));
    }
    Ok(())
}

fn video_provider(url: &str) -> &'static str {
    let lower = url.to_ascii_lowercase();
    if lower.contains("youtube.com") || lower.contains("youtu.be") {
        "YouTube"
    } else if lower.contains("vimeo.com") {
        "Vimeo"
    } else if lower.contains("loom.com") {
        "Loom"
    } else if lower.contains("microsoftstream.com") || lower.contains("sharepoint.com") {
        "Stream"
    } else {
        "Online Video"
    }
}

fn attach_link_to_previous_object(s: &mut Session, url: &str) -> Result<(), CmdError> {
    let end = s.sel.focus.clone();
    if end.off < OBJ.len_utf8() {
        return Ok(());
    }
    let start = Pos { off: end.off - OBJ.len_utf8(), ..end.clone() };
    s.doc.format_range(&start, &end, &|c| {
        c.link = Some(url.to_owned());
    })?;
    Ok(())
}

// ---------------------------------------------------------------------------
// 5. Insert › Add-ins › Get Add-ins (`addins.get`)
// ---------------------------------------------------------------------------

pub(super) fn get_addins(s: &mut Session, v: &Value) -> CmdResult {
    let action = p::str(v, "action");
    let target_id = p::str(v, "id");

    if action.is_none() && target_id.is_none() {
        s.push_ui_request(json!({"open": "addins"}));
    }

    if let Some(act) = action {
        match act {
            "list" => {}
            "enable" | "disable" | "toggle" => {
                let id = target_id.ok_or_else(|| CmdError::Params("`id` is required for enable, disable or toggle".into()))?;
                if !ADDINS.iter().any(|a| a.id == id) {
                    return Err(CmdError::Params(format!("unknown add-in `{id}`")));
                }
                match act {
                    "enable" => {
                        s.disabled_addins.remove(id);
                    }
                    "disable" => {
                        s.disabled_addins.insert(id.to_owned());
                    }
                    _ => {
                        if !s.disabled_addins.remove(id) {
                            s.disabled_addins.insert(id.to_owned());
                        }
                    }
                }
            }
            other => return Err(CmdError::Params(format!("unknown add-in action `{other}` (use list, enable, disable or toggle)"))),
        }
    }

    let items: Vec<Value> = ADDINS
        .iter()
        .map(|a| {
            json!({
                "id": a.id,
                "name": a.name,
                "category": a.category,
                "description": a.description,
                "enabled": !s.disabled_addins.contains(a.id),
            })
        })
        .collect();
    Ok(json!({"addins": items}))
}

// ---------------------------------------------------------------------------
// Pure-Rust 2D Procedural Stock Art & Video Card Rasterizers
// ---------------------------------------------------------------------------

fn encode_png(img: RgbaImage) -> Result<Vec<u8>, CmdError> {
    wordcraft_geom::picture::encode_format(&DynamicImage::ImageRgba8(img), ImageFormat::Png)
        .map_err(|err| CmdError::Failed(format!("failed to encode PNG: {err}")))
}

fn parse_hex_color(raw: Option<&str>) -> Option<[u8; 3]> {
    let hex = raw?.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(hex.get(0..2)?, 16).ok()?;
    let g = u8::from_str_radix(hex.get(2..4)?, 16).ok()?;
    let b = u8::from_str_radix(hex.get(4..6)?, 16).ok()?;
    Some([r, g, b])
}

fn put_safe(img: &mut RgbaImage, x: i32, y: i32, color: [u8; 4]) {
    if x < 0 || y < 0 {
        return;
    }
    let (ux, uy) = (x as u32, y as u32);
    if ux < img.width() && uy < img.height() {
        img.put_pixel(ux, uy, Rgba(color));
    }
}

fn fill_rect(img: &mut RgbaImage, x0: i32, y0: i32, w: i32, h: i32, color: [u8; 4]) {
    for y in y0..(y0 + h) {
        for x in x0..(x0 + w) {
            put_safe(img, x, y, color);
        }
    }
}

fn fill_circle(img: &mut RgbaImage, cx: f32, cy: f32, radius: f32, color: [u8; 4]) {
    let r2 = radius * radius;
    let x0 = (cx - radius).floor() as i32;
    let x1 = (cx + radius).ceil() as i32;
    let y0 = (cy - radius).floor() as i32;
    let y1 = (cy + radius).ceil() as i32;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= r2 {
                put_safe(img, x, y, color);
            }
        }
    }
}

fn draw_line(img: &mut RgbaImage, a: [f32; 2], b: [f32; 2], color: [u8; 4]) {
    let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().max(1.0) as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let x = (a[0] + (b[0] - a[0]) * t).round() as i32;
        let y = (a[1] + (b[1] - a[1]) * t).round() as i32;
        put_safe(img, x, y, color);
    }
}

fn fill_gradient(img: &mut RgbaImage, top: [u8; 3], bottom: [u8; 3]) {
    let h = img.height().max(1) as f32;
    for y in 0..img.height() {
        let t = y as f32 / h;
        let c = [
            lerp_u8(top[0], bottom[0], t),
            lerp_u8(top[1], bottom[1], t),
            lerp_u8(top[2], bottom[2], t),
            255,
        ];
        for x in 0..img.width() {
            img.put_pixel(x, y, Rgba(c));
        }
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round().clamp(0.0, 255.0) as u8
}

fn render_stock_picture(id: &str, accent: [u8; 3]) -> Result<Vec<u8>, CmdError> {
    let (w, h) = if id == "banner" { (480u32, 140u32) } else { (320u32, 200u32) };
    let mut img = RgbaImage::new(w, h);
    let soft = [lerp_u8(accent[0], 245, 0.82), lerp_u8(accent[1], 248, 0.82), lerp_u8(accent[2], 252, 0.82)];
    let deep = [lerp_u8(accent[0], 18, 0.65), lerp_u8(accent[1], 24, 0.65), lerp_u8(accent[2], 38, 0.65)];
    fill_gradient(&mut img, soft, [255, 255, 255]);

    match id {
        "landscape" => draw_landscape(&mut img, accent, deep),
        "architecture" => draw_skyline(&mut img, accent, deep),
        "diagram" => draw_diagram(&mut img, accent, deep),
        "banner" => fill_gradient(&mut img, deep, accent),
        "chart-card" => draw_chart_card(&mut img, accent, deep),
        "badge" => draw_badge(&mut img, accent, deep),
        "workspace" => draw_workspace(&mut img, accent, deep),
        _ => draw_world_grid(&mut img, accent, deep),
    }
    encode_png(img)
}

fn draw_landscape(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    fill_gradient(img, [250, 214, 175], [228, 240, 252]);
    fill_circle(img, 245.0, 56.0, 24.0, [255, 232, 152, 255]);
    raster_tri(img, [[0.0, 200.0], [110.0, 78.0], [235.0, 200.0]], [accent[0], accent[1], accent[2], 255]);
    raster_tri(img, [[130.0, 200.0], [235.0, 96.0], [320.0, 200.0]], [deep[0], deep[1], deep[2], 255]);
    fill_rect(img, 0, 172, 320, 28, [lerp_u8(deep[0], 255, 0.35), lerp_u8(deep[1], 255, 0.35), lerp_u8(deep[2], 255, 0.35), 255]);
}

fn draw_skyline(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    let towers = [(24, 92, 42), (76, 56, 52), (138, 36, 56), (204, 72, 48), (260, 102, 38)];
    for (idx, (x, top, width)) in towers.into_iter().enumerate() {
        let col = if idx % 2 == 0 { deep } else { accent };
        fill_rect(img, x, top, width, 200 - top, [col[0], col[1], col[2], 255]);
        let mut wy = top + 12;
        while wy < 186 {
            fill_rect(img, x + 8, wy, width - 16, 6, [238, 244, 252, 255]);
            wy += 16;
        }
    }
}

fn draw_diagram(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    let boxes = [24, 122, 220];
    for (i, x) in boxes.into_iter().enumerate() {
        let c = if i == 1 { accent } else { deep };
        fill_rect(img, x, 64, 76, 72, [c[0], c[1], c[2], 255]);
        fill_rect(img, x + 12, 86, 52, 8, [242, 246, 252, 255]);
        fill_rect(img, x + 12, 102, 38, 6, [214, 226, 244, 255]);
    }
    fill_rect(img, 100, 98, 22, 4, [accent[0], accent[1], accent[2], 255]);
    fill_rect(img, 198, 98, 22, 4, [accent[0], accent[1], accent[2], 255]);
}

fn draw_chart_card(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    fill_rect(img, 24, 22, 272, 156, [255, 255, 255, 255]);
    let heights = [48, 82, 64, 108, 92, 124];
    for (i, bh) in heights.into_iter().enumerate() {
        let x = 44 + (i as i32) * 38;
        let col = if i % 2 == 0 { accent } else { deep };
        fill_rect(img, x, 160 - bh, 24, bh, [col[0], col[1], col[2], 255]);
    }
    fill_rect(img, 36, 160, 248, 3, [180, 192, 208, 255]);
}

fn draw_badge(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    fill_circle(img, 160.0, 100.0, 68.0, [deep[0], deep[1], deep[2], 255]);
    fill_circle(img, 160.0, 100.0, 56.0, [accent[0], accent[1], accent[2], 255]);
    fill_circle(img, 160.0, 100.0, 44.0, [255, 255, 255, 255]);
    draw_line(img, [138.0, 102.0], [154.0, 118.0], [deep[0], deep[1], deep[2], 255]);
    draw_line(img, [154.0, 118.0], [184.0, 84.0], [deep[0], deep[1], deep[2], 255]);
}

fn draw_workspace(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    fill_rect(img, 62, 28, 196, 122, [deep[0], deep[1], deep[2], 255]);
    fill_rect(img, 72, 38, 176, 102, [248, 251, 255, 255]);
    fill_rect(img, 72, 38, 176, 18, [accent[0], accent[1], accent[2], 255]);
    fill_rect(img, 92, 70, 136, 8, [206, 218, 234, 255]);
    fill_rect(img, 92, 86, 110, 8, [220, 230, 242, 255]);
    fill_rect(img, 92, 102, 124, 8, [220, 230, 242, 255]);
    fill_rect(img, 144, 150, 32, 18, [deep[0], deep[1], deep[2], 255]);
    fill_rect(img, 118, 168, 84, 8, [deep[0], deep[1], deep[2], 255]);
}

fn draw_world_grid(img: &mut RgbaImage, accent: [u8; 3], deep: [u8; 3]) {
    fill_circle(img, 160.0, 100.0, 72.0, [deep[0], deep[1], deep[2], 255]);
    fill_circle(img, 160.0, 100.0, 66.0, [accent[0], accent[1], accent[2], 255]);
    for step in [-36, -12, 12, 36] {
        draw_line(img, [98.0, (100 + step) as f32], [222.0, (100 + step) as f32], [235, 244, 255, 255]);
        draw_line(img, [(160 + step) as f32, 38.0], [(160 + step) as f32, 162.0], [235, 244, 255, 255]);
    }
}

fn render_video_card_png(provider: &str) -> Result<Vec<u8>, CmdError> {
    let mut img = RgbaImage::new(384, 216);
    fill_gradient(&mut img, [22, 28, 42], [12, 16, 26]);
    let badge = match provider {
        "YouTube" => [220, 38, 38, 255],
        "Vimeo" => [26, 183, 234, 255],
        "Loom" => [98, 93, 245, 255],
        _ => [15, 108, 189, 255],
    };
    // Top-left provider strip & subtle bottom timeline bar.
    fill_rect(&mut img, 20, 18, 72, 12, badge);
    fill_rect(&mut img, 20, 192, 344, 4, [66, 76, 98, 255]);
    fill_rect(&mut img, 20, 192, 118, 4, badge);
    // Centered play circle & crisp white triangle.
    fill_circle(&mut img, 192.0, 106.0, 34.0, [255, 255, 255, 255]);
    fill_circle(&mut img, 192.0, 106.0, 30.0, badge);
    raster_tri(&mut img, [[183.0, 91.0], [183.0, 121.0], [210.0, 106.0]], [255, 255, 255, 255]);
    encode_png(img)
}

// ---------------------------------------------------------------------------
// Pure-Rust 3D Mesh Engine (OBJ Parser + Parametric Solids + Shaded Rasterizer)
// ---------------------------------------------------------------------------

struct Mesh3d {
    vertices: Vec<[f32; 3]>,
    faces: Vec<[usize; 3]>,
}

fn parse_obj(src: &str) -> Result<Mesh3d, CmdError> {
    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        match parts.next() {
            Some("v") => {
                let coords: Vec<f32> = parts.take(3).filter_map(|t| t.parse::<f32>().ok()).filter(|v| v.is_finite()).collect();
                if let [x, y, z] = coords.as_slice() {
                    vertices.push([*x, *y, *z]);
                }
            }
            Some("f") => {
                let idx: Vec<usize> = parts
                    .filter_map(|tok| tok.split('/').next()?.parse::<isize>().ok())
                    .filter_map(|raw| resolve_obj_index(raw, vertices.len()))
                    .collect();
                if idx.len() >= 3
                    && let Some(&first) = idx.first()
                {
                    for pair in idx.windows(2).skip(1) {
                        if let [b, c] = pair {
                            faces.push([first, *b, *c]);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if vertices.is_empty() || faces.is_empty() {
        return Err(CmdError::Params("OBJ model must contain at least one vertex (`v`) and face (`f`)".into()));
    }
    Ok(normalize_mesh(Mesh3d { vertices, faces }))
}

fn resolve_obj_index(raw: isize, len: usize) -> Option<usize> {
    if raw > 0 {
        let i = (raw - 1) as usize;
        (i < len).then_some(i)
    } else if raw < 0 {
        let back = raw.unsigned_abs();
        (back <= len).then(|| len - back)
    } else {
        None
    }
}

fn normalize_mesh(mut mesh: Mesh3d) -> Mesh3d {
    let (mut min_v, mut max_v) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for v in &mesh.vertices {
        min_v[0] = min_v[0].min(v[0]);
        min_v[1] = min_v[1].min(v[1]);
        min_v[2] = min_v[2].min(v[2]);
        max_v[0] = max_v[0].max(v[0]);
        max_v[1] = max_v[1].max(v[1]);
        max_v[2] = max_v[2].max(v[2]);
    }
    let center = [0.5 * (min_v[0] + max_v[0]), 0.5 * (min_v[1] + max_v[1]), 0.5 * (min_v[2] + max_v[2])];
    let scale = (max_v[0] - min_v[0]).max(max_v[1] - min_v[1]).max(max_v[2] - min_v[2]).max(0.001) * 0.5;
    for v in &mut mesh.vertices {
        v[0] = (v[0] - center[0]) / scale;
        v[1] = (v[1] - center[1]) / scale;
        v[2] = (v[2] - center[2]) / scale;
    }
    mesh
}

fn build_primitive_mesh(id: &str) -> Option<Mesh3d> {
    match id.to_ascii_lowercase().as_str() {
        "cube" => Some(Mesh3d {
            vertices: vec![
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
            faces: vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [2, 3, 7],
                [2, 7, 6],
                [1, 2, 6],
                [1, 6, 5],
                [0, 4, 7],
                [0, 7, 3],
            ],
        }),
        "pyramid" => Some(Mesh3d {
            vertices: vec![[-1.0, -0.8, -1.0], [1.0, -0.8, -1.0], [1.0, -0.8, 1.0], [-1.0, -0.8, 1.0], [0.0, 1.1, 0.0]],
            faces: vec![[0, 1, 2], [0, 2, 3], [0, 4, 1], [1, 4, 2], [2, 4, 3], [3, 4, 0]],
        }),
        "octahedron" => Some(Mesh3d {
            vertices: vec![[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]],
            faces: vec![[2, 0, 4], [2, 4, 1], [2, 1, 5], [2, 5, 0], [3, 4, 0], [3, 1, 4], [3, 5, 1], [3, 0, 5]],
        }),
        "prism" => Some(extruded_polygon_mesh(6)),
        "cylinder" => Some(extruded_polygon_mesh(16)),
        "torus" => Some(torus_mesh(16, 10)),
        _ => None,
    }
}

fn extruded_polygon_mesh(sides: usize) -> Mesh3d {
    let mut vertices = Vec::with_capacity(sides * 2 + 2);
    for i in 0..sides {
        let a = 2.0 * PI * (i as f32) / (sides as f32);
        vertices.push([a.cos(), -0.9, a.sin()]);
        vertices.push([a.cos(), 0.9, a.sin()]);
    }
    let bot_c = vertices.len();
    vertices.push([0.0, -0.9, 0.0]);
    let top_c = vertices.len();
    vertices.push([0.0, 0.9, 0.0]);

    let mut faces = Vec::with_capacity(sides * 4);
    for i in 0..sides {
        let n = (i + 1) % sides;
        let (b0, t0, b1, t1) = (i * 2, i * 2 + 1, n * 2, n * 2 + 1);
        faces.push([b0, b1, t1]);
        faces.push([b0, t1, t0]);
        faces.push([top_c, t0, t1]);
        faces.push([bot_c, b1, b0]);
    }
    Mesh3d { vertices, faces }
}

fn torus_mesh(major_steps: usize, minor_steps: usize) -> Mesh3d {
    let (r_major, r_minor) = (0.72_f32, 0.28_f32);
    let mut vertices = Vec::with_capacity(major_steps * minor_steps);
    for i in 0..major_steps {
        let u = 2.0 * PI * (i as f32) / (major_steps as f32);
        for j in 0..minor_steps {
            let v = 2.0 * PI * (j as f32) / (minor_steps as f32);
            let ring = r_major + r_minor * v.cos();
            vertices.push([ring * u.cos(), r_minor * v.sin(), ring * u.sin()]);
        }
    }
    let mut faces = Vec::with_capacity(major_steps * minor_steps * 2);
    for i in 0..major_steps {
        let ni = (i + 1) % major_steps;
        for j in 0..minor_steps {
            let nj = (j + 1) % minor_steps;
            let a = i * minor_steps + j;
            let b = ni * minor_steps + j;
            let c = ni * minor_steps + nj;
            let d = i * minor_steps + nj;
            faces.push([a, b, c]);
            faces.push([a, c, d]);
        }
    }
    Mesh3d { vertices, faces }
}

fn rotate_pt(p: [f32; 3], yaw: f32, pitch: f32) -> [f32; 3] {
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let x1 = p[0] * cy + p[2] * sy;
    let z1 = -p[0] * sy + p[2] * cy;
    let (cp, sp) = (pitch.cos(), pitch.sin());
    let y2 = p[1] * cp - z1 * sp;
    let z2 = p[1] * sp + z1 * cp;
    [x1, y2, z2]
}

fn render_mesh_png(mesh: &Mesh3d, yaw: f32, pitch: f32, accent: [u8; 3]) -> Result<Vec<u8>, CmdError> {
    const SIZE: u32 = 280;
    let mut img = RgbaImage::new(SIZE, SIZE);
    fill_gradient(&mut img, [245, 248, 252], [228, 236, 246]);

    let transformed: Vec<[f32; 3]> = mesh.vertices.iter().map(|&v| rotate_pt(v, yaw, pitch)).collect();
    let project = |v: [f32; 3]| -> [f32; 2] {
        let depth = (4.2 - v[2]).max(1.2);
        let scale = (SIZE as f32) * 1.18 / depth;
        [(SIZE as f32) * 0.5 + v[0] * scale, (SIZE as f32) * 0.5 - v[1] * scale]
    };

    let light = normalize3([0.45, 0.72, 0.65]);
    let mut tris: Vec<(f32, [[f32; 2]; 3], [u8; 4])> = Vec::with_capacity(mesh.faces.len());
    for &[ia, ib, ic] in &mesh.faces {
        let (Some(&a), Some(&b), Some(&c)) = (transformed.get(ia), transformed.get(ib), transformed.get(ic)) else {
            continue;
        };
        let n = normalize3(cross3(sub3(b, a), sub3(c, a)));
        let shade = 0.34 + 0.66 * dot3(n, light).abs();
        let col = [
            (f32::from(accent[0]) * shade).clamp(0.0, 255.0) as u8,
            (f32::from(accent[1]) * shade).clamp(0.0, 255.0) as u8,
            (f32::from(accent[2]) * shade).clamp(0.0, 255.0) as u8,
            255,
        ];
        let z_avg = (a[2] + b[2] + c[2]) / 3.0;
        tris.push((z_avg, [project(a), project(b), project(c)], col));
    }
    tris.sort_by(|a, b| a.0.total_cmp(&b.0));

    let edge_col = [lerp_u8(accent[0], 15, 0.6), lerp_u8(accent[1], 20, 0.6), lerp_u8(accent[2], 32, 0.6), 255];
    for (_, pts, col) in tris {
        raster_tri(&mut img, pts, col);
        draw_line(&mut img, pts[0], pts[1], edge_col);
        draw_line(&mut img, pts[1], pts[2], edge_col);
        draw_line(&mut img, pts[2], pts[0], edge_col);
    }
    encode_png(img)
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn edge_fn(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])
}

fn raster_tri(img: &mut RgbaImage, pts: [[f32; 2]; 3], color: [u8; 4]) {
    let [a, b, c] = pts;
    let area = edge_fn(a, b, c);
    if area.abs() < 0.01 {
        return;
    }
    let min_x = a[0].min(b[0]).min(c[0]).floor().max(0.0) as i32;
    let max_x = a[0].max(b[0]).max(c[0]).ceil().min(img.width().saturating_sub(1) as f32) as i32;
    let min_y = a[1].min(b[1]).min(c[1]).floor().max(0.0) as i32;
    let max_y = a[1].max(b[1]).max(c[1]).ceil().min(img.height().saturating_sub(1) as f32) as i32;
    let sign = area.signum();
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let w0 = edge_fn(b, c, p) * sign;
            let w1 = edge_fn(c, a, p) * sign;
            let w2 = edge_fn(a, b, p) * sign;
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                put_safe(img, x, y, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_doc::Document;

    use super::{base64_decode, encode_png};
    use crate::Session;
    use crate::cmd::insert::base64_encode;

    #[test]
    fn online_picture_lists_and_inserts_stock_illustration() {
        let mut s = Session::new(Document::new());
        let listed = s.run("insert.onlinePicture", &json!({"query": "diagram"})).unwrap();
        assert_eq!(listed["items"].as_array().unwrap().len(), 1);

        let inserted = s.run("insert.onlinePicture", &json!({"id": "landscape", "url": "https://tervixa.in"})).unwrap();
        assert!(inserted["media"].is_string());
        assert_eq!(inserted["url"], "https://tervixa.in");
        assert_eq!(s.doc.media.len(), 1);
    }

    #[test]
    fn model_3d_renders_primitives_and_parses_wavefront_obj() {
        let mut s = Session::new(Document::new());
        let cube = s.run("insert.model3d", &json!({"model": "cube", "yaw": 35.0, "pitch": 20.0})).unwrap();
        assert_eq!(cube["vertices"], 8);
        assert_eq!(cube["faces"], 12);

        let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 2 3\nf 1 2 4\nf 2 3 4\nf 3 1 4\n";
        let custom = s.run("insert.model3d", &json!({"obj": obj})).unwrap();
        assert_eq!(custom["vertices"], 4);
        assert_eq!(custom["faces"], 4);
        assert_eq!(s.doc.media.len(), 2);
    }

    #[test]
    fn screenshot_inserts_png_from_base64() {
        let mut s = Session::new(Document::new());
        let img = image::RgbaImage::from_pixel(16, 12, image::Rgba([40, 120, 210, 255]));
        let png = encode_png(img).unwrap();
        let b64 = base64_encode(&png);
        assert_eq!(base64_decode(&b64).unwrap(), png);
        let res = s.run("insert.screenshot", &json!({"data": b64})).unwrap();
        assert_eq!(res["source"], "screenshot");
        assert_eq!(s.doc.media.len(), 1);
    }

    #[test]
    fn online_video_inserts_hyperlinked_preview_card() {
        let mut s = Session::new(Document::new());
        let res = s.run("insert.video", &json!({"url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "title": "Folio Demo"})).unwrap();
        assert_eq!(res["provider"], "YouTube");
        assert_eq!(res["title"], "Folio Demo");
        assert_eq!(s.doc.media.len(), 1);
        assert!(s.run("insert.video", &json!({"url": "ftp://invalid"})).is_err());
    }

    #[test]
    fn addins_list_and_toggle_cleanly() {
        let mut s = Session::new(Document::new());
        let list = s.run("addins.get", &json!({"action": "list"})).unwrap();
        assert!(list["addins"].as_array().unwrap().len() >= 6);

        let off = s.run("addins.get", &json!({"action": "disable", "id": "folio.zotero"})).unwrap();
        let z = off["addins"].as_array().unwrap().iter().find(|a| a["id"] == "folio.zotero").unwrap();
        assert_eq!(z["enabled"], false);

        let on = s.run("addins.get", &json!({"action": "toggle", "id": "folio.zotero"})).unwrap();
        let z2 = on["addins"].as_array().unwrap().iter().find(|a| a["id"] == "folio.zotero").unwrap();
        assert_eq!(z2["enabled"], true);
    }
}
