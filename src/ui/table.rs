//! Screen module `table` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use micro_parquet::summary::{default_spec_for, format_summary_value};

#[path = "nested_grid.rs"]
pub(crate) mod nested_grid;

/// Text widths measured with the fonts egui has loaded.
struct EguiMetrics<'a> {
    ctx: &'a egui::Context,
    /// Cells of this column are drawn in the mono font (numbers, dates, IDs).
    mono_cells: bool,
}

impl EguiMetrics<'_> {
    fn width(&self, text: &str, font: egui::FontId) -> f32 {
        self.ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE).size().x)
    }
}

impl micro_parquet::table_layout::FontMetrics for EguiMetrics<'_> {
    fn header(&self, text: &str) -> f32 {
        self.width(text, egui::FontId::new(theme::TEXT_BASE, theme::family_bold()))
    }
    fn selector(&self, text: &str) -> f32 {
        self.width(text, egui::FontId::new(theme::TEXT_LABEL, theme::family_semibold()))
    }
    fn summary(&self, text: &str) -> f32 {
        self.width(text, egui::FontId::new(theme::TEXT_MONO, theme::family_mono_semibold()))
    }
    fn cell(&self, text: &str) -> f32 {
        if self.mono_cells {
            self.width(text, egui::FontId::new(theme::TEXT_MONO, egui::FontFamily::Monospace))
        } else {
            self.width(text, egui::FontId::new(theme::TEXT_BASE, egui::FontFamily::Proportional))
        }
    }
}

/// What a column's type badge shows (the prototype's `badge`): 1.2 for decimals, 123 for whole numbers, the calendar for dates,
/// the clock for Time and Duration, T/F for yes/no, otherwise ABC.
enum TypeBadge {
    Words(&'static str),
    Calendar,
    Clock,
}

fn type_badge(dt: &polars::prelude::DataType) -> TypeBadge {
    use polars::prelude::DataType as D;
    match dt {
        D::Float32 | D::Float64 | D::Decimal(..) => TypeBadge::Words("1.2"),
        d if d.is_integer() => TypeBadge::Words("123"),
        D::Date | D::Datetime(..) => TypeBadge::Calendar,
        D::Time | D::Duration(..) => TypeBadge::Clock,
        D::Boolean => TypeBadge::Words("T/F"),
        _ => TypeBadge::Words("ABC"),
    }
}

/// The badge's words, or None for the calendar picture (read by the tests).
#[cfg(test)]
pub(crate) fn type_badge_for_test(dt: &polars::prelude::DataType) -> Option<&'static str> {
    match type_badge(dt) {
        TypeBadge::Words(w) => Some(w),
        TypeBadge::Calendar | TypeBadge::Clock => None,
    }
}

/// The badge's width with its own side padding and the gap after it (the v6 grid uses the prototype's `px-1` and `gap-1.5`).
pub(crate) fn type_badge_width_sized(ctx: &egui::Context, dt: &polars::prelude::DataType, pad_x: f32, gap: f32, size: f32) -> f32 {
    let inner_w = match type_badge(dt) {
        TypeBadge::Words(w) => ctx.fonts_mut(|f| f.layout_no_wrap(w.to_owned(), egui::FontId::monospace(size), egui::Color32::WHITE).size().x),
        TypeBadge::Calendar | TypeBadge::Clock => crate::ui::emoji::width(size),
    };
    inner_w + 2.0 * pad_x + 2.0 + gap
}

/// Draws the badge at the cell's current position (a 1 px border, 4 px corners, 9.5 px mono text) and takes its room.
pub(crate) fn paint_type_badge(ui: &mut egui::Ui, dt: &polars::prelude::DataType, tk: &theme::Tokens) {
    paint_type_badge_sized(ui, dt, tk, theme::TYPE_BADGE_PAD_X, theme::TYPE_BADGE_GAP, theme::TYPE_BADGE_TEXT);
}

/// [`paint_type_badge`] with its own side padding and the gap after it.
pub(crate) fn paint_type_badge_sized(ui: &mut egui::Ui, dt: &polars::prelude::DataType, tk: &theme::Tokens, pad_x: f32, gap: f32, size: f32) -> egui::Rect {
    let (inner_w, words) = match type_badge(dt) {
        TypeBadge::Words(w) => (ui.fonts_mut(|f| f.layout_no_wrap(w.to_owned(), egui::FontId::monospace(size), tk.muted).size().x), Some(w)),
        TypeBadge::Calendar | TypeBadge::Clock => (crate::ui::emoji::width(size), None),
    };
    let h = size * theme::TYPE_BADGE_LINE + 2.0;
    let (r, _) = ui.allocate_exact_size(egui::vec2(inner_w + 2.0 * pad_x + 2.0, h), egui::Sense::hover());
    ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::TYPE_BADGE_RADIUS), tk.surface, theme::line(tk.border), egui::StrokeKind::Middle);
    match words {
        Some(w) => {
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, w, egui::FontId::monospace(size), tk.muted);
        }
        None => {
            let ch = if matches!(type_badge(dt), TypeBadge::Clock) { crate::ui::emoji::CLOCK } else { crate::ui::emoji::CALENDAR };
            crate::ui::emoji::paint(ui, ch, r.shrink2(egui::vec2(pad_x + 1.0, 1.0)));
        }
    }
    ui.add_space(gap);
    r
}

/// Where one cell of the grid's heading block was laid out and what it may paint (tests check that
/// neither leaves the table's frame).
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct CellRect {
    pub layout: egui::Rect,
    pub clip: egui::Rect,
}

/// What the grid drew in its last frame: its frame, and the name, selector and summary cells of
/// its heading block, one of each per column.
#[derive(Clone, Debug, Default)]
pub struct GridReport {
    pub frame: Option<egui::Rect>,
    pub header: Vec<(String, CellRect)>,
    pub selector: Vec<(String, CellRect)>,
    pub summary: Vec<(String, CellRect)>,
}

/// The report of the grid drawn for `tab_id` in the last frame.
#[cfg(test)]
pub fn grid_report(ctx: &egui::Context, tab_id: u64) -> Option<GridReport> {
    ctx.data(|d| d.get_temp::<GridReport>(egui::Id::unique(("grid_report", tab_id))))
}

/// Asks the grid of `tab_id` to scroll sideways to `x` in its next frame.
#[cfg(test)]
pub fn request_grid_scroll(ctx: &egui::Context, tab_id: u64, x: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("grid_scroll_x", tab_id)), x));
}

/// Asks the grid of `tab_id` to scroll its rows to `y` in its next frame (the heading block stays).
#[cfg(test)]
pub fn request_grid_scroll_y(ctx: &egui::Context, tab_id: u64, y: f32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("grid_scroll_y", tab_id)), y));
}

/// The summary row's data for the grid: the computed cells and the user's choices.
pub struct SummaryView<'a> {
    pub cells: &'a [micro_parquet::summary::SummaryCell],
    pub overrides: &'a HashMap<String, SummarySpec>,
    /// The summary job failed: the reason (every chosen summary shows "—").
    pub error: Option<&'a str>,
    /// The pinned control column: the default weight of rate-like columns.
    pub control_col: Option<&'a str>,
}

/// The text of one column's summary band and its hover text. `on` = a summary is chosen.
pub fn summary_band_text(
    sv: &SummaryView,
    name: &str,
    on: bool,
    spec_fmt: Option<&ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    decimals: usize,
) -> (String, Option<String>) {
    if let Some(e) = sv.error {
        return if on {
            ("\u{2014}".to_string(), Some(format!("The summary row could not be computed: {}", e)))
        } else {
            (String::new(), None)
        };
    }
    match sv.cells.iter().find(|x| x.column == name) {
        Some(cell) if cell.agg != SummaryAgg::None => (
            format_summary_value(cell, spec_fmt, num_format, decimals),
            cell.note.clone(),
        ),
        Some(_) => (String::new(), None),
        None if on && sv.cells.is_empty() => ("\u{2026}".to_string(), None),
        None => (String::new(), None),
    }
}

/// What the user did in the grid's header.
pub enum GridAction {
    /// Chose a summary (or its weight column) in the selector row.
    SetSummary(String, SummarySpec),
    /// Clicked the header: select the column.
    Select(String),
    /// Chose a sort from the header menu: (column, highest first, add as a further level).
    Sort(String, bool, bool),
    ClearSort,
    /// Right-click menu: copy the page's rows (K4).
    Copy(micro_parquet::exporters::CopyKind),
    /// Double-click or right-click on a value cell of a pivot: the rows behind it (Phase 8 W6). The row of the whole
    /// table (not of the page) and the heading of the column.
    ShowRows(usize, String),
    /// Pressed ▸ or ▾ on a pivot's group line: the group, by its Rows values from the outermost.
    Fold(Vec<Option<String>>),
}

/// The copy entries of the grid's right-click menus (header and cells).
pub(crate) fn copy_menu_items(ui: &mut egui::Ui, action: &mut Option<GridAction>) {
    use micro_parquet::exporters::CopyKind;
    for (label, kind, tip) in [
        ("Copy", CopyKind::Plain, "Plain numbers in the unit shown, the unit in the header, tab-separated (Ctrl+C)"),
        ("Copy as shown", CopyKind::AsShown, "The text of the cells, with thousands separators and units"),
        ("Copy raw (BDT)", CopyKind::Raw, "The stored numbers, unscaled"),
    ] {
        if ui.button(label).on_hover_text(tip).clicked() {
            *action = Some(GridAction::Copy(kind));
            ui.close();
        }
    }
}

/// How a column's cells are drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CellKind {
    /// Numbers: right-aligned, mono.
    Number,
    /// Dates and number-like text (codes, references): left-aligned, mono.
    MonoText,
    /// Everything else: left-aligned, Source Sans 3.
    Text,
}

/// Mono (JetBrains Mono) is chosen by what a column holds, not by what it is called: Float, Int
/// and Date columns, and Text columns whose sampled values contain only digits, '-', '/', '.'
/// and spaces. All other text is Source Sans 3.
pub(crate) fn cell_kind(c: &polars::prelude::Series) -> CellKind {
    let dt = c.dtype();
    if dt.is_numeric() {
        CellKind::Number
    } else if dt.is_temporal() {
        CellKind::MonoText
    } else if let Ok(ca) = c.str() {
        let sample = (0..ca.len().min(micro_parquet::table_layout::SAMPLE_ROWS)).map(|i| ca.get(i));
        if micro_parquet::table_layout::text_column_is_mono(sample) {
            CellKind::MonoText
        } else {
            CellKind::Text
        }
    } else {
        CellKind::Text
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellVisual {
    Value,
    Null,
    Blank,
}

/// The text of one cell, as the grid shows it, plus its visual state (Value / Null / Blank).
fn cell_text_and_state(
    c: &polars::prelude::Series,
    r_idx: usize,
    col_formats: &HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    global_decimals: usize,
) -> (String, CellVisual) {
    // R13: the words come from the one function the Report studio's data tables print with
    let text = micro_parquet::models::grid_cell_text(c, r_idx, col_formats, num_format, global_decimals);
    match (c.get(r_idx), text) {
        (Ok(AnyValue::Null), _) | (_, None) => (theme::BLANK_CELL.to_string(), CellVisual::Null),
        (Ok(AnyValue::String(s)), Some(t)) if s.is_empty() => (t, CellVisual::Blank),
        (Err(_), Some(t)) => (t, CellVisual::Blank),
        (_, Some(t)) => (t, CellVisual::Value),
    }
}

/// DS3.2 / DS5.1: Visible-window cell string cache so scrolling/idle table frames avoid re-formatting every visible cell.
pub(crate) fn cached_cell_text(
    c: &polars::prelude::Series,
    r_idx: usize,
    col_formats: &HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    global_decimals: usize,
) -> (std::sync::Arc<str>, CellVisual) {
    use std::cell::RefCell;
    use std::collections::hash_map::DefaultHasher;
    use std::fmt::Write as _;
    use std::hash::{Hash, Hasher};

    thread_local! {
        static CACHE: RefCell<HashMap<(usize, usize, u64), (std::sync::Arc<str>, CellVisual)>> = RefCell::new(HashMap::new());
    }

    let series_id = c.as_ref() as *const dyn polars::series::SeriesTrait as *const () as usize;
    let mut h = DefaultHasher::new();
    c.len().hash(&mut h);
    c.name().as_str().hash(&mut h);
    global_decimals.hash(&mut h);
    struct Hw<'a>(&'a mut DefaultHasher);
    impl std::fmt::Write for Hw<'_> {
        fn write_str(&mut self, s: &str) -> std::fmt::Result {
            self.0.write(s.as_bytes());
            Ok(())
        }
    }
    let _ = write!(Hw(&mut h), "{:?}|{:?}", num_format, col_formats.get(c.name().as_str()));
    let key = (series_id, r_idx, h.finish());

    CACHE.with(|cache| {
        if let Some(hit) = cache.borrow().get(&key) {
            return hit.clone();
        }
        let (txt, state) = cell_text_and_state(c, r_idx, col_formats, num_format, global_decimals);
        let entry: (std::sync::Arc<str>, CellVisual) = (std::sync::Arc::from(txt), state);
        let mut map = cache.borrow_mut();
        if map.len() > 4096 {
            map.clear();
        }
        map.insert(key, entry.clone());
        entry
    })
}

fn cell_text(
    c: &polars::prelude::Series,
    r_idx: usize,
    col_formats: &HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    global_decimals: usize,
) -> String {
    cached_cell_text(c, r_idx, col_formats, num_format, global_decimals).0.to_string()
}

/// The summary choice shown for a column: the user's, else the default for its type.
pub(crate) fn effective_spec(c: &polars::prelude::Series, sv: &SummaryView) -> SummarySpec {
    sv.overrides
        .get(c.name().as_str())
        .cloned()
        .unwrap_or_else(|| default_spec_for(c.dtype(), c.name().as_str(), sv.control_col))
}

/// The selector (a small menu button) and the dark summary value under one column.
#[allow(clippy::too_many_arguments)]
fn draw_summary_cell(
    ui: &mut egui::Ui,
    c: &polars::prelude::Series,
    kind: CellKind,
    sv: &SummaryView,
    sel_rect: egui::Rect,
    band_rect: egui::Rect,
    tk: &theme::Tokens,
    spec_fmt: Option<&ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    decimals: usize,
    weight_guess: Option<&str>,
    action: &mut Option<GridAction>,
) {
    let name = c.name().to_string();
    let spec = effective_spec(c, sv);
    // selector row background and the selector chip
    ui.painter().rect_filled(sel_rect, 0.0, tk.bg);
    ui.painter().hline(sel_rect.x_range(), sel_rect.top() + 0.5, theme::line(tk.border));
    let on = spec.agg != SummaryAgg::None;
    let (fg, bg, stroke) = if on {
        (tk.selector_on_fg, tk.selector_on_bg, tk.selector_on_border)
    } else {
        (tk.selector_off_fg, egui::Color32::TRANSPARENT, tk.border)
    };
    let inner = sel_rect.shrink2(theme::SELECTOR_INSET);
    let layout = if kind == CellKind::Number {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| {
        ui.spacing_mut().button_padding = theme::SELECTOR_BTN_PAD;
        ui.visuals_mut().widgets.inactive.weak_bg_fill = bg;
        ui.visuals_mut().widgets.inactive.bg_stroke = theme::line(stroke);
        ui.visuals_mut().widgets.inactive.corner_radius = egui::epaint::CornerRadiusF32::same(theme::RADIUS_SMALL).into();
        let label = format!("{} {}", spec.agg.label(), theme::ph::CARET_DOWN);
        crate::ui::kit::overlays::menu_button(ui, theme::semibold(label).size(theme::TEXT_LABEL).color(fg), |ui| {
            let numeric = c.dtype().is_numeric();
            for agg in SummaryAgg::all() {
                let needs_numbers = matches!(agg, SummaryAgg::Sum | SummaryAgg::Average | SummaryAgg::WeightedAvg);
                let enabled = !needs_numbers || numeric;
                let resp = ui.add_enabled(enabled, egui::Button::selectable(spec.agg == *agg, agg.label()));
                let resp = if enabled { resp } else { resp.on_disabled_hover_text(format!("{} needs a number column.", agg.label())) };
                if resp.clicked() {
                    let mut next = SummarySpec { agg: *agg, weight_col: spec.weight_col.clone() };
                    if *agg == SummaryAgg::WeightedAvg && next.weight_col.is_none() {
                        // weights are usually balances: the first column named like one
                        next.weight_col = weight_guess.filter(|w| *w != name).map(str::to_string);
                    }
                    *action = Some(GridAction::SetSummary(name.clone(), next));
                    ui.close();
                }
            }
        });
    });

    // summary band
    ui.painter().rect_filled(band_rect, 0.0, tk.summary_bg);
    ui.painter().vline(band_rect.right() - 0.5, band_rect.y_range(), theme::line(tk.summary_divider));
    let (text, note) = summary_band_text(sv, &name, on, spec_fmt, num_format, decimals);
    let layout = if kind == CellKind::Number {
        egui::Layout::right_to_left(egui::Align::Center)
    } else {
        egui::Layout::left_to_right(egui::Align::Center)
    };
    let inner = band_rect.shrink2(theme::BAND_INSET);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| {
        let r = ui.add(
            egui::Label::new(theme::mono_semibold(text).color(tk.summary_fg)).truncate(),
        );
        if let Some(n) = note {
            r.on_hover_text(n);
        }
    });
}

impl MicroParquetApp {
    /// Draws the page. Returns what the user did in the header, if anything.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_data_grid(
        ui: &mut egui::Ui,
        df: &DataFrame,
        col_formats: &HashMap<String, ColumnFormatSpec>,
        row_offset: usize,
        num_format: NumberDisplayFormat,
        global_decimals: usize,
        tab_id: u64,
        selected: Option<&str>,
        sort_marks: &HashMap<String, (usize, bool)>,
        summary: Option<&SummaryView>,
    ) -> Option<GridAction> {
        use micro_parquet::table_layout::{column_min_width, MAX_COLUMN_WIDTH, SAMPLE_ROWS};
        let tk = *theme::tokens(ui.visuals().dark_mode);
        let cols = df.get_columns();
        let num_rows = df.height();
        let ctx = ui.ctx().clone();
        let mut action: Option<GridAction> = None;
        let weight_guess = micro_parquet::tab_jobs::guess_balance_column(df);
        // a pivot tab: its value cells (every column but the row fields) can show their rows, or say why they cannot (set by the caller)
        let show_rows: Option<crate::ui::drill::PivotRowsUi> = ui.ctx().data(|d| d.get_temp(egui::Id::unique(("grid_show_rows", tab_id))));
        let shading: Option<Vec<Vec<micro_parquet::models::Shade>>> = ui.ctx().data(|d| d.get_temp(egui::Id::unique(("grid_shading", tab_id))));
        // why a cell of a time aggregation is blank (Phase 9 M3), set by the caller; the cells drawn with a reason are noted for the tests
        let blank_notes: Vec<micro_parquet::pivot_table::CellNote> = ui.ctx().data(|d| d.get_temp(egui::Id::unique(("grid_notes", tab_id)))).unwrap_or_default();
        let mut noted_cells: Vec<(String, egui::Rect)> = Vec::new();
        let mut report = GridReport::default();
        // the schema preview: headings and values centred, all in one text size (set by the caller)
        let centred: bool = ui.ctx().data(|d| d.get_temp(egui::Id::unique(("grid_centred", tab_id)))).unwrap_or(false);
        let one_size = |t: egui::RichText| if centred { t.size(theme::SCHEMA_LIST_PT) } else { t };
        let want_x = ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("grid_scroll_x", tab_id))));
        let want_y = ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique(("grid_scroll_y", tab_id))));

        // Minimum widths: header, selector, summary and the first 100 rows' texts.
        let kinds: Vec<CellKind> = cols.iter().map(cell_kind).collect();
        let min_widths: Vec<f32> = cols
            .iter()
            .zip(&kinds)
            .map(|(c, kind)| {
                let m = EguiMetrics { ctx: &ctx, mono_cells: *kind != CellKind::Text };
                let samples: Vec<String> = (0..num_rows.min(SAMPLE_ROWS))
                    .map(|r| cached_cell_text(c, r, col_formats, num_format, global_decimals).0.to_string())
                    .collect();
                let (sel, sum) = match summary {
                    Some(sv) => {
                        let spec = effective_spec(c, sv);
                        let text = sv
                            .cells
                            .iter()
                            .find(|x| x.column == c.name().as_str())
                            .map(|x| format_summary_value(x, col_formats.get(c.name().as_str()), num_format, global_decimals))
                            .unwrap_or_default();
                        (spec.agg.label().to_string(), text)
                    }
                    None => (String::new(), String::new()),
                };
                let w = column_min_width(c.name().as_str(), &sel, &sum, &samples, &m);
                // centred: the badge's room is kept on both sides of the name, so the name can stand in the middle
                if centred { w.max(micro_parquet::table_layout::FontMetrics::header(&m, c.name().as_str()) + 2.0 * (type_badge_width_sized(&ctx, c.dtype(), theme::TYPE_BADGE_PAD_X, theme::TYPE_BADGE_GAP, theme::TYPE_BADGE_TEXT) + theme::TYPE_BADGE_GAP)) } else { w }
            })
            .collect();
        let row_no_width = EguiMetrics { ctx: &ctx, mono_cells: true };
        let row_no_min = {
            use micro_parquet::table_layout::FontMetrics;
            row_no_width.cell(&format_with_commas((row_offset + num_rows.max(1)) as f64, 0)) + theme::ROW_NO_PAD
        };

        // One tall header row holds three bands: names (38), the summary selectors (30) and the
        // summary values (38), so every column's three cells line up.
        let head_height = if summary.is_some() {
            theme::HEADER_ROW_H + theme::SELECTOR_ROW_H + theme::SUMMARY_BAND_H
        } else {
            theme::HEADER_ROW_H
        };

        let framed = egui::Frame::NONE
            .fill(tk.surface)
            .stroke(theme::line(tk.border))
            .corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL))
            .show(ui, |ui| {
                // The frame is as wide as the space it is given; what is wider than it scrolls
                // sideways inside it, heading block and rows together, and is clipped to it.
                // (egui clips a scroll area 3 px wider than it is; the frame's own edge is the limit)
                let frame_inner = ui.max_rect();
                let mut area = egui::ScrollArea::horizontal().id_salt(("grid_x", tab_id)).auto_shrink([false, true]);
                if let Some(x) = want_x {
                    area = area.horizontal_scroll_offset(x);
                }
                area.show(ui, |ui| {
                    // nothing of the heading block may be painted outside what the frame shows
                    let limit = ui.clip_rect().intersect(frame_inner);
                    // The id keeps each tab's dragged column widths apart.
                    let mut builder = TableBuilder::new(ui)
                        .id_salt(("data_grid", tab_id))
                        .striped(false)
                        .resizable(true)
                        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                        .column(Column::initial(row_no_min.max(theme::ROW_NO_COL_W)).at_least(row_no_min.max(theme::ROW_NO_MIN_W)));
                    if let Some(y) = want_y {
                        builder = builder.vertical_scroll_offset(y);
                    }
                    for w in &min_widths {
                        builder = builder.column(
                            Column::initial((*w).max(theme::COLUMN_INITIAL_MIN_W).min(MAX_COLUMN_WIDTH))
                                .at_least(*w)
                                .clip(true)
                                .resizable(true),
                        );
                    }
                    builder
                        .header(head_height, |mut header| {
                            header.col(|ui| {
                                let band = egui::Rect::from_min_size(
                                    ui.max_rect().min,
                                    egui::vec2(ui.max_rect().width(), theme::HEADER_ROW_H),
                                );
                                theme::paint_header_bg(ui, band, tk.header_bg, limit);
                                ui.label(theme::label_text("#").color(tk.muted));
                            });
                            for (c, kind) in cols.iter().zip(&kinds) {
                                header.col(|ui| {
                                    let cell_rect = ui.max_rect();
                                    let name = c.name().to_string();
                                    // The name band is the top 38 px of the cell.
                                    let rect = egui::Rect::from_min_size(
                                        cell_rect.min,
                                        egui::vec2(cell_rect.width(), theme::HEADER_ROW_H),
                                    );
                                    let is_sel = selected == Some(name.as_str());
                                    let resp = ui.interact(rect, ui.scope_id().with(("hdr", name.as_str())), egui::Sense::click());
                                    // the heading row's background; the selected column's is accent_soft
                                    theme::paint_header_bg(ui, rect, if is_sel { tk.accent_soft } else { tk.header_bg }, limit);
                                    report.header.push((name.clone(), CellRect { layout: rect, clip: ui.clip_rect() }));
                                    if is_sel {
                                        ui.painter().hline(rect.x_range(), rect.bottom() - 1.0, theme::line_thick(tk.accent));
                                    }
                                    let number_side = *kind == CellKind::Number && !centred;
                                    let layout = if number_side {
                                        egui::Layout::right_to_left(egui::Align::Center)
                                    } else {
                                        egui::Layout::left_to_right(egui::Align::Center)
                                    };
                                    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(layout), |ui| {
                                        // centred: the badge sits at the left edge and the name is centred over its values
                                        if centred {
                                            ui.add_space(theme::TYPE_BADGE_GAP);
                                            paint_type_badge(ui, c.dtype(), &tk);
                                            let free = ui.available_rect_before_wrap();
                                            let g = egui::WidgetText::from(one_size(theme::bold(name.clone())).color(tk.ink)).into_galley(ui, Some(egui::TextWrapMode::Truncate), free.width(), egui::TextStyle::Body);
                                            let x = (rect.center().x - g.size().x * theme::HALF).max(free.left());
                                            ui.painter().galley(egui::pos2(x, rect.center().y - g.size().y * theme::HALF), g, tk.ink);
                                            return;
                                        }
                                        // The sort mark ("1 up-arrow") sits at the cell's edge.
                                        if let Some((level, desc)) = sort_marks.get(&name) {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "{} {}",
                                                    level,
                                                    if *desc { theme::ph::ARROW_DOWN } else { theme::ph::ARROW_UP }
                                                ))
                                                .size(theme::TEXT_LABEL)
                                                .color(tk.accent),
                                            );
                                        }
                                        // right-to-left (numbers) draws the name first, so the badge goes after it to sit on its left
                                        if number_side {
                                            ui.add(egui::Label::new(one_size(theme::bold(name.clone())).color(tk.ink)).truncate());
                                            paint_type_badge(ui, c.dtype(), &tk);
                                        } else {
                                            paint_type_badge(ui, c.dtype(), &tk);
                                            ui.add(egui::Label::new(one_size(theme::bold(name.clone())).color(tk.ink)).truncate());
                                        }
                                    });
                                    resp.clone().on_hover_text(format!("{}  \u{b7}  {:?}", name, c.dtype()));
                                    if resp.clicked() {
                                        action = Some(GridAction::Select(name.clone()));
                                    }
                                    crate::ui::kit::overlays::context_menu_keep_open(&resp, |ui| {
                                        if ui.button("Sort lowest first").clicked() {
                                            action = Some(GridAction::Sort(name.clone(), false, false));
                                            ui.close();
                                        }
                                        if ui.button("Sort highest first").clicked() {
                                            action = Some(GridAction::Sort(name.clone(), true, false));
                                            ui.close();
                                        }
                                        if ui.button("Add as next sort level (lowest first)").clicked() {
                                            action = Some(GridAction::Sort(name.clone(), false, true));
                                            ui.close();
                                        }
                                        if ui.button("Add as next sort level (highest first)").clicked() {
                                            action = Some(GridAction::Sort(name.clone(), true, true));
                                            ui.close();
                                        }
                                        if !sort_marks.is_empty() && ui.button("Remove sort").clicked() {
                                            action = Some(GridAction::ClearSort);
                                            ui.close();
                                        }
                                        ui.separator();
                                        copy_menu_items(ui, &mut action);
                                    });

                                    if let Some(sv) = summary {
                                        let sel_rect = egui::Rect::from_min_size(
                                            egui::pos2(cell_rect.min.x, cell_rect.min.y + theme::HEADER_ROW_H),
                                            egui::vec2(cell_rect.width(), theme::SELECTOR_ROW_H),
                                        );
                                        let band_rect = egui::Rect::from_min_size(
                                            egui::pos2(cell_rect.min.x, sel_rect.max.y),
                                            egui::vec2(cell_rect.width(), theme::SUMMARY_BAND_H),
                                        );
                                        draw_summary_cell(ui, c, *kind, sv, sel_rect, band_rect, &tk, col_formats.get(&name), num_format, global_decimals, weight_guess.as_deref(), &mut action);
                                        report.selector.push((name.clone(), CellRect { layout: sel_rect, clip: ui.clip_rect() }));
                                        report.summary.push((name.clone(), CellRect { layout: band_rect, clip: ui.clip_rect() }));
                                    }
                                });
                            }
                        })
                        .body(|body| {
                            body.rows(theme::DATA_ROW_H, num_rows, |mut row| {
                                let r_idx = row.index();
                                row.col(|ui| {
                                    ui.label(one_size(theme::mono(format_with_commas((row_offset + r_idx + 1) as f64, 0))).color(tk.muted));
                                });
                                for (c_idx, (c, kind)) in cols.iter().zip(&kinds).enumerate() {
                                    row.col(|ui| {
                                        // the CL migration matrix: an upgrade is green, a downgrade amber
                                        if let Some(fill) = shading.as_ref().and_then(|s| s.get(r_idx)).and_then(|r| r.get(c_idx)).and_then(|sh| theme::migration_fill(&tk, *sh)) {
                                            let cell = ui.max_rect();
                                            ui.painter().rect_filled(cell, 0.0, fill);
                                        }
                                        let (text, state) = cached_cell_text(c, r_idx, col_formats, num_format, global_decimals);
                                        let is_null = state == CellVisual::Null;
                                        // a blank/null cell shows muted styling while zero stays crisp primary ink
                                        let rich = match (kind, state) {
                                            (_, CellVisual::Blank) => egui::RichText::new(text.as_ref()).italics().color(tk.muted),
                                            (CellKind::Text, _) => egui::RichText::new(text.as_ref()).color(if is_null { tk.muted } else { tk.ink }),
                                            (_, _) => theme::mono(text.as_ref()).color(if is_null { tk.muted } else { tk.ink }),
                                        };
                                        let rich = one_size(rich);
                                        let layout = if centred {
                                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight)
                                        } else if *kind == CellKind::Number {
                                            egui::Layout::right_to_left(egui::Align::Center)
                                        } else {
                                            egui::Layout::left_to_right(egui::Align::Center)
                                        };
                                        ui.with_layout(layout, |ui| {
                                            let r = ui.add(egui::Label::new(rich).truncate().sense(egui::Sense::click()));
                                            let rows_here = show_rows.as_ref().is_some_and(|p| !p.labels.iter().any(|l| l == c.name().as_str()));
                                            let blank_why = if is_null { blank_notes.iter().find(|n| n.row == row_offset + r_idx && n.column == c.name().as_str()).map(|n| n.text.clone()) } else { None };
                                            let rows_off = if rows_here { show_rows.as_ref().and_then(|p| p.reason_for(c.name().as_str())).or(blank_why.clone()) } else { None };
                                            if rows_here && r.double_clicked() && blank_why.is_none() {
                                                action = Some(GridAction::ShowRows(row_offset + r_idx, c.name().to_string()));
                                            }
                                            if is_null {
                                                if let Some(n) = blank_notes.iter().find(|n| n.row == row_offset + r_idx && n.column == c.name().as_str()) {
                                                    r.clone().on_hover_text(n.text.as_str());
                                                    noted_cells.push((n.text.clone(), r.rect));
                                                }
                                            }
                                            crate::ui::kit::overlays::context_menu_keep_open(&r, |ui| {
                                                if rows_here {
                                                    let item = ui.add_enabled(rows_off.is_none(), egui::Button::new("Show rows"));
                                                    let item = match &rows_off {
                                                        Some(why) => item.on_disabled_hover_text(why.as_str()),
                                                        None => item.on_hover_text("Open the rows this cell adds up in a new tab (or double-click the cell)"),
                                                    };
                                                    if item.clicked() {
                                                        action = Some(GridAction::ShowRows(row_offset + r_idx, c.name().to_string()));
                                                        ui.close();
                                                    }
                                                    ui.separator();
                                                }
                                                copy_menu_items(ui, &mut action);
                                            });
                                            // A cut cell shows its full text on hover.
                                            let cut = text.chars().count() > 6
                                                && r.rect.width() >= ui.max_rect().width() - 0.5;
                                            if cut {
                                                r.on_hover_text(text.as_ref());
                                            }
                                        });
                                    });
                                }
                            });
                        });
                });
            });
        report.frame = Some(framed.response.rect);
        ui.ctx().data_mut(|d| {
            d.insert_temp(egui::Id::unique(("grid_report", tab_id)), report);
            d.insert_temp(egui::Id::unique(("grid_notes_drawn", tab_id)), noted_cells);
        });
        action
    }

    /// Filter chip bar (one chip per filter step) with the paging controls on the right.
    pub(crate) fn render_filter_bar(&mut self, ui: &mut egui::Ui) {
        let tk = *theme::tokens(self.dark_mode);
        let mut remove_cond: Option<(usize, usize)> = None;
        let mut edit_step: Option<usize> = None;
        let mut add_condition = false;
        let mut page_prev = false;
        let mut page_next = false;
        let mut page_first = false;
        let mut ctrl_changed = false;
        let mut picked_ctrl: Option<String> = None;
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::semibold("Filters").size(theme::TEXT_SMALL).color(tk.muted));
                for (i, step) in tab.steps.iter().enumerate() {
                    let Some((conds, join, keep)) = step.as_filter_group() else {
                        continue;
                    };
                    for (j, c) in conds.iter().enumerate() {
                        if j > 0 {
                            ui.label(egui::RichText::new(join.label()).size(theme::TEXT_SMALL).color(tk.muted));
                        }
                        let text = if keep { c.describe() } else { format!("delete: {}", c.describe()) };
                        let (clicked, removed) = theme::chip(ui, &text);
                        if clicked {
                            edit_step = Some(i);
                        }
                        if removed {
                            remove_cond = Some((i, j));
                        }
                    }
                }
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new("+ Add condition").size(theme::TEXT_SMALL).color(tk.ink2))
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(theme::line(tk.border))
                            .corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_CHIP)),
                    )
                    .clicked()
                {
                    add_condition = true;
                }

                // R6: the paging and the control column go to a row of their own when they do not fit beside the filters
                // (their width is the one the last frame drew), so nothing is drawn over "Filters" in a narrow panel
                let right_id = egui::Id::unique("filter_bar_right_w");
                let right_w: f32 = ui.ctx().data(|d| d.get_temp(right_id)).unwrap_or(0.0);
                if right_w > 0.0 && ui.available_size_before_wrap().x < right_w {
                    ui.end_row();
                }
                // still too narrow on a row of its own: the two labels go (the boxes keep them as hover text)
                let compact = right_w > 0.0 && ui.available_width() < right_w;
                let used = ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_next = tab.viewport_offset + tab.viewport_limit < tab.total_rows;
                    if ui.add_enabled(can_next, egui::Button::new(theme::ph::CARET_RIGHT)).on_hover_text("Next page").clicked() {
                        page_next = true;
                    }
                    if ui.add_enabled(tab.viewport_offset > 0, egui::Button::new(theme::ph::CARET_LEFT)).on_hover_text("Previous page").clicked() {
                        page_prev = true;
                    }
                    if ui.add_enabled(tab.viewport_offset > 0, egui::Button::new(theme::ph::SKIP_BACK)).on_hover_text("First page").clicked() {
                        page_first = true;
                    }
                    ui.label(
                        egui::RichText::new(micro_parquet::table_layout::format_row_range(
                            tab.slice_offset + 1,
                            (tab.slice_offset + tab.cached_slice.height()).min(tab.total_rows),
                            tab.total_rows,
                        ))
                        .family(egui::FontFamily::Monospace)
                        .size(theme::TEXT_MONO)
                        .color(tk.ink),
                    );
                    if !compact {
                        ui.label(egui::RichText::new("Rows").color(tk.muted));
                    }
                    ui.separator();
                    let current_ctrl = tab.control_col.clone().unwrap_or_else(|| "None".to_string());
                    let combo = crate::ui::kit::controls::combo::from_id_salt("ctrl_col_selector")
                        .selected_text(current_ctrl)
                        .show_ui(ui, |ui| {
                            for col_series in tab.cached_slice.get_columns() {
                                let cname = col_series.name().to_string();
                                let on = tab.control_col.as_deref() == Some(cname.as_str());
                                if ui.selectable_label(on, &cname).clicked() {
                                    picked_ctrl = Some(cname);
                                }
                            }
                        });
                    if compact {
                        combo.response.on_hover_text("Control column");
                    } else {
                        ui.label(egui::RichText::new("Control column").color(tk.muted));
                    }
                    ui.min_rect().width()
                });
                if !compact {
                    ui.ctx().data_mut(|d| d.insert_temp(right_id, used.inner + theme::SPACE_S));
                }
            });
        }
        if let Some(c) = picked_ctrl {
            ctrl_changed = self.set_control_column(Some(c));
        }
        let mut refresh = ctrl_changed;
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            if page_first {
                tab.viewport_offset = 0;
                refresh = true;
            }
            if page_prev {
                tab.viewport_offset = tab.viewport_offset.saturating_sub(tab.viewport_limit);
                refresh = true;
            }
            if page_next && tab.viewport_offset + tab.viewport_limit < tab.total_rows {
                tab.viewport_offset += tab.viewport_limit;
                refresh = true;
            }
        }
        if let Some((i, j)) = remove_cond {
            self.remove_filter_condition(i, j);
        }
        if let Some(i) = edit_step {
            self.open_filter_editor(Some(i), false);
        } else if add_condition {
            self.open_filter_editor_to_add();
        }
        if refresh {
            self.refresh_active_tab(ctrl_changed);
        }
        ui.add_space(theme::SPACE_M);
    }

    pub(crate) fn render_table_area(&mut self, ui: &mut egui::Ui) {
        // While a refresh runs, the last good page stays on screen, dimmed.
        let updating = self
            .tabs
            .get(self.active_tab)
            .is_some_and(|t| self.jobs.is_busy(JobKey::tab(JobKind::Refresh, t.id)));
        let mut action: Option<GridAction> = None;
        if let Some(tab) = self.tabs.get(self.active_tab) {
            let marks = sort_marks(&tab.steps);
            let view = SummaryView {
                cells: &tab.summary_cells,
                overrides: &tab.summary,
                error: tab.summary_error.as_deref(),
                control_col: tab.control_col.as_deref(),
            };
            // the summary row cannot leave a pivot's total rows out any more: say so, above it
            if self.show_summary_row && micro_parquet::pivot_table::pivot_totals_lost(&tab.steps) {
                theme::warning_label(ui, micro_parquet::pivot_table::PIVOT_TOTALS_WARNING);
            }
            // A page that could not be read: the last one stays, dimmed and marked.
            if let Some(e) = &tab.page_error {
                ui.horizontal(|ui| {
                    theme::warning_label(ui, "Out of date");
                    ui.label(egui::RichText::new("The rows below are from an earlier page; the current one could not be read.").color(theme::tokens(self.dark_mode).muted))
                        .on_hover_text(e.as_str());
                })
                .response
                .on_hover_text(e.as_str());
            }
            let stale = tab.page_error.is_some();
            migration_shading_for(ui.ctx(), tab);
            // M3: the warnings of a pivot made on a data tab, and why its blank cells are blank
            let report = self.pivot_report_for(tab).cloned();
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("grid_notes", tab.id)), report.as_ref().map(|r| r.notes.clone()).unwrap_or_default()));
            let mut banner_rects: Vec<egui::Rect> = Vec::new();
            if let Some(r) = &report {
                for w in &r.warnings {
                    let resp = ui.add(egui::Label::new(egui::RichText::new(format!("{}  {}", theme::ph::WARNING, w)).size(theme::TEXT_LABEL).color(theme::tokens(self.dark_mode).warning)).wrap());
                    banner_rects.push(resp.rect);
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("pivot_banner", tab.id)), banner_rects));
            // the rows of an average say so under the tab's title
            if let Some(n) = self.tab_notes.get(&tab.id) {
                ui.add(egui::Label::new(egui::RichText::new(n.as_str()).size(theme::TEXT_LABEL).color(theme::tokens(self.dark_mode).muted)).wrap());
            }
            // W6: a pivot tab's value cells can show their rows
            let rows_key = egui::Id::unique(("grid_show_rows", tab.id));
            match self.pivot_rows_ui(tab) {
                Some(p) => {
                    ui.ctx().data_mut(|d| d.insert_temp(rows_key, p));
                }
                None => {
                    ui.ctx().data_mut(|d| d.remove_temp::<crate::ui::drill::PivotRowsUi>(rows_key));
                }
            }
            // P2: a pivot in the Nested layout that is the tab's last step is drawn as its Nested view; with steps after it the tab shows
            // the flat table and says so
            let nested = self.nested_for_display(tab);
            if let Some(note) = self.nested_note(tab) {
                ui.label(egui::RichText::new(note).size(theme::TEXT_LABEL).color(theme::tokens(self.dark_mode).muted));
            }
            if nested.is_none() {
                // the flat grid is drawn: what the Nested grid drew earlier is out of date
                ui.ctx().data_mut(|d| d.remove_temp::<nested_grid::NestedGridReport>(egui::Id::unique(("nested_grid_report", tab.id))));
            }
            let rows_ui = self.pivot_rows_ui(tab);
            ui.scope(|ui| {
                if updating || stale || nested.is_some_and(|(_, fresh)| !fresh) {
                    ui.set_opacity(theme::DISABLED_OPACITY);
                }
                action = match nested {
                    Some((nv, _)) => {
                        let drawn = tab.steps.iter().rev().find_map(|s| s.as_pivot_spec()).map(|s| s.display).unwrap_or_default();
                        nested_grid::render_nested_grid(ui, nv, &tab.col_formats, self.num_format, self.global_decimals, tab.id, rows_ui.as_ref(), drawn.data_bars, drawn.heatmap)
                    }
                    // v6 D6: the new shell draws the prototype's ruled grid
                    None if self.use_shell6_rail => crate::ui::v6::data_grid::render_grid6(
                        ui,
                        &crate::ui::v6::data_grid::Grid6 {
                            // slice-ok: the grid draws the page on screen
                            df: &tab.cached_slice,
                            col_formats: &tab.col_formats,
                            row_offset: tab.slice_offset,
                            num_format: self.num_format,
                            decimals: self.global_decimals,
                            tab_id: tab.id,
                            zoom: if self.data_page6() { self.shell6.data.view.factor() } else { 1.0 },
                            quality: self.data_page6() && self.shell6.data.view.quality,
                            distribution: self.data_page6() && self.shell6.data.view.distribution,
                            profile: self.shell6.data.view.profiles.get(&tab.id).and_then(|p| p.columns.as_ref()).filter(|_| self.data_page6()),
                            // with no column picked, the control column is the one tinted (the prototype opens on Balance)
                            selected: self.selected_column.as_deref().or(tab.control_col.as_deref()),
                            sort_marks: &marks,
                            summary: if self.show_summary_row { Some(&view) } else { None },
                            fit: tab.steps.iter().any(|s| s.is_pivot()),
                        },
                        self.dark_mode,
                    ),
                    None => Self::render_data_grid(
                        ui,
                        // slice-ok: the grid draws the page on screen
                        &tab.cached_slice,
                        &tab.col_formats,
                        tab.slice_offset,
                        self.num_format,
                        self.global_decimals,
                        tab.id,
                        self.selected_column.as_deref(),
                        &marks,
                        if self.show_summary_row { Some(&view) } else { None },
                    ),
                };
            });
        }
        match action {
            // Clicking a header selects the column and opens the Column tab.
            Some(GridAction::Select(c)) => self.select_column(&c),
            Some(GridAction::Sort(c, desc, add)) => self.sort_from_header(&c, desc, add),
            Some(GridAction::ClearSort) => self.clear_sort(),
            Some(GridAction::Copy(kind)) => self.copy_table_as(ui.ctx(), kind),
            Some(GridAction::SetSummary(col, spec)) => self.set_summary(&col, spec),
            Some(GridAction::ShowRows(row, col)) => self.pivot_show_rows(row, &col),
            Some(GridAction::Fold(key)) => self.toggle_pivot_group(key),
            None => {}
        }
        // Q3b: the v6 grid's column menu (▾ or right-click on a heading)
        if self.use_shell6_rail {
            if let Some((id, sorted)) = self.tabs.get(self.active_tab).map(|t| (t.id, !sort_marks(&t.steps).is_empty())) {
                self.render_column_menu(ui.ctx(), id, sorted);
            }
        }
    }
}

/// The shading of the result tables that have one: the CL migration matrix (an upgrade green, a
/// downgrade amber; a cell without an amount is not shaded) and the liquidity gap ladder (the cells
/// of a row whose limit is breached). Other tabs have none.
pub(crate) fn migration_shading_for(ctx: &egui::Context, tab: &TabState) {
    #[cfg(feature = "banking")]
    {
        use micro_parquet::banking::*;
        let id = egui::Id::unique(("grid_shading", tab.id));
        // slice-ok: the grid draws the page on screen
        let df = &tab.cached_slice;
        let mut shades: Vec<Vec<Shade>> = Vec::with_capacity(df.height());
        match &tab.source {
            TabSource::ClMigration { .. } => {
                let Some(row_col) = df.get_columns().iter().position(|c| c.name().as_str() == MIGRATION_ROW_HEADING) else {
                    return;
                };
                let labels: Vec<Option<String>> = match df.get_columns()[row_col].str() {
                    Ok(s) => s.into_iter().map(|v| v.map(str::to_string)).collect(),
                    Err(_) => return,
                };
                for (r, label) in labels.iter().enumerate() {
                    let mut row = Vec::with_capacity(df.width());
                    for c in df.get_columns() {
                        let has_amount = match c.get(r) {
                            Ok(AnyValue::Float64(x)) => x.abs() > 0.0,
                            Ok(AnyValue::Int64(x)) => x != 0,
                            _ => false,
                        };
                        row.push(if has_amount { migration_shade(label.as_deref().unwrap_or(""), c.name().as_str()) } else { Shade::None });
                    }
                    shades.push(row);
                }
            }
            TabSource::GapLadder { .. } => {
                let Some(breach) = df.get_columns().iter().find(|c| c.name().as_str() == GAP_BREACH_COLUMN).and_then(|c| c.str().ok().map(|s| s.into_iter().map(|v| v.map(str::to_string)).collect::<Vec<_>>())) else {
                    ctx.data_mut(|d| d.remove_temp::<Vec<Vec<Shade>>>(id));
                    return;
                };
                for flag in breach {
                    let on = flag.as_deref() == Some(GAP_BREACH_FLAG);
                    shades.push(
                        df.get_columns()
                            .iter()
                            .map(|c| if on && matches!(c.name().as_str(), GAP_BREACH_COLUMN | GAP_LIMIT_COLUMN) || on && c.name().as_str() == GAP_COLUMNS[6] { Shade::Breach } else { Shade::None })
                            .collect(),
                    );
                }
            }
            _ => {
                ctx.data_mut(|d| d.remove_temp::<Vec<Vec<Shade>>>(id));
                return;
            }
        }
        ctx.data_mut(|d| d.insert_temp(id, shades));
    }
    #[cfg(not(feature = "banking"))]
    {
        let _ = (ctx, tab);
    }
}
