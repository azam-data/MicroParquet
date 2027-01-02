//! v6 T1: the Data page steps the prototype's ribbon draws that had none behind them:
//! Keep / remove rows (blank, duplicate, top, bottom, range), Use first row as headers, Unpivot, Fill Down, the date half of
//! Detect Types, Split Column, Bin / Bucket, Index, Duplicate and Window / Rank.
//!
//! Each fails with a plain message on a missing column or a column of the wrong type: no value is changed or dropped silently.
//! A new column never takes the name of one that is there.

use crate::engine::{infer_safe_column_type, is_blank_date_token, parse_banking_amount, parse_flexible_banking_date, AmountCell};
use crate::models::{classify_column_auto_format, format_with_commas, ColDataType, MetricFormatType, SignConvention, TransformStep};
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The pattern of the step kinds of this module, for the matches of `engine`, `macros` and `models`.
macro_rules! table_step {
    () => {
        TransformStep::RemoveBlankRows {}
            | TransformStep::RemoveDuplicateRows { .. }
            | TransformStep::KeepRows { .. }
            | TransformStep::PromoteHeaders {}
            | TransformStep::Unpivot { .. }
            | TransformStep::FillDown { .. }
            | TransformStep::ConvertToDate { .. }
            | TransformStep::ChangeType { .. }
            | TransformStep::SplitColumn { .. }
            | TransformStep::BinColumn { .. }
            | TransformStep::IndexColumn { .. }
            | TransformStep::DuplicateColumn { .. }
            | TransformStep::WindowColumn { .. }
    };
}
pub(crate) use table_step;

/// Which rows "Keep rows" keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KeepWhich {
    #[default]
    Top,
    Bottom,
    /// `count` rows from row `first` (the first row is 1).
    Range,
}

/// How a text date is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DateOrder {
    #[default]
    Dmy,
    Mdy,
    Iso,
}

impl DateOrder {
    fn dtype(self) -> ColDataType {
        match self {
            DateOrder::Dmy => ColDataType::DateDMY,
            DateOrder::Mdy => ColDataType::DateMDY,
            DateOrder::Iso => ColDataType::DateISO,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            DateOrder::Dmy => "D/M/Y",
            DateOrder::Mdy => "M/D/Y",
            DateOrder::Iso => "Y-M-D",
        }
    }
}

/// What "Window / Rank" works out over each group, largest order value first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowFunc {
    #[default]
    Rank,
    RunningTotal,
    PercentRank,
}

impl WindowFunc {
    pub const ALL: [WindowFunc; 3] = [WindowFunc::Rank, WindowFunc::RunningTotal, WindowFunc::PercentRank];
    pub fn label(self) -> &'static str {
        match self {
            WindowFunc::Rank => "Rank",
            WindowFunc::RunningTotal => "Running Total",
            WindowFunc::PercentRank => "Percent Rank",
        }
    }
}

/// The names of the two columns "Unpivot" makes.
pub const UNPIVOT_NAME: &str = "Attribute";
pub const UNPIVOT_VALUE: &str = "Value";
/// The most parts "Split Column" makes.
pub const MAX_PARTS: u32 = 20;

fn schema_of(lf: &mut LazyFrame, what: &str) -> Result<SchemaRef> {
    lf.collect_schema().with_context(|| format!("Could not read the column types for {what}"))
}

fn need(schema: &Schema, column: &str, what: &str) -> Result<DataType> {
    schema.get(column).cloned().with_context(|| format!("{what}: column '{column}' is not in the table at this step."))
}

fn free(schema: &Schema, name: &str, what: &str) -> Result<()> {
    if name.trim().is_empty() {
        bail!("{what}: give the new column a name.");
    }
    if schema.get(name).is_some() {
        bail!("{what}: the table already has a column '{name}'. Choose another name.");
    }
    Ok(())
}

/// The message a map closure stops with.
fn stop(message: String) -> PolarsError {
    PolarsError::ComputeError(message.into())
}

fn shown(raw: &str) -> String {
    raw.chars().take(40).collect()
}

/// The labels of a bin step with these edges, lowest first: "< 6", "6 – 9", "≥ 9".
pub fn bin_labels(edges: &[f64]) -> Vec<String> {
    // two decimals, or as many as an edge was given with: 0.001 and 0.002 are two bins, not "0.00" twice
    let text = |v: f64| {
        let given = format!("{v}").split_once('.').map_or(0, |(_, d)| d.len());
        format_with_commas(v, if given == 0 { 0 } else { given.clamp(2, 15) })
    };
    let (Some(first), Some(last)) = (edges.first(), edges.last()) else { return Vec::new() };
    let mut out = vec![format!("< {}", text(*first))];
    out.extend(edges.windows(2).filter_map(|w| Some(format!("{} \u{2013} {}", text(*w.first()?), text(*w.get(1)?)))));
    out.push(format!("\u{2265} {}", text(*last)));
    out
}

/// The edges typed as "25000000, 50000000": numbers, lowest first.
pub fn parse_edges(text: &str) -> Result<Vec<f64>> {
    let mut out = Vec::new();
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        out.push(part.replace([' ', '_'], "").parse::<f64>().ok().filter(|v| v.is_finite()).with_context(|| format!("'{part}' is not a number. Type the edges as numbers with commas between them, without thousands separators."))?);
    }
    check_edges(&out)?;
    Ok(out)
}

fn check_edges(edges: &[f64]) -> Result<()> {
    if edges.is_empty() {
        bail!("Bin / Bucket: give at least one edge.");
    }
    if edges.iter().any(|e| !e.is_finite()) || edges.windows(2).any(|w| matches!(w, [a, b] if a >= b)) {
        bail!("Bin / Bucket: the edges must go from the smallest to the largest, each larger than the one before.");
    }
    Ok(())
}

/// Runs one of this module's steps.
pub(crate) fn apply(mut lf: LazyFrame, step: &TransformStep) -> Result<LazyFrame> {
    match step {
        TransformStep::RemoveBlankRows {} => {
            let schema = schema_of(&mut lf, "Remove blank rows")?;
            let has_value = schema
                .iter()
                .map(|(n, t)| {
                    let c = col(n.clone());
                    if *t == DataType::String { c.str().strip_chars(lit(NULL)).neq(lit("")).fill_null(lit(false)) } else { c.is_not_null() }
                })
                .reduce(|a, b| a.or(b));
            Ok(match has_value {
                Some(e) => lf.filter(e),
                None => lf,
            })
        }
        TransformStep::RemoveDuplicateRows { columns } => {
            let schema = schema_of(&mut lf, "Remove duplicate rows")?;
            for c in columns {
                need(&schema, c, "Remove duplicate rows")?;
            }
            let subset = (!columns.is_empty()).then(|| columns.iter().map(|c| c.as_str().into()).collect::<Vec<PlSmallStr>>());
            Ok(lf.unique_stable(subset, UniqueKeepStrategy::First))
        }
        TransformStep::KeepRows { keep, first, count } => {
            if *count == 0 {
                bail!("Keep rows: the number of rows must be 1 or more.");
            }
            let n = IdxSize::try_from(*count).unwrap_or(IdxSize::MAX);
            Ok(match keep {
                KeepWhich::Top => lf.slice(0, n),
                KeepWhich::Bottom => lf.tail(n),
                KeepWhich::Range => {
                    if *first == 0 {
                        bail!("Keep a range of rows: the first row is row 1.");
                    }
                    lf.slice(i64::try_from(*first - 1).unwrap_or(i64::MAX), n)
                }
            })
        }
        TransformStep::PromoteHeaders {} => promote_headers(lf),
        TransformStep::Unpivot { columns, others } => unpivot(lf, columns, *others),
        TransformStep::FillDown { column } => {
            let schema = schema_of(&mut lf, "Fill Down")?;
            let dtype = need(&schema, column, "Fill Down")?;
            let c = col(column.as_str());
            // an empty or all-space text cell is blank too
            let value = if dtype == DataType::String { when(c.clone().str().strip_chars(lit(NULL)).eq(lit(""))).then(lit(NULL)).otherwise(c) } else { c };
            Ok(lf.with_column(value.forward_fill(None).alias(column.as_str())))
        }
        TransformStep::ConvertToDate { columns, order } => convert_to_date(lf, columns, *order),
        TransformStep::ChangeType { columns, to } => crate::change_type::apply(lf, columns, *to),
        TransformStep::SplitColumn { column, delimiter, parts } => split_column(lf, column, delimiter, *parts),
        TransformStep::BinColumn { column, new_col, edges } => {
            check_edges(edges)?;
            let schema = schema_of(&mut lf, "Bin / Bucket")?;
            let dtype = need(&schema, column, "Bin / Bucket")?;
            if !dtype.is_numeric() {
                bail!("Bin / Bucket: '{column}' holds {}, not numbers.", crate::model::type_word(&dtype));
            }
            free(&schema, new_col, "Bin / Bucket")?;
            let (edges, labels) = (edges.clone(), bin_labels(edges));
            Ok(lf.with_column(
                col(column.as_str())
                    .cast(DataType::Float64)
                    .map(
                        move |s: Series| {
                            let out: StringChunked = s.f64()?.into_iter().map(|v| v.filter(|v| !v.is_nan()).and_then(|v| labels.get(edges.iter().filter(|e| v >= **e).count()).map(String::as_str))).collect();
                            Ok(Some(out.into_series()))
                        },
                        GetOutput::from_type(DataType::String),
                    )
                    .alias(new_col.as_str()),
            ))
        }
        TransformStep::IndexColumn { new_col, start, step } => {
            let schema = schema_of(&mut lf, "Index Column")?;
            free(&schema, new_col, "Index Column")?;
            const ROW: &str = "__pivotry_row";
            let value = col(ROW).cast(DataType::Int64) * lit(*step) + lit(*start);
            Ok(lf.with_row_index(ROW, None).with_column(value.alias(new_col.as_str())).drop([ROW]))
        }
        TransformStep::DuplicateColumn { column, new_col } => {
            let schema = schema_of(&mut lf, "Duplicate Column")?;
            need(&schema, column, "Duplicate Column")?;
            free(&schema, new_col, "Duplicate Column")?;
            Ok(lf.with_column(col(column.as_str()).alias(new_col.as_str())))
        }
        TransformStep::WindowColumn { func, partition, order, new_col } => window(lf, *func, partition, order, new_col),
        _ => Ok(lf),
    }
}

/// A cell as text; blank stays blank.
fn cell_text(v: &AnyValue) -> Option<String> {
    match v {
        AnyValue::Null => None,
        v => Some(v.get_str().map(str::to_string).unwrap_or_else(|| v.to_string())),
    }
}

fn promote_headers(mut lf: LazyFrame) -> Result<LazyFrame> {
    let first = lf.clone().limit(1).collect().context("Use first row as headers: could not read the first row")?;
    if first.height() == 0 {
        bail!("Use first row as headers: the table has no rows.");
    }
    let schema = schema_of(&mut lf, "Use first row as headers")?;
    let mut taken: HashMap<String, usize> = HashMap::new();
    let mut names = Vec::with_capacity(schema.len());
    let mut exprs = Vec::with_capacity(schema.len());
    for (i, (old, _)) in schema.iter().enumerate() {
        let value = first.column(old)?.get(0)?;
        let mut name = cell_text(&value).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("Column {}", i + 1));
        // a header written twice (or one that looks like a numbered one) gets the next free number
        let base = name.clone();
        while names.contains(&name) {
            let n = taken.entry(base.clone()).or_insert(1);
            *n += 1;
            name = format!("{base}_{n}");
        }
        exprs.push(col(old.clone()).alias(name.as_str()));
        names.push(name);
    }
    Ok(lf.slice(1, IdxSize::MAX).select(exprs))
}

fn unpivot(mut lf: LazyFrame, columns: &[String], others: bool) -> Result<LazyFrame> {
    let schema = schema_of(&mut lf, "Unpivot")?;
    for c in columns {
        need(&schema, c, "Unpivot")?;
    }
    let (on, keep): (Vec<_>, Vec<_>) = schema.iter().map(|(n, t)| (n.to_string(), t.clone())).partition(|(n, _)| columns.contains(n) != others);
    if on.is_empty() {
        bail!("Unpivot: there is no column to unpivot.");
    }
    for name in [UNPIVOT_NAME, UNPIVOT_VALUE] {
        if keep.iter().any(|(n, _)| n == name) {
            bail!("Unpivot: the table already has a column '{name}'. Rename it first.");
        }
    }
    // the values share one column, so they share one type: the same type, else decimal numbers, else text as written
    let same = on.windows(2).all(|w| matches!(w, [a, b] if a.1 == b.1));
    let target = if same {
        None
    } else if on.iter().all(|(_, t)| t.is_numeric()) {
        Some(DataType::Float64)
    } else {
        Some(DataType::String)
    };
    if let Some(t) = target {
        lf = lf.with_columns(on.iter().map(|(n, _)| col(n.as_str()).cast(t.clone())).collect::<Vec<_>>());
    }
    // one block of rows per unpivoted column, then back into the table's row order (each row's columns together)
    const ROW: &str = "__pivotry_row";
    let lf = lf.with_row_index(ROW, None);
    let blocks: Vec<LazyFrame> = on
        .iter()
        .map(|(name, _)| {
            let mut exprs: Vec<Expr> = std::iter::once(col(ROW)).chain(keep.iter().map(|(n, _)| col(n.as_str()))).collect();
            exprs.push(lit(name.clone()).alias(UNPIVOT_NAME));
            exprs.push(col(name.as_str()).alias(UNPIVOT_VALUE));
            lf.clone().select(exprs)
        })
        .collect();
    let all = concat(blocks, UnionArgs::default()).context("Unpivot: the columns could not be put under one another")?;
    Ok(all.sort([ROW], SortMultipleOptions::default().with_maintain_order(true)).drop([ROW]))
}

fn convert_to_date(mut lf: LazyFrame, columns: &[String], order: DateOrder) -> Result<LazyFrame> {
    let schema = schema_of(&mut lf, "Set to Date")?;
    let mut exprs = Vec::with_capacity(columns.len());
    for c in columns {
        if need(&schema, c, "Set to Date")? != DataType::String {
            bail!("Set to Date: '{c}' is not a text column.");
        }
        let (name, mode) = (c.clone(), order.dtype());
        exprs.push(
            col(c.as_str())
                .map(
                    move |s: Series| {
                        let ca = s.str()?;
                        let mut days: Vec<Option<i32>> = Vec::with_capacity(ca.len());
                        for (row, v) in ca.into_iter().enumerate() {
                            days.push(match v {
                                Some(v) if !is_blank_date_token(v) => Some(parse_flexible_banking_date(v, mode).ok_or_else(|| {
                                    stop(format!("Set to Date stopped: column '{name}' has '{}' in row {}, which is not a {} date, so no value was turned blank. Undo this step (Ctrl+Z), then fix or filter out such values.", shown(v), row + 1, order.label()))
                                })?),
                                _ => None,
                            });
                        }
                        Ok(Some(Int32Chunked::from_iter_options(ca.name().clone(), days.into_iter()).into_series().cast(&DataType::Date)?))
                    },
                    GetOutput::from_type(DataType::Date),
                )
                .alias(c.as_str()),
        );
    }
    Ok(lf.with_columns(exprs))
}

fn split_column(mut lf: LazyFrame, column: &str, delimiter: &str, parts: u32) -> Result<LazyFrame> {
    const WHAT: &str = "Split Column";
    if delimiter.is_empty() {
        bail!("{WHAT}: give the character or text to split at.");
    }
    if !(2..=MAX_PARTS).contains(&parts) {
        bail!("{WHAT}: the number of parts must be from 2 to {MAX_PARTS}.");
    }
    let schema = schema_of(&mut lf, WHAT)?;
    if need(&schema, column, WHAT)? != DataType::String {
        bail!("{WHAT}: '{column}' is not a text column.");
    }
    let names: Vec<String> = (1..=parts).map(|i| format!("{column}.{i}")).collect();
    for n in &names {
        free(&schema, n, WHAT)?;
    }
    let mut exprs = Vec::new();
    for (part, name) in names.iter().enumerate() {
        let (delimiter, column_name) = (delimiter.to_string(), column.to_string());
        exprs.push(
            col(column)
                .map(
                    move |s: Series| {
                        let ca = s.str()?;
                        let mut out: Vec<Option<&str>> = Vec::with_capacity(ca.len());
                        for (row, v) in ca.into_iter().enumerate() {
                            let Some(v) = v else {
                                out.push(None);
                                continue;
                            };
                            let found = v.split(delimiter.as_str()).count();
                            // a value with more parts than columns would lose its end: stop and name it
                            if found > parts as usize {
                                return Err(stop(format!("{WHAT} stopped: column '{column_name}' has '{}' in row {}, which has {found} parts, more than the {parts} columns of this step. Undo it (Ctrl+Z) and split into {found}.", shown(v), row + 1)));
                            }
                            out.push(v.split(delimiter.as_str()).nth(part));
                        }
                        Ok(Some(StringChunked::from_iter_options(ca.name().clone(), out.into_iter()).into_series()))
                    },
                    GetOutput::from_type(DataType::String),
                )
                .alias(name.as_str()),
        );
    }
    // the parts stand where the column stood
    let order: Vec<Expr> = schema
        .iter()
        .flat_map(|(n, _)| if n.as_str() == column { names.clone() } else { vec![n.to_string()] })
        .map(|n| col(n.as_str()))
        .collect();
    Ok(lf.with_columns(exprs).select(order))
}

/// True when a column's totals have no meaning (a rate is averaged by balance, never added up).
pub fn is_rate_name(column: &str) -> bool {
    classify_column_auto_format(column) == MetricFormatType::PercentAsIs
}

fn window(lf: LazyFrame, func: WindowFunc, partition: &str, order: &str, new_col: &str) -> Result<LazyFrame> {
    const WHAT: &str = "Window / Rank";
    let mut df = lf.collect().context("Window / Rank: could not read the table")?;
    let schema = df.schema();
    let dtype = need(&schema, order, WHAT)?;
    free(&schema, new_col, WHAT)?;
    if !dtype.is_numeric() && !matches!(dtype, DataType::Date | DataType::Datetime(_, _)) {
        bail!("{WHAT}: '{order}' holds {dtype}. Order by a number or a date column.");
    }
    if func == WindowFunc::RunningTotal {
        if !dtype.is_numeric() {
            bail!("{WHAT}: a running total adds up a number column.");
        }
        if is_rate_name(order) {
            bail!("{WHAT}: '{order}' is a rate. Rates are not added up (their total is a balance-weighted average).");
        }
    }
    let values: Vec<Option<f64>> = df.column(order)?.to_physical_repr().cast(&DataType::Float64)?.f64()?.into_iter().map(|v| v.filter(|v| !v.is_nan())).collect();
    let keys: Vec<Option<String>> = if partition.is_empty() {
        vec![None; df.height()]
    } else {
        need(&schema, partition, WHAT)?;
        let c = df.column(partition)?;
        (0..c.len()).map(|i| c.get(i).ok().and_then(|v| cell_text(&v))).collect()
    };
    let mut groups: HashMap<&Option<String>, Vec<(usize, f64)>> = HashMap::new();
    for (i, (key, value)) in keys.iter().zip(&values).enumerate() {
        // a row with no order value gets no rank and adds nothing
        if let Some(v) = value {
            groups.entry(key).or_default().push((i, *v));
        }
    }
    let mut ranks: Vec<Option<i64>> = vec![None; df.height()];
    let mut totals: Vec<Option<f64>> = vec![None; df.height()];
    for rows in groups.values_mut() {
        rows.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (mut run, mut rank, mut last) = (0.0, 0_i64, f64::NAN);
        for (position, (row, v)) in rows.iter().enumerate() {
            if *v != last {
                rank = position as i64 + 1;
                last = *v;
            }
            run += v;
            let out = match func {
                WindowFunc::Rank => None,
                WindowFunc::RunningTotal => Some(run),
                WindowFunc::PercentRank => Some(rank as f64 / rows.len() as f64 * 100.0),
            };
            if let Some(slot) = ranks.get_mut(*row) {
                *slot = Some(rank);
            }
            if let Some(slot) = totals.get_mut(*row) {
                *slot = out;
            }
        }
    }
    let column = match func {
        WindowFunc::Rank => Series::new(new_col.into(), ranks),
        _ => Series::new(new_col.into(), totals),
    };
    df.with_column(column)?;
    Ok(df.lazy())
}

/// The step's kind in a few words (the steps list's first word).
pub fn kind_label(step: &TransformStep) -> &'static str {
    match step {
        TransformStep::RemoveBlankRows {} => "Remove blank rows",
        TransformStep::RemoveDuplicateRows { .. } => "Remove duplicates",
        TransformStep::KeepRows { .. } => "Keep rows",
        TransformStep::PromoteHeaders {} => "Promote headers",
        TransformStep::Unpivot { .. } => "Unpivot",
        TransformStep::FillDown { .. } => "Fill Down",
        TransformStep::ConvertToDate { .. } => "Set to Date",
        TransformStep::ChangeType { .. } => "Change type",
        TransformStep::SplitColumn { .. } => "Split Column",
        TransformStep::BinColumn { .. } => "Bin / Bucket",
        TransformStep::IndexColumn { .. } => "Index column",
        TransformStep::DuplicateColumn { .. } => "Duplicate column",
        TransformStep::WindowColumn { .. } => "Window / Rank",
        _ => "",
    }
}

/// The step's label in the steps list.
pub fn short_label(step: &TransformStep) -> String {
    match step {
        TransformStep::RemoveBlankRows {} => "Remove blank rows".to_string(),
        TransformStep::RemoveDuplicateRows { columns } if columns.is_empty() => "Remove duplicate rows".to_string(),
        TransformStep::RemoveDuplicateRows { columns } => format!("Remove duplicates of {}", columns.join(", ")),
        TransformStep::KeepRows { keep: KeepWhich::Top, count, .. } => format!("Keep top {count} rows"),
        TransformStep::KeepRows { keep: KeepWhich::Bottom, count, .. } => format!("Keep bottom {count} rows"),
        TransformStep::KeepRows { keep: KeepWhich::Range, first, count } => format!("Keep {count} rows from row {first}"),
        TransformStep::PromoteHeaders {} => "Use first row as headers".to_string(),
        TransformStep::Unpivot { columns, others: false } => format!("Unpivot {}", columns.join(", ")),
        TransformStep::Unpivot { columns, others: true } => format!("Unpivot all but {}", columns.join(", ")),
        TransformStep::FillDown { column } => format!("Fill Down [{column}]"),
        TransformStep::ChangeType { columns, to } => format!("Change type to {}: {}", to.label(), columns.join(", ")),
        TransformStep::ConvertToDate { columns, order } => format!("Set to Date ({}): {}", order.label(), columns.join(", ")),
        TransformStep::SplitColumn { column, delimiter, parts } => format!("Split [{column}] at '{delimiter}' into {parts}"),
        TransformStep::BinColumn { column, new_col, .. } => format!("+Bin {new_col} from {column}"),
        TransformStep::IndexColumn { new_col, start, step } => format!("+Index {new_col} from {start} by {step}"),
        TransformStep::DuplicateColumn { column, new_col } => format!("+Copy {new_col} of {column}"),
        TransformStep::WindowColumn { func, partition, order, new_col } => {
            let by = if partition.is_empty() { String::new() } else { format!(" per {partition}") };
            format!("+{new_col}: {} of {order}{by}", func.label())
        }
        _ => String::new(),
    }
}

fn py_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn py_list(columns: &[String]) -> String {
    format!("[{}]", columns.iter().map(|c| py_str(c)).collect::<Vec<_>>().join(", "))
}

/// The step in the exported Python script (Polars), doing what the app does.
pub fn python(step: &TransformStep) -> String {
    let code = match step {
        TransformStep::RemoveBlankRows {} => "lf = lf.filter(pl.any_horizontal([\n    pl.col(c).str.strip_chars().ne(\"\").fill_null(False) if t == pl.String else pl.col(c).is_not_null()\n    for c, t in lf.collect_schema().items()]))".to_string(),
        TransformStep::RemoveDuplicateRows { columns } => {
            let subset = if columns.is_empty() { "None".to_string() } else { py_list(columns) };
            format!("lf = lf.unique(subset={subset}, keep=\"first\", maintain_order=True)")
        }
        TransformStep::KeepRows { keep, first, count } => match keep {
            KeepWhich::Top => format!("lf = lf.head({count})"),
            KeepWhich::Bottom => format!("lf = lf.tail({count})"),
            KeepWhich::Range => format!("lf = lf.slice({}, {count})", first.saturating_sub(1)),
        },
        TransformStep::PromoteHeaders {} => "_first = lf.head(1).collect().row(0)\n_names = []\nfor _i, _v in enumerate(_first):\n    _base = str(_v).strip() if _v is not None and str(_v).strip() else f\"Column {_i + 1}\"\n    _name, _n = _base, 1\n    while _name in _names:\n        _n += 1\n        _name = f\"{_base}_{_n}\"\n    _names.append(_name)\n_old = lf.collect_schema().names()\nlf = lf.slice(1).select([pl.col(o).alias(n) for o, n in zip(_old, _names)])".to_string(),
        TransformStep::Unpivot { columns, others } => {
            let on = if *others { format!("[c for c in lf.collect_schema().names() if c not in {}]", py_list(columns)) } else { py_list(columns) };
            format!(
                "_on = {on}\n_types = [lf.collect_schema()[c] for c in _on]\nif len(set(_types)) > 1:\n    _to = pl.Float64 if all(t.is_numeric() for t in _types) else pl.String\n    lf = lf.with_columns([pl.col(c).cast(_to) for c in _on])\n_keep = [c for c in lf.collect_schema().names() if c not in _on]\nlf = lf.with_row_index(\"__row\").unpivot(on=_on, index=[\"__row\"] + _keep, variable_name={}, value_name={}).sort(\"__row\", maintain_order=True).drop(\"__row\")",
                py_str(UNPIVOT_NAME),
                py_str(UNPIVOT_VALUE)
            )
        }
        TransformStep::FillDown { column } => format!(
            "_c = pl.col({c})\nif lf.collect_schema()[{c}] == pl.String:\n    _c = pl.when(_c.str.strip_chars() == \"\").then(None).otherwise(_c)\nlf = lf.with_columns(_c.forward_fill().alias({c}))",
            c = py_str(column)
        ),
        TransformStep::ChangeType { columns, to } => format!("lf = _mp_change_type(lf, {}, \"{to:?}\")", py_list(columns)),
        TransformStep::ConvertToDate { columns, order } => {
            let (separators, joined, format) = match order {
                DateOrder::Dmy => ("[-.]", "/", "%d/%m/%Y"),
                DateOrder::Mdy => ("[-.]", "/", "%m/%d/%Y"),
                DateOrder::Iso => ("[/.]", "-", "%Y-%m-%d"),
            };
            // the script reads one layout: a value it cannot read stops it, as the app stops
            format!("lf = lf.with_columns([pl.col(c).str.strip_chars().replace(\"\", None).str.replace_all(\"{separators}\", \"{joined}\").str.to_date(\"{format}\", strict=True) for c in {}])", py_list(columns))
        }
        TransformStep::SplitColumn { column, delimiter, parts } => format!(
            "_split = pl.col({c}).str.split({d})\nif lf.select((_split.list.len() > {parts}).any()).collect().item():\n    raise ValueError(\"Split Column: a value has more parts than {parts}\")\n_names = lf.collect_schema().names()\nlf = lf.with_columns([_split.list.get(i, null_on_oob=True).alias({c} + f\".{{i + 1}}\") for i in range({parts})])\nlf = lf.select([x for n in _names for x in ([{c} + f\".{{i + 1}}\" for i in range({parts})] if n == {c} else [n])])",
            c = py_str(column),
            d = py_str(delimiter)
        ),
        TransformStep::BinColumn { column, new_col, edges } => {
            let labels = bin_labels(edges);
            let mut expr = String::from("pl");
            for (edge, label) in edges.iter().zip(&labels) {
                expr.push_str(&format!(".when(pl.col({}) < {edge:?}).then(pl.lit({}))", py_str(column), py_str(label)));
            }
            format!("lf = lf.with_columns(pl.when(pl.col({c}).is_null()).then(None).otherwise({expr}.otherwise(pl.lit({last}))).alias({n}))", c = py_str(column), last = py_str(labels.last().map(String::as_str).unwrap_or_default()), n = py_str(new_col))
        }
        TransformStep::IndexColumn { new_col, start, step } => format!("lf = lf.with_columns((pl.int_range(0, pl.len()) * {step} + {start}).alias({}))", py_str(new_col)),
        TransformStep::DuplicateColumn { column, new_col } => format!("lf = lf.with_columns(pl.col({}).alias({}))", py_str(column), py_str(new_col)),
        TransformStep::WindowColumn { func, partition, order, new_col } => {
            let over = if partition.is_empty() { String::new() } else { format!(".over({})", py_str(partition)) };
            let o = py_str(order);
            let expr = match func {
                WindowFunc::Rank => format!("pl.col({o}).rank(\"min\", descending=True){over}"),
                WindowFunc::PercentRank => format!("(pl.col({o}).rank(\"min\", descending=True){over} / pl.col({o}).count(){over} * 100)"),
                // the app adds up from the largest value down, ties in the table's order
                WindowFunc::RunningTotal => format!("pl.col({o}).sort(descending=True).cum_sum().gather(pl.col({o}).rank(\"ordinal\", descending=True) - 1){over}"),
            };
            format!("lf = lf.with_columns({expr}.alias({}))", py_str(new_col))
        }
        _ => return String::new(),
    };
    format!("{code}\n\n")
}

/// Detect Types: the text columns of `lf` whose every filled cell is a number or a date, as the steps that convert them.
/// Codes with leading zeros, account-like columns and Dr/Cr amounts stay text (the rules of the file import).
pub fn detect_types(lf: LazyFrame) -> Result<Vec<TransformStep>> {
    let mut lf = lf;
    let schema = schema_of(&mut lf, "Detect Types")?;
    let text: Vec<Expr> = schema.iter().filter(|(_, t)| **t == DataType::String).map(|(n, _)| col(n.clone())).collect();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let df = lf.select(text).collect().context("Detect Types: could not read the table")?;
    let mut numbers = Vec::new();
    let mut dates: Vec<(DateOrder, Vec<String>)> = [DateOrder::Iso, DateOrder::Dmy, DateOrder::Mdy].map(|o| (o, Vec::new())).to_vec();
    for c in df.get_columns() {
        let name = c.name().to_string();
        let values = c.str()?;
        // nothing to judge by: an empty column stays as it is
        if values.into_iter().flatten().all(|v| is_blank_date_token(v)) {
            continue;
        }
        let order = match infer_safe_column_type(&name, c) {
            ColDataType::Float64 => {
                let signed = values.into_iter().flatten().any(|v| matches!(parse_banking_amount(v, SignConvention::Unset, true), AmountCell::NeedsSignConvention | AmountCell::Invalid));
                if !signed {
                    numbers.push(name);
                }
                continue;
            }
            ColDataType::DateISO => DateOrder::Iso,
            ColDataType::DateDMY => DateOrder::Dmy,
            ColDataType::DateMDY => DateOrder::Mdy,
            _ => continue,
        };
        if let Some((_, list)) = dates.iter_mut().find(|(o, _)| *o == order) {
            list.push(name);
        }
    }
    let mut out = Vec::new();
    if !numbers.is_empty() {
        out.push(TransformStep::ConvertToNumber { columns: numbers });
    }
    out.extend(dates.into_iter().filter(|(_, c)| !c.is_empty()).map(|(order, columns)| TransformStep::ConvertToDate { columns, order }));
    Ok(out)
}
