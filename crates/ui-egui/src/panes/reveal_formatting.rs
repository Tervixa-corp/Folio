//! Reveal Formatting Pane (Style Inspector › Reveal Formatting): displays complete resolved
//! Font, Paragraph, Section, and Table formatting at the caret, with clickable links to each
//! dialog and a "Compare to another selection" diff mode.

use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Props, Show, ShowContainer};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::runtime::memory::Remember as _;
use craft::ui::sections::GroupBox;
use craft::ui::style::TypeRole;
use egui::Ui;
use serde_json::{Value, json};

use super::WordApp;

/// Captured snapshot of formatting lines for "Compare to another selection".
#[derive(Clone, Default)]
struct RevealState {
    comparing: bool,
    baseline: Vec<(String, String)>,
}

/// Draws the Reveal Formatting task pane body.
pub(super) fn reveal_formatting(app: &mut WordApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let inspected = wordcraft_engine::cmd::inspector::inspect(&app.session);
    let fmt = wordcraft_engine::cmd::format::state(&app.session);
    let sect = wordcraft_engine::cmd::page::sect(&app.session);
    let font_lines = collect_font_lines(&fmt, &inspected);
    let para_lines = collect_para_lines(&inspected);
    let sect_lines = collect_section_lines(&sect);
    let table_lines = collect_table_lines(app);
    let current_all = flatten_snapshot(&font_lines, &para_lines, &sect_lines);

    let mut open_dialog: Option<&'static str> = None;

    Stack::new().fill_width().show(ui, |ui, cx| {
        let st = &mut cx.keep::<RevealState>();
        let was = st.comparing;
        Checkbox::new(Bind::bound(&mut st.comparing))
            .label(tl!("Compare to another selection").to_owned())
            .show(ui);
        if st.comparing && !was {
            st.baseline = current_all.clone();
        } else if !st.comparing {
            st.baseline.clear();
        }

        if st.comparing {
            show_comparison(ui, &st.baseline, &current_all);
        }

        section_card(ui, tl!("Font"), &font_lines, tl!("Font…"), || open_dialog = Some("font"));
        section_card(ui, tl!("Paragraph"), &para_lines, tl!("Paragraph…"), || open_dialog = Some("paragraph"));
        section_card(ui, tl!("Section"), &sect_lines, tl!("Page Setup…"), || open_dialog = Some("pageSetup"));
        if !table_lines.is_empty() {
            section_card(ui, tl!("Table"), &table_lines, tl!("Table Properties…"), || open_dialog = Some("tableProperties"));
        }
    });

    if let Some(name) = open_dialog {
        let _ = app.run("ui.dialog", json!({"name": name}));
        app.canvas.focus_page(&ctx);
    }
}

fn section_card(ui: &mut Ui, title: &str, lines: &[(String, String)], btn_label: &str, mut on_click: impl FnMut()) {
    GroupBox::new(title.to_owned(), None).show(ui, |ui, _| {
        for (k, v) in lines {
            Text::new(format!("{k}: {v}")).role(TypeRole::Caption).show(ui);
        }
        Row::new().wrap(true).show(ui, |ui, _| {
            if Button::new(btn_label.to_owned()).show(ui).clicked() {
                on_click();
            }
        });
    });
}

fn show_comparison(ui: &mut Ui, baseline: &[(String, String)], current: &[(String, String)]) {
    let diffs: Vec<String> = baseline
        .iter()
        .zip(current.iter())
        .filter(|(a, b)| a.1 != b.1)
        .map(|((k, old), (_, new))| format!("{k}: {old} → {new}"))
        .collect();
    GroupBox::new(tl!("Formatting Differences").to_owned(), None).show(ui, |ui, _| {
        if diffs.is_empty() {
            Text::new(tl!("Move the caret to another selection to see formatting differences.").to_owned())
                .role(TypeRole::Caption)
                .shade(Shade::Muted)
                .show(ui);
        } else {
            for line in &diffs {
                Text::new(line.clone()).role(TypeRole::Caption).show(ui);
            }
        }
    });
}

fn collect_font_lines(fmt: &Value, inspected: &Value) -> Vec<(String, String)> {
    let font = fmt.get("font").and_then(Value::as_str).unwrap_or("Calibri");
    let size = fmt.get("size").and_then(Value::as_f64).unwrap_or(11.0);
    let mut flags: Vec<&str> = Vec::new();
    for (key, label) in [("bold", "Bold"), ("italic", "Italic"), ("underline", "Underline"), ("strike", "Strikethrough")] {
        if fmt.get(key).and_then(Value::as_bool).unwrap_or(false) {
            flags.push(tl!(label));
        }
    }
    let style = inspected
        .get("character")
        .and_then(|c| c.get("styleName"))
        .and_then(Value::as_str)
        .unwrap_or(tl!("Default Paragraph Font"));
    let color = fmt.get("color").and_then(Value::as_str).map(|c| format!("#{c}")).unwrap_or_else(|| tl!("Automatic").to_owned());
    let mut out = vec![
        (tl!("Font").to_owned(), format!("{font}, {size:.1} pt")),
        (tl!("Color").to_owned(), color),
        (tl!("Character style").to_owned(), style.to_owned()),
    ];
    if !flags.is_empty() {
        out.push((tl!("Effects").to_owned(), flags.join(", ")));
    }
    out
}

fn collect_para_lines(inspected: &Value) -> Vec<(String, String)> {
    let style = inspected
        .get("paragraph")
        .and_then(|p| p.get("styleName"))
        .and_then(Value::as_str)
        .unwrap_or("Normal");
    let mut out = vec![(tl!("Style").to_owned(), style.to_owned())];
    if let Some(list) = inspected.get("paragraph").and_then(|p| p.get("direct")).and_then(Value::as_array) {
        let items = super::inspector::describe_props(list);
        if !items.is_empty() {
            out.push((tl!("Direct").to_owned(), items.join("; ")));
        }
    }
    out
}

fn collect_section_lines(sect: &wordcraft_doc::SectionProps) -> Vec<(String, String)> {
    let orient = if sect.landscape { tl!("Landscape") } else { tl!("Portrait") };
    vec![
        (tl!("Page").to_owned(), format!("{:.0} × {:.0} pt ({orient})", sect.page_w, sect.page_h)),
        (
            tl!("Margins").to_owned(),
            format!("T {:.0} · B {:.0} · L {:.0} · R {:.0} pt", sect.margin_top, sect.margin_bottom, sect.margin_left, sect.margin_right),
        ),
        (tl!("Header / Footer").to_owned(), format!("{:.0} pt / {:.0} pt", sect.header, sect.footer)),
        (tl!("Columns").to_owned(), sect.columns.count.max(1).to_string()),
    ]
}

fn collect_table_lines(app: &WordApp) -> Vec<(String, String)> {
    let Some((tp, r, c)) = app.session.sel.focus.path.cell() else { return Vec::new() };
    let Some(t) = app.session.doc.table(app.session.sel.focus.story, &tp) else { return Vec::new() };
    let cols = t.rows.get(r).map_or(0, |row| row.cells.len());
    vec![
        (tl!("Size").to_owned(), format!("{} × {}", t.rows.len(), cols)),
        (tl!("Cell").to_owned(), format!("Row {}, Col {}", r + 1, c + 1)),
        (tl!("Direction").to_owned(), if t.props.bidi_visual { tl!("Right-to-Left").to_owned() } else { tl!("Left-to-Right").to_owned() }),
    ]
}

fn flatten_snapshot(a: &[(String, String)], b: &[(String, String)], c: &[(String, String)]) -> Vec<(String, String)> {
    a.iter().chain(b.iter()).chain(c.iter()).cloned().collect()
}
