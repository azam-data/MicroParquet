//! The chart design tokens of `docs/phase7-spec.md` (`<design_system>`): the colours, sizes and the
//! typeface. Every renderer (the egui painter, the ECharts HTML, the Excel charts) reads these
//! values, so the look is the same everywhere. `ui/theme.rs` exposes them as `Color32`/`f32`
//! tokens for the UI; they live here because the HTML and Excel renderers are in the library and
//! cannot reach the binary's theme. Any change to a colour must be re-validated with the dataviz
//! palette validator (the set is colour-vision-deficiency safe), and `tests/phase7/c0.rs` pins them.

/// One colour set: surface, inks, grid and the greys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChartInk {
    pub surface: u32,
    /// Titles and values.
    pub ink: u32,
    /// Subtitles and labels.
    pub ink2: u32,
    /// Ticks and the footnote.
    pub muted: u32,
    /// 1 px solid gridlines.
    pub grid: u32,
    /// The baseline and the zero line.
    pub baseline: u32,
    /// De-emphasised series (older curves) and "Other".
    pub deemph: u32,
}

pub const INK_LIGHT: ChartInk =
    ChartInk { surface: 0xfcfcfb, ink: 0x0b0b0b, ink2: 0x52514e, muted: 0x898781, grid: 0xe1e0d9, baseline: 0xc3c2b7, deemph: 0xc3c2b7 };
pub const INK_DARK: ChartInk =
    ChartInk { surface: 0x1a1a19, ink: 0xf0efec, ink2: 0xc3c2b7, muted: 0x898781, grid: 0x2c2c2a, baseline: 0x383835, deemph: 0x55544f };

pub fn ink(dark: bool) -> ChartInk {
    if !crate::design::is_custom_theme_active() {
        return if dark { INK_DARK } else { INK_LIGHT };
    }
    let p = crate::design::active_palette(dark);
    ChartInk {
        surface: p.surfaces.surface.u32_rgb(),
        ink: p.text.primary.u32_rgb(),
        ink2: p.text.secondary.u32_rgb(),
        muted: p.text.tertiary.u32_rgb(),
        grid: p.lines.border_subtle.u32_rgb(),
        baseline: p.lines.border_strong.u32_rgb(),
        deemph: p.data.deemphasis.u32_rgb(),
    }
}

/// Tile-matched chart surface from the single DS1 token source (eliminates the off-white box on tiles).
pub fn tile_surface(dark: bool) -> u32 {
    crate::design::active_palette(dark).surfaces.surface.u32_rgb()
}

/// The categorical slots, in fixed order, never cycled: blue, orange, aqua, yellow, magenta, green, violet, red.
pub const SLOTS: usize = 8;
pub const SERIES_LIGHT: [u32; SLOTS] = [0x2a78d6, 0xeb6834, 0x1baf7a, 0xeda100, 0xe87ba4, 0x008300, 0x6250d6, 0xe34948];
pub const SERIES_DARK: [u32; SLOTS] = [0x3987e5, 0xd95926, 0x199e70, 0xc98500, 0xd55181, 0x0ca30c, 0x9085e9, 0xe66767];
pub const SLOT_NAMES: [&str; SLOTS] = ["blue", "orange", "aqua", "yellow", "magenta", "green", "violet", "red"];

/// The eight house hues of the colour picker (Phase 8 W7), in slot order: the name, the Light shade and the Deep shade. The Base
/// shade of a hue is its palette slot (so it keeps the validated dark-mode pair); Light and Deep are fixed colours, the same in
/// both themes.
pub const HUE_NAMES: [&str; SLOTS] = ["Blue", "Orange", "Green", "Amber", "Pink", "Dark green", "Violet", "Red"];
pub const HUE_LIGHT: [u32; SLOTS] = [0x6ea5ee, 0xffa889, 0x7dd6ac, 0xffd7a0, 0xffb9d0, 0x60a95a, 0x8a86eb, 0xfe8c85];
pub const HUE_DEEP: [u32; SLOTS] = [0x014a94, 0xac3c01, 0x037952, 0xad7502, 0xac5074, 0x024e02, 0x3a2196, 0xa31921];

/// The four status colours with their names (good, warning, serious, critical).
pub const STATUS_COLOURS: [(&str, u32); 4] = [("good", STATUS_GOOD), ("warning", STATUS_WARNING), ("serious", STATUS_SERIOUS), ("critical", STATUS_CRITICAL)];

/// R8: set by the Phase 7/8 chart tests, which pin the renderers' output to the validated palette in both editions. Never set by
/// the app.
static VALIDATED_PALETTE_PINNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// R8: makes Pivotry draw with the validated palette (as MicroParquet does) until the process ends, so the chart tests that pin
/// exact colours and golden files check the renderers the same way in both editions. For tests only.
pub fn pin_validated_palette_for_tests() {
    VALIDATED_PALETTE_PINNED.store(true, std::sync::atomic::Ordering::Relaxed);
}

thread_local! {
    /// The colours of the slide deck being drawn (`with_deck_palette`).
    static DECK_PALETTE: std::cell::Cell<Option<[u32; 8]>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with the charts in a deck's eight colours, on this thread only: what a slide, its PowerPoint chart and its PDF draw with.
/// A colour picked by hand for a name, and the house colours, still come first.
pub fn with_deck_palette<R>(palette: [u32; 8], f: impl FnOnce() -> R) -> R {
    struct Back(Option<[u32; 8]>);
    impl Drop for Back {
        fn drop(&mut self) {
            DECK_PALETTE.with(|p| p.set(self.0));
        }
    }
    let _back = Back(DECK_PALETTE.with(|p| p.replace(Some(palette))));
    f()
}

/// The deck's colours while a slide is drawn.
pub fn deck_palette() -> Option<[u32; 8]> {
    DECK_PALETTE.with(|p| p.get())
}

/// Returns the series colour for `slot`: the chart's own palette (`looks::with_palette`), else the slide deck's, else the app's. MicroParquet keeps the validated 8-colour palette until a custom theme is picked; Pivotry
/// always follows its theme (R8), so its first series is the brand colour (teal by default) like the rest of the app.
pub fn series_colour(slot: usize, dark: bool) -> Option<u32> {
    if slot >= SLOTS {
        return None;
    }
    if let Some(p) = super::looks::palette_now().colours(dark) {
        return p.get(slot).copied();
    }
    if let Some(p) = deck_palette() {
        return Some(p[slot % p.len()]);
    }
    if crate::design::is_custom_theme_active() || (!crate::edition::HAS_BANKING && !VALIDATED_PALETTE_PINNED.load(std::sync::atomic::Ordering::Relaxed)) {
        let pal = crate::design::active_palette(dark);
        return Some(pal.data.series[slot].u32_rgb());
    }
    let t = if dark { &SERIES_DARK } else { &SERIES_LIGHT };
    t.get(slot).copied()
}

/// DS1.3: single-series default colour: the active theme's first chart colour, which is its brand colour unless the profile has
/// chart colours of its own.
pub fn single_series_colour(dark: bool) -> u32 {
    crate::design::active_palette(dark).data.series[0].u32_rgb()
}

/// DS1.3: "highlight one, grey the rest" mode colour selector.
pub fn highlight_series_colour(slot: usize, highlight: Option<usize>, dark: bool) -> u32 {
    let pal = crate::design::active_palette(dark);
    match highlight {
        Some(h) if h == slot => pal.brand.brand.u32_rgb(),
        Some(_) => pal.data.deemphasis.u32_rgb(),
        None => series_colour(slot % SLOTS, dark).unwrap_or_else(|| pal.brand.brand.u32_rgb()),
    }
}

/// The sequential ramp for heatmaps: one hue (blue), 13 steps.
pub const SEQUENTIAL: [u32; 13] =
    [0xcde2fb, 0xb7d3f6, 0x9ec5f4, 0x86b6ef, 0x6da7ec, 0x5598e7, 0x3987e5, 0x2a78d6, 0x256abf, 0x1c5cab, 0x184f95, 0x104281, 0x0d366b];
/// Heatmap cell text is white from this step (0-based: step 7 is `#3987e5`) and darker, ink below.
pub const SEQUENTIAL_WHITE_TEXT_FROM: usize = 6;

/// The sequential step for a value's rank (0 = the lowest value, 12 = the highest) in each theme.
/// Light: low is the lightest step, high the darkest. Dark: low is the darkest step (nearest the
/// surface), high the lightest, so the eye still goes to the large values.
pub fn sequential_index(rank: usize, dark: bool) -> usize {
    let top = SEQUENTIAL.len() - 1;
    let r = rank.min(top);
    if dark {
        top - r
    } else {
        r
    }
}

/// The fill colour of a rank in a theme.
/// The fill of a heatmap cell that is zero or missing: near the surface, so the ramp stands for values above zero only.
/// Light: the gridline colour; dark: `#2c2c2a` (the dark gridline colour). The text on it is the muted ink.
pub const HEAT_NEUTRAL_LIGHT: u32 = 0xe1e0d9;
pub const HEAT_NEUTRAL_DARK: u32 = 0x2c2c2a;
pub fn heat_neutral(dark: bool) -> u32 {
    if !crate::design::is_custom_theme_active() {
        return if dark { HEAT_NEUTRAL_DARK } else { HEAT_NEUTRAL_LIGHT };
    }
    crate::design::active_palette(dark).lines.border_subtle.u32_rgb()
}
/// The text colour on a neutral cell.
pub fn heat_neutral_text(dark: bool) -> u32 {
    ink(dark).muted
}

pub fn sequential_colour(rank: usize, dark: bool) -> u32 {
    if !crate::design::is_custom_theme_active() {
        return SEQUENTIAL[sequential_index(rank, dark)];
    }
    let pal = crate::design::active_palette(dark);
    pal.data.sequential[sequential_index(rank, dark)].u32_rgb()
}

/// Whether the cell text on that fill is white (the fill's step is 7 or darker), in either theme.
pub fn sequential_text_white(rank: usize, dark: bool) -> bool {
    sequential_index(rank, dark) >= SEQUENTIAL_WHITE_TEXT_FROM
}

/// Diverging: positive is blue, negative is red; the zero or midpoint is grey, never a hue.
pub const DIVERGING_POSITIVE: u32 = 0x2a78d6;
pub const DIVERGING_NEGATIVE: u32 = 0xe34948;
pub const DIVERGING_ZERO: u32 = 0xc3c2b7;

/// The colour of a signed bar: brand above zero, bad below, de-emphasis grey for an exact zero.
pub fn diverging_colour(v: f64) -> u32 {
    if !crate::design::is_custom_theme_active() {
        return if v == 0.0 {
            DIVERGING_ZERO
        } else if v < 0.0 {
            DIVERGING_NEGATIVE
        } else {
            DIVERGING_POSITIVE
        };
    }
    let pal = crate::design::active_palette(false);
    if v == 0.0 {
        pal.data.deemphasis.u32_rgb()
    } else if v < 0.0 {
        pal.status.bad.fg.u32_rgb()
    } else {
        pal.brand.brand.u32_rgb()
    }
}

/// Status colours: reserved, never a series colour, always shown with a text label.
pub const STATUS_GOOD: u32 = 0x0ca30c;
pub const STATUS_WARNING: u32 = 0xfab219;
pub const STATUS_SERIOUS: u32 = 0xec835a;
pub const STATUS_CRITICAL: u32 = 0xd03b3b;
/// A target line: neither good nor bad (Phase 12).
pub const STATUS_NEUTRAL: u32 = 0x6b6a65;

/// Waterfall totals (start and end bars), as in the reference rendering `02_nii_bridge.png`.
pub const WATERFALL_START: u32 = 0x52514e;
pub const WATERFALL_END: u32 = 0x0d366b;

/// `0xRRGGBB` as "#rrggbb" (HTML and Excel).
pub fn hex_text(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xFF_FFFF)
}

// ---- typeface and sizes (pt) ----
/// Single quotes: ECharts writes this into `style="..."` attributes of an SVG, where double quotes break the XML.
pub const FONT_HTML: &str = "'Source Sans 3', 'Segoe UI', system-ui, sans-serif";
pub const FONT_EXCEL: &str = "Segoe UI";
pub const TITLE_PT: f32 = 15.0;
pub const SUBTITLE_PT: f32 = 11.0;
pub const TICK_PT: f32 = 10.0;
pub const LABEL_PT: f32 = 10.0;
pub const DATA_LABEL_PT: f32 = 9.5;
pub const FOOTNOTE_PT: f32 = 9.0;

// ---- marks (px) ----
/// Bars never fill their band: at most this thick.
pub const BAR_MAX_PX: f32 = 24.0;
/// The widest stacked bar when its segments carry labels inside them (Phase 8 W11): a label needs the room.
pub const BAR_MAX_PX_LABELLED: f32 = 48.0;
/// The rounded data-end of a bar (square at the baseline).
pub const BAR_RADIUS_PX: f32 = 4.0;
/// The gap between stacked segments and touching bars, in the surface colour.
pub const SEGMENT_GAP_PX: f32 = 2.0;
pub const LINE_PX: f32 = 2.0;
pub const MARKER_PX: f32 = 8.0;
pub const MARKER_RING_PX: f32 = 2.0;
/// The fill under an area, as a share of the series colour's opacity.
pub const AREA_OPACITY: f32 = 0.10;
/// The fill of a stacked area layer (a 2 px line of the full colour runs along its top).
pub const STACKED_AREA_OPACITY: f32 = 0.35;
pub const GRID_PX: f32 = 1.0;
/// Every bar and waterfall step is at least this tall, so a small value is still a visible mark.
pub const MIN_BAR_PX: f32 = 2.0;
pub const REFERENCE_LINE_PX: f32 = 1.5;
/// Heatmap cell corner radius and the surface gap between cells (owner decision, Session A review).
pub const HEAT_RADIUS_PX: f32 = 2.0;
pub const HEAT_GAP_PX: f32 = 2.0;
/// Padding around the plot, as a share of the chart.
pub const PADDING_SHARE: f32 = 0.03;
/// No element closer than this to another.
pub const MIN_SPACE_PX: f32 = 8.0;
/// The hit target of a mark is larger than the mark by this much on each side.
pub const HIT_SLOP_PX: f32 = 6.0;

// ---- data limits (conventions) ----
/// At most this many points per series; above it a scatter shows a sample and a line asks for an aggregation.
pub const MAX_POINTS: usize = 5_000;
/// More bars or columns than this cannot be read side by side: the chart asks for Top N or a filter instead.
pub const MAX_BARS: usize = 60;
/// The same for the columns of a heatmap.
pub const MAX_HEAT_COLUMNS: usize = 40;
/// Small multiples: at most this many panels.
pub const MAX_FACETS: usize = 12;
/// Linked panels: at most this many.
pub const MAX_PANELS: usize = 3;
/// Scatter, bubble and small-multiple colour series are capped at this many.
pub const MAX_SCATTER_SERIES: usize = 3;

/// Writes the change symbol as a delta sign: "dEVE" becomes "ΔEVE" and "dNII" "ΔNII" (whole words only),
/// in every renderer (titles, axes, tooltips, HTML, Excel).
pub fn delta(text: &str) -> String {
    if !text.contains("dEVE") && !text.contains("dNII") {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 2);
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..chars.len().min(i + 4)].iter().collect();
        let before_ok = i == 0 || !chars[i - 1].is_alphanumeric();
        let after = chars.get(i + 4).copied();
        let after_ok = after.map_or(true, |c| !c.is_alphanumeric());
        if before_ok && after_ok && (rest == "dEVE" || rest == "dNII") {
            out.push('\u{394}');
            out.push_str(&rest[1..]);
            i += 4;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// The true minus sign (U+2212) for a hyphen written before a number: "-10.5%" becomes "−10.5%".
/// A hyphen inside a word or between digits ("Mar-24", "2024-01-31") is left alone.
pub fn minus(text: &str) -> String {
    if !text.contains('-') {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 2);
    for (i, &c) in chars.iter().enumerate() {
        let next_digit = chars.get(i + 1).map_or(false, |n| n.is_ascii_digit() || (*n == '.' && chars.get(i + 2).map_or(false, |d| d.is_ascii_digit())));
        let prev_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        if c == '-' && next_digit && !prev_word {
            out.push('\u{2212}');
        } else {
            out.push(c);
        }
    }
    out
}

/// The first hyphen written before a digit that should be a true minus, if any (for tests).
pub fn find_hyphen_minus(text: &str) -> Option<String> {
    let m = minus(text);
    if m == text {
        return None;
    }
    let pos = text.chars().zip(m.chars()).position(|(a, b)| a != b)?;
    let lo = pos.saturating_sub(12);
    Some(text.chars().skip(lo).take(30).collect())
}

/// Every chart string goes through this: the delta sign for "dEVE"/"dNII" and the true minus sign.
pub fn tidy(text: &str) -> String {
    singular_row(&minus(&delta(text)))
}

/// "1 rows" is "1 row"; every other count keeps "rows".
fn singular_row(text: &str) -> String {
    if !text.contains("1 rows") {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let pat: Vec<char> = "1 rows".chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let hit = chars[i..].starts_with(&pat) && (i == 0 || !(chars[i - 1].is_ascii_digit() || chars[i - 1] == ',' || chars[i - 1] == '.'));
        if hit {
            out.push_str("1 row");
            i += pat.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

// ----------------------------------------------------------------------------------------------- text size

thread_local! {
    static TEXT_SCALE: std::cell::Cell<f32> = const { std::cell::Cell::new(1.0) };
}

/// The factor of the chart being drawn on this thread (the Text size setting): 1.0 unless inside `with_text_scale`.
pub fn text_scale() -> f32 {
    TEXT_SCALE.with(|c| c.get())
}

/// Runs `f` with the chart text size scaled: value labels, axis ticks, axis names and the legend (titles keep their size).
pub fn with_text_scale<R>(scale: f32, f: impl FnOnce() -> R) -> R {
    struct Restore(f32);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEXT_SCALE.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(TEXT_SCALE.with(|c| c.replace(scale)));
    f()
}

thread_local! {
    static VIEW_BOX_W: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

/// The largest factor a view box grows chart text by (a very wide chart keeps readable, not huge, text).
pub const VIEW_BOX_MAX: f32 = 1.6;

/// The width of the drawing a chart's text is sized for on this thread (0 = none): the v6 prototype draws a Visuals chart as
/// an SVG of 780 × 380 scaled to its card, so its text grows with the card.
pub fn view_box_w() -> f32 {
    VIEW_BOX_W.with(|c| c.get())
}

/// Runs `f` with charts' text sized as in a drawing `w` wide scaled to the chart (v6 V2).
pub fn with_view_box<R>(w: f32, f: impl FnOnce() -> R) -> R {
    struct Restore(f32);
    impl Drop for Restore {
        fn drop(&mut self) {
            VIEW_BOX_W.with(|c| c.set(self.0));
        }
    }
    let _restore = Restore(VIEW_BOX_W.with(|c| c.replace(w)));
    f()
}

/// The text factor of a chart `width` wide: 1 unless inside `with_view_box`, then its width against the view box's (never
/// smaller than 1, at most `VIEW_BOX_MAX`).
pub fn view_box_factor(width: f32) -> f32 {
    let vb = view_box_w();
    if vb > 0.0 && width.is_finite() {
        (width / vb).clamp(1.0, VIEW_BOX_MAX)
    } else {
        1.0
    }
}

/// Axis tick text, scaled by the Text size setting.
pub fn tick_pt() -> f32 {
    TICK_PT * text_scale()
}
/// Value labels, scaled.
pub fn data_label_pt() -> f32 {
    DATA_LABEL_PT * text_scale()
}
/// Axis names, the legend, direct labels and reference-line text, scaled.
pub fn label_pt() -> f32 {
    LABEL_PT * text_scale()
}

// ---- R20: long category names on a short chart ----
/// The plot keeps at least this height; angled category names are shortened ("…") to leave it.
pub const MIN_PLOT_PX: f32 = 60.0;
/// Shortened angled names take at most this share of the chart's height.
pub const CAT_LABEL_MAX_SHARE: f32 = 0.4;

/// v6 Q3: the sizes and colours of the Visuals page's charts, from `renderChartSvg` in the v6 prototype (Pivotry-v6.html). The
/// chart is laid out in the prototype's view box (`VIEW_W` × `VIEW_H`, its SVG units) and scaled to the card, as the browser
/// scales the SVG; every size below is in those units.
pub mod proto {
    /// `renderChartSvg(vis, items, 780, 380)`: the view box of the Visuals card.
    pub const VIEW_W: f32 = 780.0;
    pub const VIEW_H: f32 = 380.0;
    /// The narrowest view, as a share of the width; a narrower card makes the view taller.
    pub const VIEW_MIN: f32 = 0.55;
    /// `TEAL_PALETTE`: one colour per bar or slice, in order.
    pub const TEAL: [u32; 8] = [0x0F766E, 0x14B8A6, 0x0D9488, 0x2DD4BF, 0x115E59, 0x0E7490, 0x5EEAD4, 0x134E4A];
    /// `txtCol`: '#334155' light, '#CBD5E1' dark.
    pub const TEXT_LIGHT: u32 = 0x334155;
    pub const TEXT_DARK: u32 = 0xCBD5E1;
    /// `gridCol`: '#E2E8F0' light, '#243040' dark.
    pub const GRID_LIGHT: u32 = 0xE2E8F0;
    pub const GRID_DARK: u32 = 0x243040;
    /// `lineCol`: the combo line, '#0F172A' light, '#F1F5F9' dark.
    pub const LINE_LIGHT: u32 = 0x0F172A;
    pub const LINE_DARK: u32 = 0xF1F5F9;
    /// The fill of the line's ring markers and the slice gaps: '#FFFFFF' light, '#111923' dark.
    pub const SURFACE_LIGHT: u32 = 0xFFFFFF;
    pub const SURFACE_DARK: u32 = 0x111923;
    /// `getCol` with a Highlight Focus: every other bar '#CBD5E1' light, '#334155' dark.
    pub const DIM_LIGHT: u32 = 0xCBD5E1;
    pub const DIM_DARK: u32 = 0x334155;
    /// The reference line and the callout's border: '#0F766E'; the callout's text '#0F766E' / '#2DD4BF' dark, its fill
    /// '#F0FDFA' / '#172230' dark.
    pub const ACCENT: u32 = 0x0F766E;
    pub const CALLOUT_TEXT_DARK: u32 = 0x2DD4BF;
    pub const CALLOUT_FILL_LIGHT: u32 = 0xF0FDFA;
    pub const CALLOUT_FILL_DARK: u32 = 0x172230;
    /// Column, Combo, Line, Waterfall: `padL = 62, padR = 56 (combo) or 24, padT = 28, padB = 52`.
    pub const PAD_L: f32 = 62.0;
    pub const PAD_R: f32 = 24.0;
    pub const PAD_R_COMBO: f32 = 56.0;
    pub const PAD_T: f32 = 28.0;
    pub const PAD_B: f32 = 52.0;
    /// The value axis runs to 1.15 × the largest value (1.12 on horizontal bars).
    pub const HEADROOM: f64 = 1.15;
    /// On a slide a combo's bars leave this much room for its line and the line's values.
    pub const COMBO_ROOM: f64 = 1.35;
    pub const HEADROOM_BAR: f64 = 1.12;
    /// `barW = Math.min(48, stepX * 0.56)`, `rx="4"`, at least 3 high.
    pub const BAR_MAX_W: f32 = 48.0;
    pub const BAR_FILL: f32 = 0.56;
    pub const BAR_RADIUS: f32 = 4.0;
    pub const BAR_MIN_H: f32 = 3.0;
    /// Text sizes: ticks 10, categories and bar values 10.5 (600), line values 10 (600), the reference line 10.
    pub const TICK_PT: f32 = 10.0;
    pub const CATEGORY_PT: f32 = 10.5;
    pub const BAR_LABEL_PT: f32 = 10.5;
    pub const LINE_LABEL_PT: f32 = 10.0;
    pub const HIDDEN_PT: f32 = 9.5;
    /// The tick text sits 8 left of the plot (`padL - 8`); the right axis 8 right of it; categories 16 under the plot.
    pub const TICK_GAP: f32 = 8.0;
    pub const CATEGORY_DY: f32 = 16.0;
    /// Grid lines: `stroke-dasharray="3 3"`, the bottom one solid.
    pub const GRID_DASH: f32 = 3.0;
    /// The line: `stroke-width="2.4"`; its markers `r="4"` with a 2-wide ring.
    pub const LINE_W: f32 = 2.4;
    pub const MARKER_R: f32 = 4.0;
    pub const MARKER_RING: f32 = 2.0;
    /// The reference line: `stroke-width="1.5" stroke-dasharray="5 4"`.
    pub const REF_W: f32 = 1.5;
    pub const REF_DASH: f32 = 5.0;
    pub const REF_GAP: f32 = 4.0;
    /// The trend: '#14B8A6', `stroke-width="1.8" stroke-dasharray="6 3"`.
    pub const TREND: u32 = 0x14B8A6;
    pub const TREND_W: f32 = 1.8;
    pub const TREND_DASH: f32 = 6.0;
    pub const TREND_GAP: f32 = 3.0;
    /// A bullet's band: 3 above and below the bar, `opacity="0.55"`; its target tick: 4 above and below, 2.5 wide.
    pub const BULLET_BAND: f32 = 3.0;
    pub const BULLET_BAND_ALPHA: u8 = 140;
    pub const BULLET_TICK: f32 = 4.0;
    pub const BULLET_TICK_W: f32 = 2.5;
    /// The callout box: 10 in from the plot, 4 down, 22 high, `rx="6"`, text 10.5 (600).
    pub const CALLOUT_H: f32 = 22.0;
    pub const CALLOUT_PT: f32 = 10.5;
    /// Donut: centre at 37% of the width, radius 0.34 × the smaller side, hole 0.58 of it, 2-wide gaps; the legend at 67%,
    /// from 42 down, a row every 26, a 10 × 10 swatch (`rx="2.5"`), text 11; "Total" 11 over the total 15 (700).
    pub const DONUT_CX: f32 = 0.37;
    pub const DONUT_R: f32 = 0.34;
    pub const DONUT_HOLE: f32 = 0.58;
    pub const DONUT_GAP: f32 = 2.0;
    /// Not in the prototype: the most of the room beside its centre a half donut takes, and how far out a pie's shares stand.
    pub const HALF_DONUT_W: f32 = 0.86;
    pub const PIE_SHARE_AT: f32 = 0.66;
    pub const LEGEND_X: f32 = 0.67;
    pub const LEGEND_TOP: f32 = 42.0;
    pub const LEGEND_ROW: f32 = 26.0;
    pub const LEGEND_SWATCH: f32 = 10.0;
    pub const LEGEND_PT: f32 = 11.0;
    pub const TOTAL_WORD_PT: f32 = 11.0;
    pub const TOTAL_PT: f32 = 15.0;
    /// Horizontal bars and bullets: `padL = 135, padR = 76, padT = 18, padB = 22`, bars at most 28 high (62% of a row), text 11.
    pub const HBAR_PAD_L: f32 = 135.0;
    pub const HBAR_PAD_R: f32 = 76.0;
    pub const HBAR_PAD_T: f32 = 18.0;
    pub const HBAR_PAD_B: f32 = 22.0;
    pub const HBAR_MAX_H: f32 = 28.0;
    pub const HBAR_FILL: f32 = 0.62;
    pub const HBAR_PT: f32 = 11.0;
    /// Treemap: 16 in, tiles 4 apart, `rx="6"`, 90% opaque, name 11.5 (600) and value 11 in white when the tile is over 64 × 34.
    pub const TREE_PAD: f32 = 16.0;
    pub const TREE_GAP: f32 = 4.0;
    pub const TREE_RADIUS: f32 = 6.0;
    pub const TREE_NAME_PT: f32 = 11.5;
    pub const TREE_VALUE_PT: f32 = 11.0;
    /// Dense Analytical: 88% text and bars of 36 at most; Editorial Minimal: a 1.8 line. (The prototype names the presets only.)
    pub const DENSE_TEXT: f32 = 0.88;
    pub const DENSE_BAR_MAX_W: f32 = 36.0;
    pub const DENSE_BAR_FILL: f32 = 0.46;
    pub const MINIMAL_LINE_W: f32 = 1.8;
}
