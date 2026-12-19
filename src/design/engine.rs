//! DS1.2: Theme engine — derives a full light/dark `Palette` from a single brand colour,
//! enforces WCAG 2.1 >= 4.5:1 contrast via automatic nudging, checks colour-blind separation,
//! and loads/saves themes in `<data_dir>/themes/*.json`.

use super::tokens::*;
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// Minimum WCAG 2.1 contrast ratio for normal text and UI labels.
pub const MIN_TEXT_CONTRAST: f64 = 4.5;
/// How far, and in how many steps at most, a brand colour moves so text on it reads (v6 S1).
const BRAND_TEXT_STEP: f32 = 0.04;
const BRAND_TEXT_STEPS: usize = 25;

/// Colour-named presets (never named after banks).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    RoyalBlue,
    Teal,
    Emerald,
    Crimson,
    NavyGold,
    Graphite,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 6] = [
        ThemePreset::RoyalBlue,
        ThemePreset::Teal,
        ThemePreset::Emerald,
        ThemePreset::Crimson,
        ThemePreset::NavyGold,
        ThemePreset::Graphite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ThemePreset::RoyalBlue => "Royal blue",
            ThemePreset::Teal => "Teal",
            ThemePreset::Emerald => "Emerald",
            ThemePreset::Crimson => "Crimson",
            ThemePreset::NavyGold => "Navy and gold",
            ThemePreset::Graphite => "Graphite",
        }
    }

    pub fn brand_hex(self) -> &'static str {
        match self {
            ThemePreset::RoyalBlue => "#1F5FAD",
            ThemePreset::Teal => "#0F766E",
            ThemePreset::Emerald => "#047857",
            ThemePreset::Crimson => "#B91C1C",
            ThemePreset::NavyGold => "#1E3A8A",
            ThemePreset::Graphite => "#334155",
        }
    }

    /// v6 S1: the prototype's dark accent for the two edition colours (Pivotry teal, MicroParquet royal blue). Other presets
    /// have none and are lifted towards white in dark mode.
    pub fn dark_brand_hex(self) -> Option<&'static str> {
        match self {
            ThemePreset::Teal => Some("#2DD4BF"),
            ThemePreset::RoyalBlue => Some("#E8A33D"),
            _ => None,
        }
    }

    pub fn to_spec(self) -> ThemeSpec {
        ThemeSpec {
            name: self.label().to_string(),
            brand: self.brand_hex().to_string(),
            series: Vec::new(),
            good: None,
            warn: None,
            bad: None,
            info: None,
        }
    }
}

/// Serialisable theme definition stored in `<data_dir>/themes/<name>.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSpec {
    pub name: String,
    /// Primary brand colour as `#RRGGBB`.
    pub brand: String,
    /// Optional categorical series overrides (up to 8 `#RRGGBB` hex strings).
    pub series: Vec<String>,
    pub good: Option<String>,
    pub warn: Option<String>,
    pub bad: Option<String>,
    pub info: Option<String>,
}

impl Default for ThemeSpec {
    fn default() -> Self {
        default_edition_preset().to_spec()
    }
}

/// Edition default: Royal blue for MicroParquet, Deep teal for Pivotry.
pub fn default_edition_preset() -> ThemePreset {
    if crate::edition::HAS_BANKING {
        ThemePreset::RoyalBlue
    } else {
        ThemePreset::Teal
    }
}

/// One contrast adjustment performed by the theme engine.
#[derive(Clone, Debug, PartialEq)]
pub struct ContrastNudge {
    pub role: String,
    pub original: Rgb,
    pub nudged: Rgb,
    pub against: Rgb,
    pub before_ratio: f64,
    pub after_ratio: f64,
}

#[derive(Clone, Debug, Default)]
pub struct ContrastReport {
    pub nudges: Vec<ContrastNudge>,
}

/// WCAG 2.1 relative luminance (`0.0` black .. `1.0` white).
pub fn relative_luminance(c: Rgb) -> f64 {
    let lin = |u: u8| {
        let s = u as f64 / 255.0;
        if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG 2.1 contrast ratio (`1.0` .. `21.0`).
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Picks either pure white or deep slate ink on `bg`, whichever achieves higher WCAG contrast.
pub fn pick_text_on(bg: Rgb) -> Rgb {
    let white = Rgb::new(0xFF, 0xFF, 0xFF);
    let dark = Rgb::new(0x14, 0x20, 0x2E);
    if contrast_ratio(white, bg) >= contrast_ratio(dark, bg) { white } else { dark }
}

/// Nudges `fg` toward black (on light backgrounds) or white (on dark backgrounds) until its
/// contrast against `bg` is at least `min_ratio`.
pub fn ensure_contrast(role: &str, fg: Rgb, bg: Rgb, min_ratio: f64, report: &mut ContrastReport) -> Rgb {
    let before = contrast_ratio(fg, bg);
    if before >= min_ratio {
        return fg;
    }
    let bg_lum = relative_luminance(bg);
    let target = if bg_lum > 0.4 { Rgb::new(0x0B, 0x12, 0x1E) } else { Rgb::new(0xF8, 0xFA, 0xFC) };
    let mut lo = 0.0_f32;
    let mut hi = 1.0_f32;
    let mut best = target;
    for _ in 0..16 {
        let mid = 0.5 * (lo + hi);
        let cand = fg.mix(target, mid);
        if contrast_ratio(cand, bg) >= min_ratio {
            best = cand;
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let after = contrast_ratio(best, bg);
    report.nudges.push(ContrastNudge {
        role: role.to_string(),
        original: fg,
        nudged: best,
        against: bg,
        before_ratio: before,
        after_ratio: after,
    });
    best
}

fn derive_status(role: &str, base: Rgb, surface: Rgb, dark: bool, report: &mut ContrastReport) -> StatusTone {
    let soft = if dark {
        surface.mix(base, 0.22)
    } else {
        Rgb::new(0xFF, 0xFF, 0xFF).mix(base, 0.11)
    };
    let border = if dark { surface.mix(base, 0.45) } else { surface.mix(base, 0.35) };
    let fg_surf = ensure_contrast(role, base, surface, MIN_TEXT_CONTRAST, report);
    let fg = ensure_contrast(role, fg_surf, soft, MIN_TEXT_CONTRAST, report);
    StatusTone { fg, soft, border }
}

/// Derives a 13-step sequential ramp from `brand` on `surface`.
fn derive_sequential(brand: Rgb, dark: bool) -> [Rgb; 13] {
    let mut out = [brand; 13];
    let light_end = if dark { Rgb::new(0x1E, 0x29, 0x3B) } else { Rgb::new(0xF1, 0xF5, 0xFA) };
    let dark_end = if dark { Rgb::new(0xE2, 0xF0, 0xFF) } else { brand.mix(Rgb::new(0x0B, 0x19, 0x33), 0.55) };
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / 12.0;
        *slot = if t <= 0.55 {
            light_end.mix(brand, t / 0.55)
        } else {
            brand.mix(dark_end, (t - 0.55) / 0.45)
        };
    }
    out
}

/// Derives the complete light or dark `Palette` from `spec` and returns any contrast nudges.
pub fn derive_palette(spec: &ThemeSpec, dark: bool) -> (Palette, ContrastReport) {
    let mut report = ContrastReport::default();
    let raw_brand = Rgb::from_hex(&spec.brand)
        .or_else(|| Rgb::from_hex(default_edition_preset().brand_hex()))
        .unwrap_or(Rgb::new(0x1F, 0x5F, 0xAD));

    // One cool-slate neutral family for app and charts.
    let surfaces = if dark {
        Surfaces {
            canvas: Rgb::new(0x0B, 0x11, 0x17),
            surface: Rgb::new(0x11, 0x19, 0x23),
            surface_raised: Rgb::new(0x1C, 0x29, 0x38),
            surface_sunken: Rgb::new(0x17, 0x22, 0x30),
            scrim: Rgba::new(0x05, 0x08, 0x0F, 165),
        }
    } else {
        Surfaces {
            canvas: Rgb::new(0xF8, 0xFA, 0xFC),
            surface: Rgb::new(0xFF, 0xFF, 0xFF),
            surface_raised: Rgb::new(0xFF, 0xFF, 0xFF),
            surface_sunken: Rgb::new(0xF1, 0xF5, 0xF9),
            scrim: Rgba::new(0x0F, 0x17, 0x2A, 105),
        }
    };

    // Keep brand hue consistent in light & dark; lift slightly in dark mode before contrast check.
    // v6 S1: the two edition colours have the prototype's own dark accent (teal 2DD4BF, amber E8A33D); others are lifted.
    let edition_dark = ThemePreset::ALL.iter().find(|p| Rgb::from_hex(p.brand_hex()) == Some(raw_brand)).and_then(|p| p.dark_brand_hex()).and_then(Rgb::from_hex);
    let brand_candidate = if dark { edition_dark.unwrap_or_else(|| raw_brand.mix(Rgb::new(0xFF, 0xFF, 0xFF), 0.25)) } else { raw_brand };
    let mut brand_main = ensure_contrast("brand", brand_candidate, surfaces.surface, MIN_TEXT_CONTRAST, &mut report);
    // v6 S1: text on the brand must read too; on the darker v6 surface a mid brand (crimson) can sit between white and ink, so
    // it moves on, away from the surface, until one of them does
    let away = if dark { Rgb::new(0xFF, 0xFF, 0xFF) } else { Rgb::new(0x00, 0x00, 0x00) };
    for _ in 0..BRAND_TEXT_STEPS {
        if contrast_ratio(pick_text_on(brand_main), brand_main) >= MIN_TEXT_CONTRAST {
            break;
        }
        brand_main = brand_main.mix(away, BRAND_TEXT_STEP);
    }
    let hover = if dark {
        brand_main.mix(Rgb::new(0xFF, 0xFF, 0xFF), 0.14)
    } else {
        brand_main.mix(Rgb::new(0x00, 0x00, 0x00), 0.12)
    };
    let pressed = if dark {
        brand_main.mix(Rgb::new(0xFF, 0xFF, 0xFF), 0.22)
    } else {
        brand_main.mix(Rgb::new(0x00, 0x00, 0x00), 0.22)
    };
    let soft = if dark {
        surfaces.surface.mix(brand_main, 0.14)
    } else {
        Rgb::new(0xFF, 0xFF, 0xFF).mix(brand_main, 0.10)
    };
    let soft_border = if dark {
        surfaces.surface.mix(brand_main, 0.45)
    } else {
        Rgb::new(0xFF, 0xFF, 0xFF).mix(brand_main, 0.35)
    };
    let brand = BrandRoles { brand: brand_main, hover, pressed, soft, soft_border };

    let lines = if dark {
        Lines {
            border_subtle: Rgb::new(0x24, 0x30, 0x40),
            border_strong: Rgb::new(0x33, 0x43, 0x57),
            focus_ring: brand.brand,
        }
    } else {
        Lines {
            border_subtle: Rgb::new(0xE2, 0xE8, 0xF0),
            border_strong: Rgb::new(0xCB, 0xD5, 0xE1),
            focus_ring: brand.brand,
        }
    };

    let (t_pri, t_sec, t_ter, t_dis) = if dark {
        (
            Rgb::new(0xF1, 0xF5, 0xF9),
            Rgb::new(0x94, 0xA3, 0xB8),
            Rgb::new(0x64, 0x74, 0x8B),
            Rgb::new(0x5E, 0x6D, 0x82),
        )
    } else {
        (
            Rgb::new(0x0F, 0x17, 0x2A),
            Rgb::new(0x47, 0x55, 0x69),
            Rgb::new(0x64, 0x74, 0x8B),
            Rgb::new(0x94, 0xA3, 0xB8),
        )
    };
    let text = TextRoles {
        primary: ensure_contrast("text.primary", t_pri, surfaces.surface, MIN_TEXT_CONTRAST, &mut report),
        secondary: ensure_contrast("text.secondary", t_sec, surfaces.surface, MIN_TEXT_CONTRAST, &mut report),
        tertiary: ensure_contrast("text.tertiary", t_ter, surfaces.surface, MIN_TEXT_CONTRAST, &mut report),
        disabled: t_dis,
        on_brand: pick_text_on(brand.brand),
        link: ensure_contrast("text.link", brand.brand, surfaces.surface, MIN_TEXT_CONTRAST, &mut report),
    };

    let good_base = spec.good.as_deref().and_then(Rgb::from_hex).unwrap_or(if dark { Rgb::new(0x34, 0xD3, 0x99) } else { Rgb::new(0x0E, 0x7A, 0x53) });
    let warn_base = spec.warn.as_deref().and_then(Rgb::from_hex).unwrap_or(if dark { Rgb::new(0xFB, 0xBF, 0x24) } else { Rgb::new(0xB4, 0x53, 0x09) });
    let bad_base = spec.bad.as_deref().and_then(Rgb::from_hex).unwrap_or(if dark { Rgb::new(0xF8, 0x71, 0x71) } else { Rgb::new(0xC2, 0x29, 0x35) });
    let info_base = spec.info.as_deref().and_then(Rgb::from_hex).unwrap_or(brand.brand);

    let status = StatusRoles {
        good: derive_status("status.good", good_base, surfaces.surface, dark, &mut report),
        warn: derive_status("status.warn", warn_base, surfaces.surface, dark, &mut report),
        bad: derive_status("status.bad", bad_base, surfaces.surface, dark, &mut report),
        info: derive_status("status.info", info_base, surfaces.surface, dark, &mut report),
    };

    let base_series = if dark { DEFAULT_SERIES_DARK } else { DEFAULT_SERIES_LIGHT };
    let mut series = base_series;
    // Slot 0 follows the active brand colour; drop any colliding default slot and backfill with
    // base_series[0] so every preset (Teal, Emerald, Crimson, etc.) stays colour-blind distinct.
    series[0] = brand.brand;
    let collides_with_brand = |c: Rgb| {
        CvdKind::ALL.iter().any(|&k| colour_distance(simulate_cvd(brand.brand, k), simulate_cvd(c, k)) < 65.0)
    };
    let mut rest: Vec<Rgb> = base_series[1..].iter().copied().filter(|&c| !collides_with_brand(c)).collect();
    if !collides_with_brand(base_series[0]) {
        rest.push(base_series[0]);
    }
    for (idx, c) in rest.into_iter().take(7).enumerate() {
        series[idx + 1] = c;
    }
    for (i, hex) in spec.series.iter().take(8).enumerate() {
        if let Some(c) = Rgb::from_hex(hex) {
            series[i] = c;
        }
    }

    let data = DataPalette {
        series,
        sequential: derive_sequential(brand.brand, dark),
        diverging: [status.bad.fg, if dark { Rgb::new(0x33, 0x41, 0x55) } else { Rgb::new(0xE2, 0xE8, 0xF0) }, status.good.fg],
        deemphasis: if dark { Rgb::new(0x47, 0x55, 0x69) } else { Rgb::new(0xCB, 0xD5, 0xE1) },
        target: if dark { Rgb::new(0xF8, 0xFA, 0xFC) } else { Rgb::new(0x1E, 0x29, 0x3B) },
        band: if dark { brand.brand.with_alpha(46) } else { brand.brand.with_alpha(30) },
    };

    (Palette { dark, surfaces, lines, text, brand, status, data }, report)
}

/// Colour-blindness deficiency modes checked by the theme engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CvdKind {
    Protanopia,
    Deuteranopia,
    Tritanopia,
}

impl CvdKind {
    pub const ALL: [CvdKind; 3] = [CvdKind::Protanopia, CvdKind::Deuteranopia, CvdKind::Tritanopia];
    pub fn label(self) -> &'static str {
        match self {
            CvdKind::Protanopia => "Protanopia",
            CvdKind::Deuteranopia => "Deuteranopia",
            CvdKind::Tritanopia => "Tritanopia",
        }
    }
}

/// Viénot/Machado linearised sRGB simulation matrix for common dichromacies.
pub fn simulate_cvd(c: Rgb, kind: CvdKind) -> Rgb {
    let r = c.r as f32 / 255.0;
    let g = c.g as f32 / 255.0;
    let b = c.b as f32 / 255.0;
    let (nr, ng, nb) = match kind {
        CvdKind::Protanopia => (0.567 * r + 0.433 * g, 0.558 * r + 0.442 * g, 0.242 * g + 0.758 * b),
        CvdKind::Deuteranopia => (0.625 * r + 0.375 * g, 0.700 * r + 0.300 * g, 0.300 * g + 0.700 * b),
        CvdKind::Tritanopia => (0.950 * r + 0.050 * g, 0.433 * g + 0.567 * b, 0.475 * g + 0.525 * b),
    };
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Rgb::new(u(nr), u(ng), u(nb))
}

/// Redmean perceptual distance (`0.0` .. ~`765.0`).
pub fn colour_distance(a: Rgb, b: Rgb) -> f64 {
    let rmean = (a.r as f64 + b.r as f64) * 0.5;
    let dr = a.r as f64 - b.r as f64;
    let dg = a.g as f64 - b.g as f64;
    let db = a.b as f64 - b.b as f64;
    (((2.0 + rmean / 256.0) * dr * dr) + (4.0 * dg * dg) + ((2.0 + (255.0 - rmean) / 256.0) * db * db)).sqrt()
}

/// Returns human-readable warnings for any pair among the first 4 series colours that becomes
/// hard to distinguish under protanopia, deuteranopia, or tritanopia.
pub fn check_colorblind_series(series: &[Rgb]) -> Vec<String> {
    let check_n = series.len().min(4);
    let mut warnings = Vec::new();
    for kind in CvdKind::ALL {
        for i in 0..check_n {
            for j in (i + 1)..check_n {
                let d = colour_distance(simulate_cvd(series[i], kind), simulate_cvd(series[j], kind));
                if d < 42.0 {
                    warnings.push(format!(
                        "{}: series {} ({}) and series {} ({}) are close (distance {:.1})",
                        kind.label(),
                        i + 1,
                        series[i].hex(),
                        j + 1,
                        series[j].hex(),
                        d
                    ));
                }
            }
        }
    }
    warnings
}

/// Highlight-one-grey-the-rest helper for DS1.3.
pub fn highlight_series_colours(count: usize, highlight: Option<usize>, dark: bool) -> Vec<Rgb> {
    let pal = active_palette(dark);
    (0..count)
        .map(|i| match highlight {
            Some(h) if h == i => pal.brand.brand,
            Some(_) => pal.data.deemphasis,
            None if count == 1 => pal.brand.brand,
            None => pal.data.series[i % pal.data.series.len()],
        })
        .collect()
}

// --------------------------------------------------------------------------- Global & thread-local active theme

struct ActiveTheme {
    spec: ThemeSpec,
    light: Palette,
    dark: Palette,
    custom: bool,
}

thread_local! {
    static THREAD_THEME: std::cell::RefCell<Option<ActiveTheme>> = const { std::cell::RefCell::new(None) };
}

fn active_lock() -> &'static RwLock<ActiveTheme> {
    static ACTIVE: OnceLock<RwLock<ActiveTheme>> = OnceLock::new();
    ACTIVE.get_or_init(|| {
        let spec = ThemeSpec::default();
        let (light, _) = derive_palette(&spec, false);
        let (dark, _) = derive_palette(&spec, true);
        RwLock::new(ActiveTheme { spec, light, dark, custom: false })
    })
}

pub fn active_theme_spec() -> ThemeSpec {
    if let Some(s) = THREAD_THEME.with(|t| t.borrow().as_ref().map(|a| a.spec.clone())) {
        return s;
    }
    active_lock().read().unwrap().spec.clone()
}

pub fn active_palette(dark: bool) -> Palette {
    if let Some(p) = THREAD_THEME.with(|t| t.borrow().as_ref().map(|a| if dark { a.dark } else { a.light })) {
        return p;
    }
    let g = active_lock().read().unwrap();
    if dark { g.dark } else { g.light }
}

/// True when a non-default theme (user-selected preset, custom brand, or Power BI import) is active.
pub fn is_custom_theme_active() -> bool {
    if let Some(c) = THREAD_THEME.with(|t| t.borrow().as_ref().map(|a| a.custom)) {
        return c;
    }
    active_lock().read().unwrap().custom
}

pub fn set_active_theme(spec: ThemeSpec) -> (ContrastReport, ContrastReport) {
    let custom = spec != ThemeSpec::default();
    let (light, rl) = derive_palette(&spec, false);
    let (dark, rd) = derive_palette(&spec, true);
    let mut g = active_lock().write().unwrap();
    g.spec = spec;
    g.light = light;
    g.dark = dark;
    g.custom = custom;
    (rl, rd)
}

/// Runs `f` with a thread-local theme override (safe for parallel tests; automatically restored).
pub fn with_theme_override<R>(spec: ThemeSpec, f: impl FnOnce() -> R) -> R {
    let (light, _) = derive_palette(&spec, false);
    let (dark, _) = derive_palette(&spec, true);
    let prev = THREAD_THEME.with(|t| {
        t.borrow_mut().replace(ActiveTheme { spec, light, dark, custom: true })
    });
    struct Guard(Option<ActiveTheme>);
    impl Drop for Guard {
        fn drop(&mut self) {
            THREAD_THEME.with(|t| *t.borrow_mut() = self.0.take());
        }
    }
    let _g = Guard(prev);
    f()
}

/// Directory `<data_dir>/themes` where custom themes live.
pub fn themes_dir() -> PathBuf {
    crate::paths::data_dir().join("themes")
}

pub fn save_theme(dir: &Path, spec: &ThemeSpec) -> Result<PathBuf> {
    std::fs::create_dir_all(dir).with_context(|| format!("Could not create themes folder {}", dir.display()))?;
    let file = dir.join(crate::paths::default_export_file_name(&spec.name, "json"));
    let text = serde_json::to_string_pretty(spec).context("Could not serialise theme")?;
    std::fs::write(&file, text + "\n").with_context(|| format!("Could not write theme {}", file.display()))?;
    Ok(file)
}

pub fn load_theme(path: &Path) -> Result<ThemeSpec> {
    let text = std::fs::read_to_string(path).with_context(|| format!("Could not read theme {}", path.display()))?;
    let spec: ThemeSpec = serde_json::from_str(&text).with_context(|| format!("Theme file {} is not valid JSON", path.display()))?;
    if Rgb::from_hex(&spec.brand).is_none() {
        return Err(anyhow!("Theme '{}' has an invalid brand colour '{}'. Use #RRGGBB.", spec.name, spec.brand));
    }
    Ok(spec)
}
