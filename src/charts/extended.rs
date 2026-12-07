//! R3: the extended chart forms (Combo, Funnel, Pareto, …) on a dashboard tile.
//!
//! The Extended Chart Studio and a dashboard tile read the same numbers (`extract_pairs`, one Polars group-by over every row the
//! tab keeps after its steps and the page's filters) and draw them with the same Wave A/B layout, so the studio's preview, the tile
//! and the PDF agree. A form whose drawing would need numbers the table does not hold (a target, dates, open/close prices, a second
//! level) is refused on a dashboard with a plain message, never drawn with made-up values.

use crate::charts::layout::ChartLayout;
use crate::charts::wave_a::{layout_wave_a, WaveAChart};
use crate::charts::wave_b::{layout_wave_b, SlopeSeries, WaveBChart};
use crate::project::SavedExtendedChart;
use egui::Rect;
use polars::prelude::*;

/// The forms a dashboard tile can draw from a category and one or two value columns.
pub const DASHBOARD_FORMS: [&str; 5] = ["Combo", "Funnel", "Radar", "Pareto", "Slope"];

/// Why a form cannot go on a dashboard, or `Ok` when it can. `kind` is the form's label as the studio saves it.
pub fn dashboard_form_check(kind: &str) -> Result<(), String> {
    let k = kind.trim();
    if DASHBOARD_FORMS.iter().any(|f| f.eq_ignore_ascii_case(k)) {
        return Ok(());
    }
    let why = match k.to_ascii_lowercase().as_str() {
        "gauge" | "bullet" => "it needs a target column, and the studio has no target to read",
        "small multiples" => "it needs a period column for each panel",
        "sunburst" => "it needs a second level of categories",
        "calendar" => "it needs a date column",
        "candlestick" => "it needs open, high, low and close columns",
        "gantt" => "it needs start and end date columns",
        "choropleth map" => "it needs a map pack, which a dashboard does not keep",
        _ => return Err(format!("'{kind}' is not a chart form this app knows.")),
    };
    Err(format!("A {kind} chart can't go on a dashboard yet: {why}. Use Combo, Funnel, Radar, Pareto or Slope."))
}

/// Whether the form draws the second value column.
pub fn uses_second_value(kind: &str) -> bool {
    ["Combo", "Radar", "Slope"].iter().any(|f| f.eq_ignore_ascii_case(kind.trim()))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExtractedPairs {
    pub cats: Vec<String>,
    pub v1: Vec<f64>,
    pub v2: Vec<f64>,
    /// Rows skipped because category or primary numeric value was blank/null (never treated as 0).
    pub blank_count: usize,
    /// Number of tail categories rolled into `"Other"` when `top_n` is set.
    pub other_count: usize,
    /// The columns the numbers were read from (the ones asked for, or the ones picked when none was).
    pub cat_col: String,
    pub val_col: String,
    pub val2_col: String,
}

/// Extract `(category, val1, val2)` pairs aggregated over the **entire** `df` via Polars `group_by`.
///
/// Never substitutes fake demo data: returns `Err(message)` when there is no table or no usable
/// numeric column. Null values are skipped (never coerced to 0) and counted in `blank_count`.
/// When `top_n` is `Some(n)` and categories exceed `n`, keeps the top `n` by primary value and
/// folds the rest into `"Other"`.
pub fn extract_pairs(df: Option<&DataFrame>, cat_col: &str, val_col: &str, val2_col: &str, top_n: Option<usize>) -> Result<ExtractedPairs, String> {
    let Some(df) = df else {
        return Err("Open a table on Home to build extended charts.".to_string());
    };
    if df.height() == 0 {
        return Err("Active table has 0 rows.".to_string());
    }
    let names: Vec<String> = df.get_column_names().into_iter().map(|s| s.to_string()).collect();
    let Some(first) = names.first() else {
        return Err("Active table has no columns.".to_string());
    };

    let c_name = if !cat_col.is_empty() && names.iter().any(|n| n == cat_col) {
        cat_col.to_string()
    } else {
        names.iter().find(|n| df.column(n).ok().is_some_and(|s| !s.dtype().is_numeric())).cloned().unwrap_or_else(|| first.clone())
    };

    // Primary numeric value column is mandatory — never substitute fake numbers.
    let v1_name = if !val_col.is_empty() && names.iter().any(|n| n == val_col) {
        let is_num = df.column(val_col).ok().is_some_and(|s| s.dtype().is_numeric());
        if !is_num {
            return Err("Pick a numeric column for Value".to_string());
        }
        val_col.to_string()
    } else if let Some(n) = names
        .iter()
        .find(|n| *n != &c_name && df.column(n).ok().is_some_and(|s| s.dtype().is_numeric()))
        .or_else(|| names.iter().find(|n| df.column(n).ok().is_some_and(|s| s.dtype().is_numeric())))
    {
        n.clone()
    } else {
        return Err("Pick a numeric column for Value".to_string());
    };

    let v2_name = if !val2_col.is_empty() && names.iter().any(|n| n == val2_col) && df.column(val2_col).ok().is_some_and(|s| s.dtype().is_numeric()) {
        val2_col.to_string()
    } else {
        names
            .iter()
            .find(|n| *n != &v1_name && *n != &c_name && df.column(n).ok().is_some_and(|s| s.dtype().is_numeric()))
            .cloned()
            .unwrap_or_else(|| v1_name.clone())
    };

    // Filter out rows where category is null/empty or primary value is null/NaN (never treat null as 0).
    let filtered = df
        .clone()
        .lazy()
        .select([
            col(&c_name).cast(DataType::String).alias("__cat"),
            col(&v1_name).cast(DataType::Float64).alias("__v1"),
            col(&v2_name).cast(DataType::Float64).alias("__v2"),
        ])
        .filter(
            col("__cat")
                .is_not_null()
                .and(col("__cat").str().strip_chars(lit(" \t\r\n")).neq(lit("")))
                .and(col("__v1").is_not_null())
                .and(col("__v1").is_finite()),
        )
        .with_streaming(true)
        .collect()
        .map_err(|e| format!("Could not read chart columns: {e}"))?;

    let blank_count = df.height().saturating_sub(filtered.height());
    if filtered.height() == 0 {
        return Err(if blank_count > 0 { format!("All {blank_count} values are blank. Pick a numeric column for Value") } else { "Pick a numeric column for Value".to_string() });
    }

    let grouped = filtered
        .lazy()
        .group_by([col("__cat")])
        .agg([col("__v1").sum().alias("__s1"), col("__v2").sum().alias("__s2")])
        .with_streaming(true)
        .collect()
        .map_err(|e| format!("Could not aggregate chart data: {e}"))?;

    let mut entries: Vec<(String, f64, f64)> = Vec::with_capacity(grouped.height());
    if let (Ok(cc), Ok(s1), Ok(s2)) = (grouped.column("__cat").and_then(|c| c.str()), grouped.column("__s1").and_then(|c| c.f64()), grouped.column("__s2").and_then(|c| c.f64())) {
        for i in 0..grouped.height() {
            let k = cc.get(i).unwrap_or("").trim().to_string();
            if k.is_empty() {
                continue;
            }
            if let Some(a) = s1.get(i) {
                let b = s2.get(i).unwrap_or(0.0);
                entries.push((k, a, b));
            }
        }
    }

    if entries.is_empty() {
        return Err("Pick a numeric column for Value".to_string());
    }

    let mut other_count = 0usize;
    if let Some(n) = top_n.filter(|&n| n > 0 && entries.len() > n) {
        entries.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
        let tail = entries.split_off(n);
        other_count = tail.len();
        let sum1: f64 = tail.iter().map(|x| x.1).sum();
        let sum2: f64 = tail.iter().map(|x| x.2).sum();
        entries.push(("Other".to_string(), sum1, sum2));
    } else {
        entries.sort_by(|a, b| a.0.cmp(&b.0));
    }

    let mut cats = Vec::with_capacity(entries.len());
    let mut v1 = Vec::with_capacity(entries.len());
    let mut v2 = Vec::with_capacity(entries.len());
    for (k, a, b) in entries {
        cats.push(k);
        v1.push(a);
        v2.push(b);
    }

    Ok(ExtractedPairs { cats, v1, v2, blank_count, other_count, cat_col: c_name, val_col: v1_name, val2_col: v2_name })
}

/// A dashboard tile's numbers for an extended chart: what the screen and the PDF draw.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtendedData {
    pub chart: SavedExtendedChart,
    pub pairs: ExtractedPairs,
    /// Rows read (after the tab's steps and the page's filters).
    pub rows: usize,
    pub notes: Vec<String>,
}

/// The pairs of `chart` over `lf` (the tab after its steps and the page's filters): only its own columns are read, and every row is.
/// The columns must be named and present; a chart on a dashboard never picks a column by itself.
pub fn compute_extended(lf: LazyFrame, chart: &SavedExtendedChart) -> anyhow::Result<ExtendedData> {
    dashboard_form_check(&chart.kind).map_err(anyhow::Error::msg)?;
    if chart.cat_col.trim().is_empty() || chart.val_col.trim().is_empty() {
        anyhow::bail!("The chart '{}' has no category or value column. Make it again in the Visuals panel and add it to the dashboard.", chart.title);
    }
    if uses_second_value(&chart.kind) && chart.val2_col.trim().is_empty() {
        anyhow::bail!("The {} chart '{}' needs a second value column. Make it again in the Visuals panel and add it to the dashboard.", chart.kind, chart.title);
    }
    let schema = lf.clone().collect_schema().map_err(|e| anyhow::anyhow!("The columns of the chart's table could not be read: {e}"))?;
    let mut wanted = vec![chart.cat_col.clone(), chart.val_col.clone()];
    if uses_second_value(&chart.kind) && !wanted.contains(&chart.val2_col) {
        wanted.push(chart.val2_col.clone());
    }
    for c in &wanted {
        if schema.get(c.as_str()).is_none() {
            anyhow::bail!("The column '{}' of the chart '{}' is not in the table any more. Pick another in the Visuals panel.", c, chart.title);
        }
    }
    let df = lf.select(wanted.iter().map(|c| col(c.as_str())).collect::<Vec<_>>()).collect().map_err(|e| anyhow::anyhow!("The rows of the chart '{}' could not be read: {e}", chart.title))?;
    let rows = df.height();
    if rows == 0 {
        anyhow::bail!("No rows are left for the chart '{}' (check the page's filters).", chart.title);
    }
    let val2 = if uses_second_value(&chart.kind) { chart.val2_col.as_str() } else { chart.val_col.as_str() };
    let pairs = extract_pairs(Some(&df), &chart.cat_col, &chart.val_col, val2, chart.top_n).map_err(anyhow::Error::msg)?;
    let mut notes = Vec::new();
    if pairs.other_count > 0 {
        notes.push(format!("Top {} + Other ({} categories combined)", chart.top_n.unwrap_or(0), pairs.other_count));
    }
    if pairs.blank_count > 0 {
        notes.push(format!("{} rows with a blank category or value left out", pairs.blank_count));
    }
    Ok(ExtendedData { chart: chart.clone(), pairs, rows, notes })
}

/// The tile's drawing, in `rect`: the same Wave A/B layout the studio draws. Series are named after their columns. `title` is
/// drawn at the top (the PDF's tile has no header of its own; the app's tile passes "").
pub fn extended_layout(data: &ExtendedData, title: &str, rect: Rect, dark: bool) -> Result<ChartLayout, String> {
    dashboard_form_check(&data.chart.kind)?;
    let p = &data.pairs;
    let title = title.to_string();
    let k = data.chart.kind.trim().to_ascii_lowercase();
    let layout = match k.as_str() {
        "combo" => layout_wave_a(
            &WaveAChart::Combo { title, categories: p.cats.clone(), bar_label: p.val_col.clone(), bar_values: p.v1.clone(), line_label: p.val2_col.clone(), line_values: p.v2.clone() },
            rect,
            dark,
        ),
        "funnel" => {
            let mut stages: Vec<(String, f64)> = p.cats.iter().cloned().zip(p.v1.iter().copied()).collect();
            stages.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            layout_wave_a(&WaveAChart::Funnel { title, stages }, rect, dark)
        }
        "radar" => layout_wave_a(&WaveAChart::Radar { title, axes: p.cats.clone(), series: vec![(p.val_col.clone(), p.v1.clone()), (p.val2_col.clone(), p.v2.clone())] }, rect, dark),
        "pareto" => layout_wave_a(&WaveAChart::Pareto { title, categories: p.cats.clone(), values: p.v1.clone() }, rect, dark),
        "slope" => {
            let series = p.cats.iter().zip(p.v1.iter().zip(&p.v2)).map(|(name, (s, e))| SlopeSeries { name: name.clone(), start: *s, end: *e }).collect();
            layout_wave_b(&WaveBChart::SlopeChart { title, start_label: p.val_col.clone(), end_label: p.val2_col.clone(), series }, rect.width(), rect.height(), dark)
        }
        _ => return Err(format!("'{}' can't be drawn on a dashboard.", data.chart.kind)),
    };
    Ok(layout)
}

/// The tile's numbers as a table (category, value, second value when the form draws one), as they are, two decimals: what the
/// PowerPoint file shows for a form it cannot draw.
pub fn number_table(data: &ExtendedData) -> (Vec<String>, Vec<Vec<String>>) {
    let p = &data.pairs;
    let two = uses_second_value(&data.chart.kind);
    let mut head = vec![p.cat_col.clone(), p.val_col.clone()];
    if two {
        head.push(p.val2_col.clone());
    }
    let rows = (0..p.cats.len())
        .map(|i| {
            let mut r = vec![p.cats[i].clone(), crate::models::format_with_commas(p.v1[i], 2)];
            if two {
                r.push(crate::models::format_with_commas(p.v2[i], 2));
            }
            r
        })
        .collect();
    (head, rows)
}
