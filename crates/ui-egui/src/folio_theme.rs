//! Folio's signature modern Fluent / WinUI-inspired design theme: generous rounded corners,
//! elevated card containers, cool alabaster light chrome, deep obsidian dark chrome, and cobalt-indigo accent.

use std::sync::{Arc, LazyLock};

use craft::theme::{AppSizes, SizeValue, ThemeDef, format};

const FOLIO_THEME_JSON: &[u8] = include_bytes!("folio_theme.json");

static FOLIO_THEME: LazyLock<Option<Arc<ThemeDef>>> = LazyLock::new(|| match format::parse(FOLIO_THEME_JSON) {
    Ok(file) => Some(Arc::new(file.theme)),
    Err(errors) => {
        for err in &errors.0 {
            log::error!("folio_theme.json: {err}");
        }
        None
    }
});

/// Folio's embedded Fluent/WinUI-inspired modern theme (`tervixa.folio`).
pub fn modern_theme() -> Option<Arc<ThemeDef>> {
    FOLIO_THEME.clone()
}

/// Folio's modern size, typography, and corner-radius overrides over the base size set: crisp
/// rounded-square controls, elevated cards, legible desktop typography, and comfortable breathing
/// room across the top bar, ribbon, settings, dialogs, and backstage pages.
pub fn app_sizes() -> Arc<AppSizes> {
    let entries = |items: &[(&str, f32)]| {
        items.iter().map(|&(path, value)| (path.to_owned(), SizeValue::Number(value))).collect()
    };
    let all = entries(&[
        // Crisp Fluent corner radii: rounded squares on inputs/checkboxes (never circles),
        // sleek buttons, and softly elevated cards/windows.
        ("radius.button", 7.0),
        ("radius.control", 4.5),
        ("radius.surface", 10.0),
        ("radius.panel", 10.0),
        ("radius.window", 12.0),
        // Elevated, comfortable desktop typography scale across the entire UI.
        ("typography.caption.size", 11.5),
        ("typography.caption.line_height", 15.0),
        ("typography.label.size", 12.5),
        ("typography.label.line_height", 17.5),
        ("typography.mono.size", 12.5),
        ("typography.mono.line_height", 17.5),
        ("typography.body.size", 13.5),
        ("typography.body.line_height", 19.5),
        ("typography.body_strong.size", 13.5),
        ("typography.body_strong.line_height", 19.5),
        ("typography.title.size", 15.5),
        ("typography.title.line_height", 22.0),
        ("typography.body_large.size", 16.0),
        ("typography.body_large.line_height", 22.0),
        ("typography.heading.size", 19.0),
        ("typography.heading.line_height", 26.0),
        ("typography.display.size", 30.0),
        ("typography.display.line_height", 38.0),
    ]);
    // Generous, comfortable spacing and control sizing for the default productivity mode:
    // icons and ribbon groups have real breathing room, settings cards feel airy, and
    // template cards display full names without truncation, while keeping bar controls
    // compact enough to fit narrow windows without overlap.
    let compact = entries(&[
        ("size.bar.title", 38.0),
        ("size.bar.tab", 32.0),
        ("size.bar.status", 28.0),
        ("size.button", 26.0),
        ("size.control.md", 26.0),
        ("size.control.sm", 20.0),
        ("size.dialog.button_height", 27.0),
        ("size.icon.sm", 13.0),
        ("size.icon.md", 16.0),
        ("size.icon.lg", 22.0),
        ("size.icon.glyph_sm", 11.0),
        ("size.icon.glyph_md", 14.0),
        ("size.length.field.md", 220.0),
        ("size.length.number.md", 76.0),
        ("size.page.action", 30.0),
        ("size.page.button", 28.0),
        ("size.page.gap.heading", 10.0),
        ("size.page.gap.lead", 16.0),
        ("size.page.gap.section", 18.0),
        ("size.panel_header", 34.0),
        ("size.rail.width", 42.0),
        ("size.row.menu", 30.0),
        ("size.row.text", 22.0),
        ("size.thumb.card", 164.0),
        ("space.gap.card_column", 18.0),
        ("space.gap.card_row", 24.0),
        ("space.gap.inline", 4.0),
        ("space.gap.item", 7.0),
        ("space.gap.row", 6.0),
        ("space.gap.section", 18.0),
        ("space.gap.stack", 10.0),
        ("space.gap.tight", 4.0),
        ("space.inset.page_margin", 28.0),
        ("space.pad.chip", 6.0),
        ("space.pad.control", 6.0),
        ("space.pad.dialog", 14.0),
        ("space.pad.regular", 10.0),
        ("space.pad.roomy", 20.0),
        ("space.pad.segment", 14.0),
    ]);
    let comfortable = entries(&[
        ("size.bar.title", 42.0),
        ("size.bar.tab", 34.0),
        ("size.bar.status", 30.0),
        ("size.button", 32.0),
        ("size.control.md", 32.0),
        ("size.control.sm", 26.0),
        ("size.row.menu", 32.0),
        ("size.row.text", 24.0),
        ("size.thumb.card", 176.0),
        ("space.gap.inline", 8.0),
        ("space.gap.row", 10.0),
        ("space.gap.section", 20.0),
        ("space.gap.stack", 12.0),
        ("space.gap.tight", 5.0),
        ("space.pad.control", 10.0),
        ("space.pad.dialog", 16.0),
        ("space.pad.regular", 12.0),
        ("space.pad.roomy", 24.0),
        ("space.pad.segment", 16.0),
    ]);
    Arc::new(AppSizes { all, compact, comfortable, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use craft::theme::{Appearance, Contrast, Mode, Size, TextSize, format, resolve_sized};

    use super::{FOLIO_THEME_JSON, app_sizes, modern_theme};

    #[test]
    fn folio_theme_parses_and_resolves_cleanly_in_light_and_dark() {
        let parsed = format::parse(FOLIO_THEME_JSON);
        assert!(parsed.is_ok(), "folio_theme.json failed to parse: {parsed:?}");
        let theme = modern_theme();
        assert!(theme.is_some());
        if let Some(theme) = theme {
            assert_eq!(theme.id.as_str(), "tervixa.folio");
            let sizes = app_sizes();
            for mode in [Mode::Light, Mode::Dark] {
                let appearance = Appearance {
                    mode,
                    contrast: Contrast::Standard,
                    size: Size::Compact,
                    text_size: TextSize::default(),
                    reduced_motion: false,
                };
                let resolved = resolve_sized(&theme, appearance, None, &sizes);
                assert!(resolved.tokens.shape.radius.button >= 7.0);
                assert!(resolved.tokens.shape.radius.control >= 4.0 && resolved.tokens.shape.radius.control <= 6.0);
                assert!(resolved.tokens.shape.radius.window >= 12.0);
                assert!(resolved.tokens.typography.body.size >= 13.5);
                assert!(resolved.tokens.typography.label.size >= 12.5);
                assert!(resolved.tokens.typography.heading.size >= 19.0);
                assert!(resolved.tokens.typography.display.size >= 30.0);
                assert!(resolved.tokens.size.bar.title >= 38.0);
                assert!(resolved.tokens.size.bar.tab >= 32.0);
                assert!(resolved.tokens.size.button >= 26.0);
                assert!(resolved.tokens.size.thumb.card >= 160.0);
                assert!(resolved.tokens.space.gap.tight >= 4.0);
                assert!(resolved.tokens.space.gap.stack >= 10.0);
                assert!(resolved.tokens.space.gap.section >= 18.0);
                assert!(resolved.tokens.space.pad.dialog >= 14.0);
            }
        }
    }
}
