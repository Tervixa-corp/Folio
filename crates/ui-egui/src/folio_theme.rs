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
/// controls, elevated containers, side panels, and floating windows, plus the Backstage display title size.
pub fn app_sizes() -> Arc<AppSizes> {
    let all = [
        ("typography.display.size", 26.0),
        ("typography.display.line_height", 32.0),
        ("radius.button", 8.0),
        ("radius.control", 8.0),
        ("radius.surface", 12.0),
        ("radius.panel", 12.0),
        ("radius.window", 14.0),
    ]
    .into_iter()
    .map(|(path, value)| (path.to_owned(), SizeValue::Number(value)))
    .collect();
    Arc::new(AppSizes { all, ..Default::default() })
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
            }
        }
    }
}
