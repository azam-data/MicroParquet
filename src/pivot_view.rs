//! A pivot as the screen draws it: Compact (Phase 9 P2, Excel's form), Outline or Tabular.
//!
//! Compact puts all Rows fields in one first column, "Row Labels"; Outline and Tabular give each field its own column. A parent
//! line carries its group's subtotal and its rows follow it (a folded group has none); the Grand total is at the bottom, or at
//! the top. Data bars, the heatmap and sparklines are measured here too, so the screen only draws.
//!
//! The pivot step's result stays the flat table (`pivot_table::build_pivot` as before). A `NestedView` is a second, display-only
//! arrangement of the same numbers: it is built from a pivot with its subtotals switched on, and `build_pivot` computes every
//! subtotal from the group's own source rows (one group-by per level), never by adding up the children. So a Count distinct,
//! an Average or a W.Avg subtotal is the figure of the whole group.

use crate::fast_rows::{self, InputRows};
use crate::models::*;
use crate::pivot_table::{PivotBuild, BLANK_LABEL, GRAND_TOTAL_LABEL, TOTAL_LABEL};
use anyhow::{bail, Result};
use polars::prelude::*;
use std::collections::HashMap;
use std::path::Path;

impl PivotSpec {
    /// True when the pivot has nothing to show yet: no field in Rows, Columns or Values (a new pivot, or one with every chip taken
    /// out). Its filters don't count.
    pub fn is_blank(&self) -> bool {
        self.rows.is_empty() && self.columns.is_empty() && self.values.is_empty()
    }
}

impl PivotValue {
    /// What the value's chip says: "Balance (Sum)", "Balance (Closing balance)"; a measure is its own name.
    pub fn chip(&self) -> String {
        if let (Some(share), false) = (self.share_word(), self.time.is_some() || self.agg == PivotAgg::Formula) {
            return format!("{} ({share})", self.field);
        }
        match &self.time {
            Some(t) if t.agg == TimeAgg::Measure => self.label(),
            Some(t) => {
                // the window, shift and show of the heading, without repeating the field
                let plain = t.agg.heading(&self.field, self.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()), false);
                let more = self.label().strip_prefix(plain.as_str()).unwrap_or_default().to_string();
                format!("{} ({}{})", self.field, t.agg.label(), more)
            }
            None if self.agg == PivotAgg::Formula => self.field.clone(),
            None => format!("{} ({})", self.field, self.agg.label()),
        }
    }
}

/// What a Tabular group line writes in the column after its label.
pub const SUBTOTAL_WORD: &str = "Subtotal";

/// The heading of the shared label column.
pub const ROW_LABELS: &str = "Row Labels";

/// What a line of the Nested view is.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NestedKind {
    /// A group of a Rows field other than the last: its subtotal is on the line (bold).
    Parent,
    /// A row of the last Rows field: a row of the flat table.
    Leaf,
    /// The Grand total at the bottom (bold).
    GrandTotal,
    /// An empty line after a top-level group.
    Blank,
}

/// One line of the Nested view.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct NestedRow {
    /// 0 for the first Rows field (and the Grand total), one more for each field below it. The indent is this many levels.
    pub level: usize,
    /// "Conventional", "HC", "(blank)", "Grand total"; empty for a blank line.
    pub label: String,
    pub kind: NestedKind,
    /// The values of the Rows fields this line stands for, `None` being a blank: a parent has the first `level + 1`, a leaf all,
    /// the Grand total and a blank line none ("Show rows" reads them).
    pub keys: Vec<Option<String>>,
    /// What each label column shows on this line.
    pub labels: Vec<String>,
    /// A group's line: whether it is folded. `None` on a line that has no rows under it.
    pub folded: Option<bool>,
}

impl NestedRow {
    pub fn is_subtotal(&self) -> bool {
        self.kind == NestedKind::Parent
    }
    pub fn is_grand_total(&self) -> bool {
        self.kind == NestedKind::GrandTotal
    }
    pub fn is_blank(&self) -> bool {
        self.kind == NestedKind::Blank
    }
    /// A line that is drawn in bold: a parent and the Grand total.
    pub fn is_bold(&self) -> bool {
        matches!(self.kind, NestedKind::Parent | NestedKind::GrandTotal)
    }
}

/// A pivot as the Nested layout draws it (the screen, the Excel export and the PDF export).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct NestedView {
    /// "Row Labels".
    pub label_header: String,
    /// The Rows fields, in order ("Bank", "CL status").
    pub fields: Vec<String>,
    pub rows: Vec<NestedRow>,
    /// The value columns of the flat table (same names, same types, in the same order), one line per entry of `rows`; a blank
    /// line is all blank.
    #[serde(with = "crate::viewer_file::frame_json")]
    pub values: DataFrame,
    /// For each value column: the values of the Columns fields it stands for (a Total column has none).
    pub col_keys: Vec<Vec<Option<String>>>,
    /// An empty line follows each top-level group.
    pub blank_line_after_group: bool,
    pub layout: PivotLayout,
    /// The label columns' headings: "Row Labels" (Compact), else one for each Rows field.
    pub label_headers: Vec<String>,
    /// For each value column: the Columns values it stands under ("" when there are no Columns) and the value's chip.
    pub heads: Vec<(String, String)>,
    /// For each value column: it is the first value's (not a Total), the one data bars and the heatmap colour.
    pub primary: Vec<bool>,
    /// The number a full data bar stands for: the largest first value of a top-level line. 0: nothing to draw.
    pub bar_max: f64,
    /// The sparkline column's heading (the field it runs across); empty when sparklines are off.
    pub spark_field: String,
    /// For each line, the first value across `spark_field`, in that field's order. Empty for the Grand total.
    pub sparks: Vec<Vec<Option<f64>>>,
    /// Why something the owner switched on is not drawn.
    pub note: Option<String>,
}

impl NestedView {
    /// The first `n` lines (the pivot dialog's preview shows as many as fit).
    pub fn head(&self, n: usize) -> NestedView {
        NestedView {
            label_header: self.label_header.clone(),
            fields: self.fields.clone(),
            rows: self.rows.iter().take(n).cloned().collect(),
            values: self.values.head(Some(n)),
            col_keys: self.col_keys.clone(),
            blank_line_after_group: self.blank_line_after_group,
            layout: self.layout,
            label_headers: self.label_headers.clone(),
            heads: self.heads.clone(),
            primary: self.primary.clone(),
            bar_max: self.bar_max,
            spark_field: self.spark_field.clone(),
            sparks: self.sparks.iter().take(n).cloned().collect(),
            note: self.note.clone(),
        }
    }

    /// The top-level groups' keys: what "Collapse All" folds.
    pub fn top_groups(&self) -> Vec<Vec<Option<String>>> {
        self.rows.iter().filter(|r| r.folded.is_some() && r.level == 0).map(|r| r.keys.clone()).collect()
    }

}

fn last_pivot(steps: &[TransformStep]) -> Option<(usize, PivotSpec)> {
    // the last step that is on: steps switched off after the pivot do not count
    let i = steps.iter().rposition(|s| !s.is_skipped())?;
    let spec = steps[i].as_pivot_spec()?;
    (!spec.rows.is_empty()).then_some((i, spec))
}

/// The pivot of the tab's last step when the files and cards draw it grouped (Compact or Outline): `Some((index, settings))`.
/// A pivot with no Rows field has nothing to group.
pub fn nested_pivot_of(steps: &[TransformStep]) -> Option<(usize, PivotSpec)> {
    last_pivot(steps).filter(|(_, s)| s.layout.is_grouped())
}

/// The pivot of the tab's last step when the screen draws it as a view of its own: grouped, or a Tabular pivot with groups to
/// fold or something drawn on its numbers. A plain Tabular pivot is the flat table.
pub fn page_pivot_of(steps: &[TransformStep]) -> Option<(usize, PivotSpec)> {
    last_pivot(steps).filter(|(_, s)| {
        let d = &s.display;
        s.layout.is_grouped() || s.rows.len() > 1 || d.totals_top || d.hide_repeats || d.data_bars || d.heatmap || d.sparklines
    })
}

/// For a tab whose steps do not end in the grouped pivot: the grouped pivot that steps follow, when there is one (the tab then
/// shows the flat table and says so).
pub fn nested_pivot_followed(steps: &[TransformStep]) -> Option<usize> {
    let at = steps.iter().rposition(|s| !s.is_skipped() && matches!(s, TransformStep::PivotTable { .. }))?;
    let spec = steps[at].as_pivot_spec()?;
    let followed = steps[at + 1..].iter().any(|s| !s.is_skipped());
    (followed && spec.layout.is_grouped() && !spec.rows.is_empty()).then_some(at)
}

/// The note a tab shows when its grouped pivot has steps after it.
pub const NESTED_NOTE: &str = "The pivot's layout shows when the pivot is the tab's last step";

/// What a file is written from: `None` when the tab's last step is not a grouped pivot. Every group is open.
pub fn nested_view_of_tab(source: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<Option<NestedView>> {
    let Some((at, spec)) = nested_pivot_of(steps) else {
        return Ok(None);
    };
    let rows = fast_rows::rows_for(source, &steps[..at], temp_dir)?;
    Ok(Some(build_nested(rows, &spec)?))
}

/// What the screen draws for a tab: folded groups, data bars and sparklines included.
pub fn page_view_of_tab(source: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<Option<NestedView>> {
    let Some((at, spec)) = page_pivot_of(steps) else {
        return Ok(None);
    };
    let rows = fast_rows::rows_for(source, &steps[..at], temp_dir)?;
    Ok(Some(build_page(rows, &spec)?))
}

/// The grouped view of a pivot's input with every group open: the pivot is built with its subtotals on (each from its group's
/// own rows), then arranged.
pub fn build_nested(rows: impl Into<InputRows>, spec: &PivotSpec) -> Result<NestedView> {
    if !spec.layout.is_grouped() {
        bail!("This pivot is in the Side by side layout. Choose Nested in the pivot's layout first.");
    }
    let mut open = spec.clone();
    open.display.collapsed.clear();
    build_view(&rows.into(), &open)
}

/// The view the screen draws, with its sparklines.
pub fn build_page(rows: impl Into<InputRows>, spec: &PivotSpec) -> Result<NestedView> {
    let rows = rows.into();
    let mut view = build_view(&rows, spec)?;
    if spec.display.sparklines {
        add_sparks(&rows, spec, &mut view);
    }
    Ok(view)
}

fn with_subtotals(spec: &PivotSpec) -> PivotSpec {
    let mut s = spec.clone();
    s.subtotals = true;
    s.layout = PivotLayout::SideBySide;
    s
}

fn build_view(rows: &InputRows, spec: &PivotSpec) -> Result<NestedView> {
    if spec.rows.is_empty() {
        bail!("The Nested layout needs at least one field in Rows. Add a field to Rows, or use Side by side.");
    }
    let build = fast_rows::build(rows, &with_subtotals(spec))?;
    arrange(&build, spec)
}

/// The first value across the sparkline's field, one line of the view each, worked out by the pivot engine (so a weighted
/// average or a distinct count is the figure of its own rows). What cannot be drawn is said in `view.note`.
fn add_sparks(rows: &InputRows, spec: &PivotSpec, view: &mut NestedView) {
    let chosen = spec.display.spark_field.trim();
    let field = if chosen.is_empty() { spec.columns.first().cloned().unwrap_or_default() } else { chosen.to_string() };
    let Some(first) = spec.values.first() else { return };
    if field.is_empty() {
        view.note = Some("Sparklines: choose what they run across, under Options.".to_string());
        return;
    }
    if spec.rows.contains(&field) {
        view.note = Some(format!("Sparklines: '{field}' is in Rows, so each line has one value of it. Choose another field under Options."));
        return;
    }
    let mut across = with_subtotals(spec);
    across.columns = vec![field.clone()];
    across.values = vec![PivotValue { look: Default::default(), ..first.clone() }];
    across.row_totals = false;
    across.sort_by_value = None;
    match fast_rows::build(rows, &across) {
        Ok(build) => {
            let at: HashMap<&[Option<String>], usize> = build.row_keys.iter().enumerate().map(|(i, k)| (k.as_slice(), i)).collect();
            let cols: Vec<&Series> = build.df.get_columns().iter().skip(build.label_columns).collect();
            view.sparks = view
                .rows
                .iter()
                .map(|r| match at.get(r.keys.as_slice()) {
                    Some(&i) if matches!(r.kind, NestedKind::Parent | NestedKind::Leaf) => cols.iter().map(|c| number_at(c, i)).collect(),
                    _ => Vec::new(),
                })
                .collect();
            view.spark_field = field;
        }
        Err(e) => view.note = Some(format!("Sparklines: {e:#}")),
    }
}

/// A sparkline's heights, 0 (bottom) to 1 (top): measured from zero, or from the lowest value when some are below it; a blank
/// is zero.
pub fn spark_heights(series: &[Option<f64>]) -> Vec<f32> {
    let v: Vec<f64> = series.iter().map(|v| v.unwrap_or(0.0)).collect();
    let low = v.iter().copied().fold(0.0_f64, f64::min);
    let high = v.iter().copied().fold(0.0_f64, f64::max);
    let range = if high - low > 0.0 { high - low } else { 1.0 };
    v.iter().map(|x| ((x - low) / range) as f32).collect()
}

/// A value cell as a number; `None` for a blank.
pub fn number_at(c: &Series, row: usize) -> Option<f64> {
    match c.get(row) {
        Ok(AnyValue::Float64(v)) => Some(v),
        Ok(AnyValue::Int64(v)) => Some(v as f64),
        _ => None,
    }
}

/// Arranges a pivot built with subtotals on: the parent rows come from its subtotal rows, the leaves from its detail rows.
fn arrange(build: &PivotBuild, spec: &PivotSpec) -> Result<NestedView> {
    let nr = spec.rows.len();
    let blank_line = spec.layout.blank_line();
    let compact = spec.layout.is_nested();
    let tabular = spec.layout == PivotLayout::SideBySide;
    let d = &spec.display;
    let shown = |k: &Option<String>| k.clone().unwrap_or_else(|| BLANK_LABEL.to_string());
    let label_n = if compact { 1 } else { nr };
    // the label columns of a line for group `key` (its own value last)
    let labels_of = |key: &[Option<String>], parent: bool| -> Vec<String> {
        let mut out = vec![String::new(); label_n];
        let level = key.len().saturating_sub(1);
        for (l, k) in key.iter().enumerate() {
            let at = if compact { 0 } else { l };
            if l == level || (!compact && !d.hide_repeats) {
                out[at] = shown(k);
            }
        }
        if tabular && parent {
            if let Some(next) = out.get_mut(level + 1) {
                *next = SUBTOTAL_WORD.to_string();
            }
        }
        out
    };
    let line = |level: usize, key: &[Option<String>], kind: NestedKind, folded: Option<bool>| NestedRow {
        level,
        label: key.last().map(shown).unwrap_or_default(),
        kind,
        keys: key.to_vec(),
        labels: labels_of(key, kind == NestedKind::Parent),
        folded,
    };
    let is_folded = |key: &[Option<String>]| d.collapsed.iter().any(|c| c == key);
    // the rows of the flat table by what they are: a detail row has all the Rows fields, a subtotal the first few, the Grand total none
    let mut subtotal_at: HashMap<&[Option<String>], usize> = HashMap::new();
    let mut details: Vec<usize> = Vec::new();
    let mut grand: Option<usize> = None;
    for (i, key) in build.row_keys.iter().enumerate() {
        if key.len() == nr {
            details.push(i);
        } else if key.is_empty() {
            grand = Some(i);
        } else {
            subtotal_at.insert(key.as_slice(), i);
        }
    }

    let mut rows: Vec<NestedRow> = Vec::new();
    // the row of the pivot each line takes its numbers from (None: a blank line)
    let mut source: Vec<Option<usize>> = Vec::new();
    for (n, &i) in details.iter().enumerate() {
        let key = &build.row_keys[i];
        // the first field at which this row leaves the group of the one before it
        let start = match n.checked_sub(1).map(|p| &build.row_keys[details[p]]) {
            None => 0,
            Some(prev) => (0..nr).find(|l| prev[*l] != key[*l]).unwrap_or(nr),
        };
        // the outermost folded group this row is in: nothing under it is listed
        let hidden_from = (0..nr.saturating_sub(1)).find(|l| is_folded(&key[..=*l]));
        for level in start..nr.saturating_sub(1) {
            if hidden_from.is_some_and(|h| level > h) {
                break;
            }
            let group = &key[..=level];
            let Some(&at) = subtotal_at.get(group) else {
                bail!("Nested pivot: the subtotal of '{}' is missing from the pivot. Open the pivot again.", group.iter().map(shown).collect::<Vec<_>>().join(" / "));
            };
            rows.push(line(level, group, NestedKind::Parent, Some(hidden_from == Some(level))));
            source.push(Some(at));
        }
        if hidden_from.is_none() {
            rows.push(line(nr - 1, key, NestedKind::Leaf, None));
            source.push(Some(i));
        }
        if blank_line {
            let ends = match details.get(n + 1) {
                Some(&next) => build.row_keys[next][0] != key[0],
                None => true,
            };
            if ends {
                rows.push(NestedRow { level: 0, label: String::new(), kind: NestedKind::Blank, keys: Vec::new(), labels: vec![String::new(); label_n], folded: None });
                source.push(None);
            }
        }
    }
    if let Some(g) = grand {
        let mut labels = vec![String::new(); label_n];
        labels[0] = GRAND_TOTAL_LABEL.to_string();
        let total = NestedRow { level: 0, label: GRAND_TOTAL_LABEL.to_string(), kind: NestedKind::GrandTotal, keys: Vec::new(), labels, folded: None };
        if d.totals_top {
            rows.insert(0, total);
            source.insert(0, Some(g));
        } else {
            rows.push(total);
            source.push(Some(g));
        }
    }

    // the numbers: the flat table's value columns, one line each
    let mut series: Vec<Series> = Vec::new();
    for c in build.df.get_columns().iter().skip(build.label_columns) {
        let name = c.name().clone();
        let s = match c.dtype() {
            DataType::Float64 => {
                let ca = c.f64()?;
                let v: Vec<Option<f64>> = source.iter().map(|s| s.and_then(|r| ca.get(r))).collect();
                Series::new(name, v)
            }
            DataType::Int64 => {
                let ca = c.i64()?;
                let v: Vec<Option<i64>> = source.iter().map(|s| s.and_then(|r| ca.get(r))).collect();
                Series::new(name, v)
            }
            other => bail!("Nested pivot: the column '{}' has an unexpected type ({:?}). Use Side by side.", c.name(), other),
        };
        series.push(s);
    }
    let values = DataFrame::new(series)?;
    let shown_key = |k: &Vec<Option<String>>| k.iter().map(shown).collect::<Vec<_>>().join(" | ");
    let has_columns = !spec.columns.is_empty();
    let heads: Vec<(String, String)> = build
        .col_keys
        .iter()
        .zip(&build.col_values)
        .map(|(k, j)| {
            let over = if !has_columns { String::new() } else if k.is_empty() { TOTAL_LABEL.to_string() } else { shown_key(k) };
            (over, spec.values.get(*j).map(PivotValue::chip).unwrap_or_default())
        })
        .collect();
    let primary: Vec<bool> = build.col_keys.iter().zip(&build.col_values).map(|(k, j)| *j == 0 && !spec.values.is_empty() && (!has_columns || !k.is_empty())).collect();
    let top = |r: &NestedRow| r.level == 0 && matches!(r.kind, NestedKind::Parent | NestedKind::Leaf);
    let bar_max = values
        .get_columns()
        .iter()
        .zip(&primary)
        .filter(|(_, p)| **p)
        .flat_map(|(c, _)| rows.iter().enumerate().filter(|(_, r)| top(r)).filter_map(move |(i, _)| number_at(c, i)))
        .fold(0.0_f64, f64::max);
    let label_headers = if compact { vec![ROW_LABELS.to_string()] } else { spec.rows.clone() };
    Ok(NestedView {
        label_header: ROW_LABELS.to_string(),
        fields: spec.rows.clone(),
        rows,
        values,
        col_keys: build.col_keys.clone(),
        blank_line_after_group: blank_line,
        layout: spec.layout,
        label_headers,
        heads,
        primary,
        bar_max,
        spark_field: String::new(),
        sparks: Vec::new(),
        note: None,
    })
}

/// The Nested view as the table the PDF export lays out: a "Row Labels" column of the lines' labels, then the value columns, with each
/// line's style (10 pt of indent per level, bold for a parent line). At most `max_lines` lines are taken.
pub fn pdf_table(view: &NestedView, max_lines: usize) -> Result<(DataFrame, Vec<crate::pdf_layout::RowStyle>)> {
    let n = view.rows.len().min(max_lines);
    let mut series: Vec<Series> = view
        .label_headers
        .iter()
        .enumerate()
        .map(|(c, head)| Series::new(head.as_str().into(), view.rows.iter().take(n).map(|r| r.labels.get(c).cloned().unwrap_or_default()).collect::<Vec<_>>()))
        .collect();
    for c in view.values.get_columns() {
        series.push(c.slice(0, n));
    }
    let styles = view.rows.iter().take(n).map(|r| crate::pdf_layout::RowStyle { indent_mm: if view.layout.is_nested() { r.level as f32 * crate::pdf_layout::NESTED_INDENT_MM } else { 0.0 }, bold: r.is_bold() }).collect();
    Ok((DataFrame::new(series)?, styles))
}
