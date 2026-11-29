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

/// Folio's modern size and corner-radius overrides over the base size set: smooth rounded buttons,
/// controls, elevated containers, side panels, and floating windows, plus balanced breathing room
/// in compact mode across the top bar, ribbon tabs, settings, dialogs, and backstage pages.
pub fn app_sizes() -> Arc<AppSizes> {
    let entries = |items: &[(&str, f32)]| {
        items.iter().map(|&(path, value)| (path.to_owned(), SizeValue::Number(value))).collect()
    };
    let all = entries(&[
        ("typography.display.size", 26.0),
        ("typography.display.line_height", 32.0),
        ("radius.button", 7.0),
        ("radius.control", 7.0),
        ("radius.surface", 11.0),
        ("radius.panel", 11.0),
        ("radius.window", 13.0),
    ]);
    // Subtle, disciplined breathing room over the tight compact defaults without bloating the UI
    // (comfortable mode keeps its own larger native metrics untouched).
    let compact = entries(&[
        ("size.bar.title", 36.0),
        ("size.bar.tab", 29.0),
        ("size.bar.status", 26.0),
        ("size.button", 26.0),
        ("size.control.md", 26.0),
        ("size.dialog.button_height", 26.0),
        ("size.page.action", 28.0),
        ("size.panel_header", 32.0),
        ("size.row.menu", 26.0),
        ("space.gap.row", 6.0),
        ("space.gap.stack", 8.0),
        ("space.gap.section", 16.0),
        ("space.pad.regular", 10.0),
        ("space.pad.dialog", 10.0),
    ]);
    Arc::new(AppSizes { all, compact, ..Default::default() })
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
                assert!(resolved.tokens.shape.radius.window >= 12.0);
                assert!(resolved.tokens.size.bar.title >= 35.0);
                assert!(resolved.tokens.space.gap.stack >= 8.0);
                assert!(resolved.tokens.space.pad.dialog <= 10.0);
            }
        }
    }
}
