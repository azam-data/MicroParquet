//! DS1.1: Canonical colour, typography, spacing, radius, elevation, stroke, and motion tokens.
//!
//! Pure data types with zero UI-framework dependency so the app (`egui`), charts, HTML, PDF,
//! PowerPoint, and Excel all read from this single source of truth.

use serde::{Deserialize, Serialize};

/// An sRGB colour (8 bits per channel).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn with_alpha(self, a: u8) -> Rgba {
        Rgba { r: self.r, g: self.g, b: self.b, a }
    }

    /// Parses `#RRGGBB` or `RRGGBB` (case-insensitive).
    pub fn from_hex(s: &str) -> Option<Self> {
        let h = s.trim().strip_prefix('#').unwrap_or(s.trim());
        if h.len() != 6 {
            return None;
        }
        let r = u8::from_str_radix(&h[0..2], 16).ok()?;
        let g = u8::from_str_radix(&h[2..4], 16).ok()?;
        let b = u8::from_str_radix(&h[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    /// `#RRGGBB` uppercase.
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// `RRGGBB` uppercase (PowerPoint OOXML `srgbClr`).
    pub fn hex_no_hash(self) -> String {
        format!("{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// `FFRRGGBB` uppercase (Excel `rust_xlsxwriter` / OOXML ARGB).
    pub fn xlsx_argb(self) -> String {
        format!("FF{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    /// `0xRRGGBB` u32 for `rust_xlsxwriter::Color::RGB`.
    pub const fn u32_rgb(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    /// Normalised `(r, g, b)` in `0.0..=1.0` for `printpdf`.
    pub fn pdf_f32(self) -> (f32, f32, f32) {
        (self.r as f32 / 255.0, self.g as f32 / 255.0, self.b as f32 / 255.0)
    }

    /// Linear blend between `self` (`t = 0.0`) and `other` (`t = 1.0`).
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let ch = |a: u8, b: u8| ((a as f32) * (1.0 - t) + (b as f32) * t).round().clamp(0.0, 255.0) as u8;
        Self { r: ch(self.r, other.r), g: ch(self.g, other.g), b: ch(self.b, other.b) }
    }
}

/// An sRGB colour with alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(self) -> Rgb {
        Rgb { r: self.r, g: self.g, b: self.b }
    }

    pub fn css_rgba(self) -> String {
        format!("rgba({},{},{},{:.3})", self.r, self.g, self.b, self.a as f32 / 255.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surfaces {
    /// Backdrop behind tiles and pages (cool slate).
    pub canvas: Rgb,
    /// Primary surface for tiles, cards, dialogs, and charts (charts inherit this — no off-white box).
    pub surface: Rgb,
    /// Raised menus, popovers, tooltips.
    pub surface_raised: Rgb,
    /// Sunken inputs, table headers, subtle zebra/well fills.
    pub surface_sunken: Rgb,
    /// Modal backdrop scrim.
    pub scrim: Rgba,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    pub border_subtle: Rgb,
    pub border_strong: Rgb,
    pub focus_ring: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRoles {
    pub primary: Rgb,
    pub secondary: Rgb,
    pub tertiary: Rgb,
    pub disabled: Rgb,
    pub on_brand: Rgb,
    pub link: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrandRoles {
    pub brand: Rgb,
    pub hover: Rgb,
    pub pressed: Rgb,
    pub soft: Rgb,
    pub soft_border: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusTone {
    /// Text/icon colour passing >= 4.5:1 on both `surface` and `soft`.
    pub fg: Rgb,
    /// Soft pill/badge background.
    pub soft: Rgb,
    /// Hairline border around the status pill/banner.
    pub border: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatusRoles {
    pub good: StatusTone,
    pub warn: StatusTone,
    pub bad: StatusTone,
    pub info: StatusTone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataPalette {
    /// 8 validated categorical series colours.
    pub series: [Rgb; 8],
    /// 13-step sequential ramp derived from the brand hue.
    pub sequential: [Rgb; 13],
    /// Diverging 3-stop ramp: (low/bad, neutral mid, high/good).
    pub diverging: [Rgb; 3],
    /// Muted grey for "highlight one, grey the rest" mode and "Other" buckets.
    pub deemphasis: Rgb,
    /// Target reference line colour.
    pub target: Rgb,
    /// Target band fill colour.
    pub band: Rgba,
}

/// Complete resolved colour palette for a theme in either light or dark mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub surfaces: Surfaces,
    pub lines: Lines,
    pub text: TextRoles,
    pub brand: BrandRoles,
    pub status: StatusRoles,
    pub data: DataPalette,
}

/// Type scale (Source Sans 3 for all UI and numeric columns; JetBrains Mono only for code/SQL).
pub mod type_scale {
    pub const DISPLAY: f32 = 32.0;
    pub const TITLE: f32 = 20.0;
    pub const HEADING: f32 = 16.0;
    pub const TILE_TITLE: f32 = 14.0;
    pub const BODY: f32 = 14.0;
    pub const SMALL: f32 = 13.0;
    pub const CAPTION: f32 = 12.0;
}

/// Three-tier spacing rhythm (4, 8, 12, 16, 24, 32 pt).
pub mod spacing {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
}

/// Corner radii (4 chip, 6 control, 10 tile/card/dialog, 999 pill).
pub mod radius {
    pub const CHIP: f32 = 4.0;
    pub const CONTROL: f32 = 6.0;
    pub const TILE: f32 = 10.0;
    pub const PILL: f32 = 999.0;
}

/// Stroke widths (1 px hairline, 2 px chart lines and focus ring).
pub mod stroke {
    pub const HAIRLINE: f32 = 1.0;
    pub const FOCUS: f32 = 2.0;
    pub const CHART_LINE: f32 = 2.0;
}

/// Motion durations in milliseconds (0 ms when Reduce motion is enabled).
pub mod motion {
    pub const HOVER_MS: u32 = 90;
    pub const DIALOG_MS: u32 = 120;
    pub const PANEL_MS: u32 = 150;
    pub const CHART_DRAW_MS: u32 = 250;
}

/// Validated 8-colour categorical series palette (light mode, colour-blind checked).
pub const DEFAULT_SERIES_LIGHT: [Rgb; 8] = [
    Rgb::new(0x1F, 0x5F, 0xAD), // 0: brand blue
    Rgb::new(0x0E, 0x7C, 0x66), // 1: deep teal
    Rgb::new(0xD9, 0x77, 0x06), // 2: amber
    Rgb::new(0xC2, 0x36, 0x43), // 3: crimson
    Rgb::new(0x6D, 0x4A, 0xC4), // 4: violet
    Rgb::new(0x02, 0x84, 0xC7), // 5: sky
    Rgb::new(0xA1, 0x62, 0x07), // 6: ochre
    Rgb::new(0x47, 0x55, 0x69), // 7: slate
];

/// Validated 8-colour categorical series palette (dark mode, lifted for dark tiles).
pub const DEFAULT_SERIES_DARK: [Rgb; 8] = [
    Rgb::new(0x60, 0xA5, 0xFA), // 0: sky blue
    Rgb::new(0x2D, 0xD4, 0xBF), // 1: teal
    Rgb::new(0xFB, 0xBF, 0x24), // 2: amber
    Rgb::new(0xE1, 0x3D, 0x5A), // 3: crimson-rose (tritanopia-safe vs amber)
    Rgb::new(0xA7, 0x8B, 0xFA), // 4: lavender
    Rgb::new(0x38, 0xBD, 0xF8), // 5: cyan
    Rgb::new(0xE8, 0xA3, 0x3D), // 6: gold
    Rgb::new(0x94, 0xA3, 0xB8), // 7: light slate
];
