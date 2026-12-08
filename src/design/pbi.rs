//! DS1 Power BI theme JSON importer: reads a standard Power BI `.json` theme file into a
//! [`ThemeSpec`], runs the DS1 contrast and colour-blind checks, and lists every setting that
//! was not understood so nothing is silently ignored.

use super::engine::{check_colorblind_series, derive_palette, ContrastReport, ThemeSpec};
use super::tokens::Rgb;
use anyhow::{anyhow, Context, Result};
use serde_json::Value;

/// Result of importing a Power BI theme JSON file.
#[derive(Clone, Debug)]
pub struct PbiImportReport {
    pub spec: ThemeSpec,
    pub light_contrast: ContrastReport,
    pub dark_contrast: ContrastReport,
    pub colorblind_warnings: Vec<String>,
    /// Power BI theme keys that are not mapped by DS1 (shown to the user so nothing is silently dropped).
    pub unsupported_keys: Vec<String>,
}

const KNOWN_TOP_KEYS: &[&str] = &[
    "name",
    "dataColors",
    "tableAccent",
    "good",
    "neutral",
    "bad",
    "background",
    "foreground",
    "maximum",
    "center",
    "minimum",
];

fn parse_hex_opt(v: Option<&Value>, field: &str, unsupported: &mut Vec<String>) -> Option<String> {
    let val = v?;
    match val.as_str().and_then(Rgb::from_hex) {
        Some(c) => Some(c.hex()),
        None => {
            unsupported.push(format!("{field} (non-hex value)"));
            None
        }
    }
}

/// Imports a Power BI theme JSON string into the DS1 theme engine.
pub fn import_powerbi_theme(json_str: &str) -> Result<PbiImportReport> {
    let root: Value = serde_json::from_str(json_str).context("The Power BI theme file is not valid JSON")?;
    let obj = root
        .as_object()
        .ok_or_else(|| anyhow!("A Power BI theme file must be a JSON object."))?;

    let mut unsupported_keys = Vec::new();
    for key in obj.keys() {
        if !KNOWN_TOP_KEYS.contains(&key.as_str()) {
            unsupported_keys.push(key.clone());
        }
    }
    unsupported_keys.sort();

    let name = obj
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported Power BI theme")
        .to_string();

    let mut series = Vec::new();
    if let Some(arr) = obj.get("dataColors").and_then(|v| v.as_array()) {
        for (i, item) in arr.iter().enumerate() {
            if let Some(c) = item.as_str().and_then(Rgb::from_hex) {
                if series.len() < 8 {
                    series.push(c.hex());
                }
            } else {
                unsupported_keys.push(format!("dataColors[{i}] (invalid hex)"));
            }
        }
        if arr.len() > 8 {
            unsupported_keys.push(format!("dataColors[8..{}] (only first 8 series imported)", arr.len()));
        }
    }

    let brand = parse_hex_opt(obj.get("tableAccent"), "tableAccent", &mut unsupported_keys)
        .or_else(|| series.first().cloned())
        .ok_or_else(|| anyhow!("Power BI theme '{}' has neither 'tableAccent' nor a valid 'dataColors' entry.", name))?;

    let good = parse_hex_opt(obj.get("good"), "good", &mut unsupported_keys);
    let warn = parse_hex_opt(obj.get("neutral"), "neutral", &mut unsupported_keys);
    let bad = parse_hex_opt(obj.get("bad"), "bad", &mut unsupported_keys);

    // Note background/foreground if present: DS1 derives cool-slate surfaces automatically so we note them.
    for extra in ["background", "foreground", "maximum", "center", "minimum"] {
        if obj.contains_key(extra) {
            unsupported_keys.push(format!("{extra} (the app works out the neutral backgrounds and ramps by itself)"));
        }
    }

    let spec = ThemeSpec { name, brand, series, good, warn, bad, info: None };
    let (light_pal, light_contrast) = derive_palette(&spec, false);
    let (_, dark_contrast) = derive_palette(&spec, true);
    let colorblind_warnings = check_colorblind_series(&light_pal.data.series);

    Ok(PbiImportReport { spec, light_contrast, dark_contrast, colorblind_warnings, unsupported_keys })
}
