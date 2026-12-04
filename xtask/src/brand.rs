//! `cargo xtask brand`: regenerate Folio's brand assets from scratch, in pure Rust.
//!
//! The Folio mark — a folded "F" page over an angled sheet, on a cobalt-to-indigo gradient
//! tile — was designed by Tervixa Forge. It is not stored as opaque artwork: this module is
//! the source of truth. It describes the drawing as data (gradient stops, path geometry) and
//! emits the SVG files the packages ship:
//!
//! - `assets/brand/folio-logo.svg` — the wordmark (mark + "Folio" + "BY TERVIXA FORGE · TERVIXA CORP")
//! - `assets/app-icon/folio.svg` — the full app icon (with the soft drop shadow)
//! - `assets/app-icon/hicolor/scalable/apps/in.tervixa.folio.svg` — the flat variant for
//!   freedesktop icon themes (no shadow, no ribbon fold)
//!
//! The rendered PNG/ICO/ICNS files beside them are produced from `assets/app-icon/folio.svg`
//! by `packaging/icons.sh`. Run this after changing the drawing; the outputs are checked in.

use std::fmt::Write as _;
use std::path::Path;

/// One gradient: an id, a direction, and its colour stops as (offset %, colour).
struct Gradient {
    id: &'static str,
    x2: &'static str,
    y2: &'static str,
    stops: &'static [(&'static str, &'static str)],
}

/// The tile wash: deep cobalt at the top-left easing into indigo at the bottom-right.
const BG: Gradient = Gradient {
    id: "bg",
    x2: "100%",
    y2: "100%",
    stops: &[("0%", "#0E47B8"), ("52%", "#2752D8"), ("100%", "#4A34C8")],
};

/// The sheet behind the page, light cyan falling to sky blue.
const CYAN_SHEET: Gradient = Gradient { id: "cyanSheet", x2: "100%", y2: "100%", stops: &[("0%", "#9EF3FF"), ("100%", "#38BDF8")] };

/// The page itself: white settling into a pale blue-grey at its foot.
const PAPER: Gradient = Gradient { id: "paper", x2: "100%", y2: "100%", stops: &[("0%", "#FFFFFF"), ("100%", "#E7EFFC")] };

/// The ribbon fold across the page's middle bar, shaded top to bottom.
const FOLD_SHADOW: Gradient = Gradient { id: "foldShadow", x2: "0%", y2: "100%", stops: &[("0%", "#DCE7F9"), ("100%", "#FFFFFF")] };

/// The angled back sheet: a quadrilateral whose top edge tilts up to the right, its left
/// edge bowed slightly (`C`) so it reads as paper, not a slab.
const SHEET_PATH: &str = "M118 140 C114 126 124 114 138 112 L212 102 L292 404 L164 404 Z";

/// The folded page cut as an "F": down the left stem, a top bar ending in the fold diagonal
/// (92 → 152), a middle bar (184 → 244) that kicks back (`L306 296`), and the stem closing
/// at 408. The right edge bows (176/184) where the fold turns.
const PAGE_PATH: &str = "M168 92 L344 92 L404 152 L404 166 C404 176 396 184 386 184 L236 184 L236 244 L344 244 L306 296 L236 296 L236 352 L168 408 Z";

/// The ribbon fold shadow: follows the middle bar and wraps the stem.
const RIBBON_PATH: &str = "M196 384 L196 294 C196 268 214 244 242 244 L344 244 L306 296 L236 296 C220 296 208 308 208 324 L208 375 Z";

/// The folded corner: the diagonal cap at the page's top-right, cyan like the sheet below.
const FOLD_PATH: &str = "M344 92 L404 152 L356 152 C349 152 344 147 344 140 Z";

fn gradient(out: &mut String, g: &Gradient) {
    let _ = writeln!(out, "    <linearGradient id=\"{}\" x1=\"0%\" y1=\"0%\" x2=\"{}\" y2=\"{}\">", g.id, g.x2, g.y2);
    for (offset, colour) in g.stops {
        let _ = writeln!(out, "      <stop offset=\"{offset}\" stop-color=\"{colour}\"/>");
    }
    out.push_str("    </linearGradient>\n");
}

/// The mark's shared layers in paint order: tile, sheet, page, (ribbon), folded corner.
/// `full` adds the icon-only dressing (inner highlight stroke, drop shadow, ribbon fold);
/// the flat freedesktop variant and the logo draw without it.
fn mark_layers(full: bool, indent: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "{indent}<rect x=\"16\" y=\"16\" width=\"480\" height=\"480\" rx=\"112\" fill=\"url(#bg)\"/>");
    if full {
        let _ = writeln!(s, "{indent}<rect x=\"20\" y=\"20\" width=\"472\" height=\"472\" rx=\"108\" fill=\"none\" stroke=\"#FFFFFF\" stroke-opacity=\"0.16\" stroke-width=\"4\"/>");
        s.push('\n');
        s.push_str("  <g filter=\"url(#shadow)\">\n");
        let _ = writeln!(s, "    <!-- Back cyan angled sheet -->");
        let _ = writeln!(s, "    <path d=\"{SHEET_PATH}\" fill=\"url(#cyanSheet)\"/>");
        let _ = writeln!(s, "    <!-- Main folded white F page -->");
        let _ = writeln!(s, "    <path d=\"{PAGE_PATH}\" fill=\"url(#paper)\"/>");
        let _ = writeln!(s, "    <!-- Mid ribbon fold -->");
        let _ = writeln!(s, "    <path d=\"{RIBBON_PATH}\" fill=\"url(#foldShadow)\"/>");
        let _ = writeln!(s, "    <!-- Folded cyan top-right corner -->");
        let _ = writeln!(s, "    <path d=\"{FOLD_PATH}\" fill=\"url(#cyanSheet)\"/>");
        s.push_str("  </g>\n");
        return s;
    }
    let _ = writeln!(s, "{indent}<path d=\"{SHEET_PATH}\" fill=\"url(#cyanSheet)\"/>");
    let _ = writeln!(s, "{indent}<path d=\"{PAGE_PATH}\" fill=\"url(#paper)\"/>");
    let _ = writeln!(s, "{indent}<path d=\"{FOLD_PATH}\" fill=\"url(#cyanSheet)\"/>");
    s
}

/// The 512×512 app icon. `full` is the shipped icon; the flat variant serves icon themes.
fn icon_svg(full: bool) -> String {
    let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 512 512\" width=\"512\" height=\"512\">\n  <defs>\n");
    gradient(&mut s, &BG);
    gradient(&mut s, &CYAN_SHEET);
    gradient(&mut s, &PAPER);
    if full {
        gradient(&mut s, &FOLD_SHADOW);
        s.push_str("    <filter id=\"shadow\" x=\"-15%\" y=\"-15%\" width=\"135%\" height=\"135%\">\n");
        s.push_str("      <feDropShadow dx=\"0\" dy=\"10\" stdDeviation=\"12\" flood-color=\"#091B52\" flood-opacity=\"0.34\"/>\n");
        s.push_str("    </filter>\n");
    }
    s.push_str("  </defs>\n");
    if full {
        s.push_str("  <!-- Rounded Squircle Tile -->\n");
    }
    s.push_str(&mark_layers(full, "  "));
    s.push_str("</svg>\n");
    s
}

/// The 640×160 wordmark: the mark at quarter scale beside the Folio name and house line.
/// The logo's page is flat white (no paper gradient), matching the printed brand sheet.
fn logo_svg() -> String {
    let mut s = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 160\" width=\"640\" height=\"160\">\n  <defs>\n");
    gradient(&mut s, &BG);
    gradient(&mut s, &CYAN_SHEET);
    s.push_str("  </defs>\n");
    s.push_str("  <g transform=\"translate(16, 16) scale(0.25)\">\n");
    s.push_str("    <rect x=\"16\" y=\"16\" width=\"480\" height=\"480\" rx=\"112\" fill=\"url(#bg)\"/>\n");
    let _ = writeln!(s, "    <path d=\"{SHEET_PATH}\" fill=\"url(#cyanSheet)\"/>");
    let _ = writeln!(s, "    <path d=\"{PAGE_PATH}\" fill=\"#FFFFFF\"/>");
    let _ = writeln!(s, "    <path d=\"{FOLD_PATH}\" fill=\"url(#cyanSheet)\"/>");
    s.push_str("  </g>\n");
    s.push_str("  <text x=\"172\" y=\"92\" font-family=\"Inter, Segoe UI, system-ui, sans-serif\" font-size=\"68\" font-weight=\"700\" letter-spacing=\"-1.5\" fill=\"#18223A\">Folio</text>\n");
    s.push_str("  <text x=\"175\" y=\"124\" font-family=\"Inter, Segoe UI, system-ui, sans-serif\" font-size=\"18\" font-weight=\"500\" letter-spacing=\"1.8\" fill=\"#5D6B8A\">BY TERVIXA FORGE  ·  TERVIXA CORP</text>\n");
    s.push_str("</svg>\n");
    s
}

/// Write the three brand SVGs under `root`; returns the paths written.
pub fn run(root: &Path) -> Result<(), String> {
    let files: [(&str, String); 3] = [
        ("assets/brand/folio-logo.svg", logo_svg()),
        ("assets/app-icon/folio.svg", icon_svg(true)),
        ("assets/app-icon/hicolor/scalable/apps/in.tervixa.folio.svg", icon_svg(false)),
    ];
    for (rel, svg) in &files {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, svg).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("brand: wrote {rel}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_assets_are_self_contained_folio_artwork() {
        for svg in [icon_svg(true), icon_svg(false), logo_svg()] {
            assert!(svg.starts_with("<svg "), "{svg:.60}");
            assert!(svg.ends_with("</svg>\n"));
            assert!(svg.contains("url(#bg)"));
        }
        assert!(logo_svg().contains(">Folio</text>"));
        assert!(icon_svg(true).contains("feDropShadow"));
        assert!(!icon_svg(false).contains("feDropShadow"));
    }
}
