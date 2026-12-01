//! DS1: Single token source and theme engine for MicroParquet and Pivotry.
//!
//! App UI (`ui/theme.rs`), charts (`charts/tokens.rs`, `charts/echarts.rs`), HTML reports
//! (`report_html.rs`), PDF (`dashboard_pdf.rs`, `charts/pdf.rs`), PowerPoint (`pptx.rs`), and
//! Excel (`exporters.rs`, `charts/xlsx.rs`) all read colours from this module.

pub mod engine;
pub mod pbi;
pub mod tokens;

pub use engine::{
    active_palette, active_theme_spec, check_colorblind_series, colour_distance, contrast_ratio,
    default_edition_preset, derive_palette, highlight_series_colours, load_theme, save_theme,
    set_active_theme, simulate_cvd, themes_dir, ContrastNudge, ContrastReport, CvdKind,
    ThemePreset, ThemeSpec, MIN_TEXT_CONTRAST,
};
pub use pbi::{import_powerbi_theme, PbiImportReport};
pub use tokens::{
    motion, radius, spacing, stroke, type_scale, BrandRoles, DataPalette, Lines, Palette, Rgb,
    Rgba, StatusRoles, StatusTone, Surfaces, TextRoles, DEFAULT_SERIES_DARK, DEFAULT_SERIES_LIGHT,
};

/// Generates CSS custom properties for both light (`:root`) and dark (`[data-theme="dark"]`)
/// themes from the active DS1 palettes (DS1.4).
pub fn html_css_variables() -> String {
    let l = active_palette(false);
    let d = active_palette(true);
    let fmt_block = |sel: &str, p: &Palette| {
        format!(
            "{sel} {{\n\
             \x20 --canvas: {};\n\
             \x20 --surface: {};\n\
             \x20 --surface-raised: {};\n\
             \x20 --surface-sunken: {};\n\
             \x20 --border-subtle: {};\n\
             \x20 --border-strong: {};\n\
             \x20 --text-primary: {};\n\
             \x20 --text-secondary: {};\n\
             \x20 --text-tertiary: {};\n\
             \x20 --brand: {};\n\
             \x20 --brand-hover: {};\n\
             \x20 --brand-soft: {};\n\
             \x20 --on-brand: {};\n\
             \x20 --good: {};\n\
             \x20 --good-soft: {};\n\
             \x20 --warn: {};\n\
             \x20 --warn-soft: {};\n\
             \x20 --bad: {};\n\
             \x20 --bad-soft: {};\n\
             \x20 --info: {};\n\
             \x20 --bg: {};\n\
             \x20 --paper: {};\n\
             \x20 --ink: {};\n\
             \x20 --muted: {};\n\
             \x20 --line: {};\n\
             \x20 --accent: {};\n\
             \x20 --amber: {};\n\
             \x20 --amber-bg: {};\n\
             \x20 --hover: {};\n\
             }}\n",
            p.surfaces.canvas.hex(),
            p.surfaces.surface.hex(),
            p.surfaces.surface_raised.hex(),
            p.surfaces.surface_sunken.hex(),
            p.lines.border_subtle.hex(),
            p.lines.border_strong.hex(),
            p.text.primary.hex(),
            p.text.secondary.hex(),
            p.text.tertiary.hex(),
            p.brand.brand.hex(),
            p.brand.hover.hex(),
            p.brand.soft.hex(),
            p.text.on_brand.hex(),
            p.status.good.fg.hex(),
            p.status.good.soft.hex(),
            p.status.warn.fg.hex(),
            p.status.warn.soft.hex(),
            p.status.bad.fg.hex(),
            p.status.bad.soft.hex(),
            p.status.info.fg.hex(),
            // Legacy page.css aliases mapped cleanly to DS1 role tokens:
            p.surfaces.canvas.hex(),
            p.surfaces.surface.hex(),
            p.text.primary.hex(),
            p.text.secondary.hex(),
            p.lines.border_subtle.hex(),
            p.brand.brand.hex(),
            p.status.warn.fg.hex(),
            p.status.warn.soft.hex(),
            p.surfaces.surface_sunken.hex(),
        )
    };
    format!("{}{}", fmt_block(":root", &l), fmt_block("[data-theme=\"dark\"]", &d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_presets_pass_wcag_contrast_in_light_and_dark() {
        for preset in ThemePreset::ALL {
            let spec = preset.to_spec();
            for dark in [false, true] {
                let (p, _) = derive_palette(&spec, dark);
                assert!(contrast_ratio(p.text.primary, p.surfaces.surface) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} primary");
                assert!(contrast_ratio(p.text.secondary, p.surfaces.surface) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} secondary");
                assert!(contrast_ratio(p.text.tertiary, p.surfaces.surface) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} tertiary");
                assert!(contrast_ratio(p.brand.brand, p.surfaces.surface) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} brand");
                assert!(contrast_ratio(p.text.on_brand, p.brand.brand) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} on_brand");
                for (name, tone) in [("good", p.status.good), ("warn", p.status.warn), ("bad", p.status.bad), ("info", p.status.info)] {
                    assert!(contrast_ratio(tone.fg, p.surfaces.surface) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} {name}/surface");
                    assert!(contrast_ratio(tone.fg, tone.soft) >= MIN_TEXT_CONTRAST, "{preset:?} dark={dark} {name}/soft");
                }
            }
        }
    }

    #[test]
    fn low_contrast_brand_is_auto_nudged_above_4_5() {
        let spec = ThemeSpec { name: "Yellow".into(), brand: "#FFFF00".into(), ..Default::default() };
        let (p, rep) = derive_palette(&spec, false);
        assert!(contrast_ratio(p.brand.brand, p.surfaces.surface) >= MIN_TEXT_CONTRAST);
        assert!(rep.nudges.iter().any(|n| n.role == "brand"), "brand nudge should be recorded");
    }

    #[test]
    fn default_series_passes_colorblind_check() {
        let warnings = check_colorblind_series(&DEFAULT_SERIES_LIGHT);
        assert!(warnings.is_empty(), "default light series should be colour-blind safe: {warnings:?}");
    }

    #[test]
    fn powerbi_theme_import_maps_colors_and_lists_unsupported() {
        let json = r##"{
            "name": "Corporate Teal",
            "dataColors": ["#0D7377", "#D97706", "#C23643", "#6D4AC4"],
            "tableAccent": "#0D7377",
            "good": "#0E7A53",
            "bad": "#B91C1C",
            "visualStyles": {"*": {"*": {}}},
            "textClasses": {"title": {"fontSize": 14}}
        }"##;
        let rep = import_powerbi_theme(json).expect("imports");
        assert_eq!(rep.spec.name, "Corporate Teal");
        assert_eq!(rep.spec.brand, "#0D7377");
        assert_eq!(rep.spec.series.len(), 4);
        assert!(rep.unsupported_keys.iter().any(|k| k == "visualStyles"));
        assert!(rep.unsupported_keys.iter().any(|k| k == "textClasses"));
    }

    #[test]
    fn theme_save_and_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("mp_ds1_theme_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let spec = ThemeSpec { name: "Custom Indigo".into(), brand: "#4338CA".into(), ..Default::default() };
        let file = save_theme(&dir, &spec).expect("save");
        let loaded = load_theme(&file).expect("load");
        assert_eq!(loaded, spec);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
