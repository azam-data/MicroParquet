//! The pivot table engine (Phase 4 V1): Rows, Columns, Values and Filters, with row and column
//! totals, subtotals, "show values as" and natural ordering of the labels.
//!
//! The data is aggregated by Polars (one pass per group-by level); the small result is arranged
//! into the wide table here, so the order of the labels is ours: numbers and dates by value,
//! other text in the natural case-insensitive order ("Zone 2" before "Zone 10", "02. 2–7 Days"
//! before "10. 3–5 Years"), blanks last, and never by size unless `sort_by_value` asks for it.
//!
//! Totals are computed from the data (not added up from the cells), so an average, a weighted
//! average, a minimum or a distinct count has a true total too.

use crate::summary::weighted_rate_exprs;
use crate::engine::natural_sort_key;
use crate::sort_lists::SortOrder;
use crate::fast_rows::InputRows;
use crate::models::*;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

/// The text of a blank row or column label.
pub const BLANK_LABEL: &str = "(blank)";
/// The label of the last row.
pub const GRAND_TOTAL_LABEL: &str = "Grand total";
/// The label of the total column.
pub const TOTAL_LABEL: &str = "Total";
/// The most columns (column labels × values) a pivot may have.
pub const MAX_PIVOT_COLUMNS: usize = 500;
/// The most rows a pivot may have.
pub const MAX_PIVOT_ROWS: usize = 200_000;
/// The first column of a pivot without Rows.
pub const NO_ROWS_COLUMN: &str = "Row";
/// Its only label.
pub const NO_ROWS_LABEL: &str = "All rows";

pub(crate) type Key = Vec<Option<String>>;

/// The data of one aggregation level: key (row part, column part) → one number per value field.
pub(crate) type Cells = HashMap<(Key, Key), Vec<Option<f64>>>;

/// Rows of the table that are only totals.
#[derive(Clone, Debug, PartialEq)]
enum RowKind {
    Detail(Key),
    /// The subtotal of the first `k` row fields.
    Subtotal(usize, Key),
    Grand,
}

#[derive(Clone, Debug)]
enum ColKind {
    Cell(Key, usize),
    RowTotal(usize),
}

/// What the dialog and the checks need to know about a built pivot.
pub struct PivotBuild {
    pub df: DataFrame,
    /// Number of label columns at the left (the Rows fields, or one).
    pub label_columns: usize,
    /// For each row of `df`: the values of the Rows fields it stands for, `None` being a blank. A detail row has one per
    /// Rows field, a subtotal the first few, the grand total none (Phase 8 W6: Show rows).
    pub row_keys: Vec<Vec<Option<String>>>,
    /// For each value column of `df` (those after the label columns): the values of the Columns fields it stands for;
    /// a Total column has none.
    pub col_keys: Vec<Vec<Option<String>>>,
    /// Why a cell is blank, for the cells of a time aggregation (Phase 9 M3): the reason is the cell's tooltip.
    pub notes: Vec<CellNote>,
    /// What to tell the owner about the pivot (Phase 9 M3): "Sum of Balance adds 23 dates of balances. ...".
    pub warnings: Vec<String>,
    /// The dates behind each time cell (Phase 9 M3 follow-up): (row key, column key, value index) → rows. Blank cells have none.
    pub time_rows: HashMap<(Key, Key, usize), crate::measures::TimeRows>,
    /// For each value column of `df`: the index of its value in the pivot's Values.
    pub col_values: Vec<usize>,
    /// The tab's date column when the pivot has time values.
    pub date_column: String,
    /// The date column is a Date and time column.
    pub date_is_datetime: bool,
}

/// Why one cell of a pivot is blank: its row in `df`, its column's heading and the reason.
#[derive(Clone, Debug, PartialEq)]
pub struct CellNote {
    pub row: usize,
    pub column: String,
    pub text: String,
}

pub(crate) fn dtype_is_numeric(dt: &DataType) -> bool {
    dt.is_numeric()
}

fn dtype_is_date(dt: &DataType) -> bool {
    matches!(dt, DataType::Date | DataType::Datetime(_, _))
}

/// The text of a key field with blank (null, or text of only spaces) as null.
pub fn key_text_expr(name: &str, dt: &DataType) -> Expr {
    if dt.is_float() {
        // a whole number is written without ".0": 9, not 9.0
        let f = col(name).cast(DataType::Float64);
        let whole = f.clone().eq(f.clone().floor()).and(f.clone().abs().lt(lit(1e15)));
        return when(whole).then(f.clone().cast(DataType::Int64).cast(DataType::String)).otherwise(f.cast(DataType::String));
    }
    let c = col(name).cast(DataType::String);
    if dt.is_string() || dt.is_categorical() {
        when(c.clone().str().strip_chars(lit(NULL)).eq(lit("")))
            .then(lit(NULL).cast(DataType::String))
            .otherwise(c)
    } else {
        c
    }
}

/// Where a number or a date stands in its order; `None` for a text.
pub(crate) fn key_order_expr(name: &str, dt: &DataType) -> Option<Expr> {
    if dtype_is_numeric(dt) {
        Some(col(name).cast(DataType::Float64))
    } else if dtype_is_date(dt) {
        Some(col(name).cast(DataType::Date).cast(DataType::Int32).cast(DataType::Float64))
    } else {
        None
    }
}

/// Checks the settings against the columns the data has, with messages a banker can act on. A pivot that is still being built is
/// allowed (U2): with no Values it lists its labels, with no Rows and Columns it is the total of its Values, and a blank one is a
/// single "All rows" line with no numbers.
pub fn validate_pivot(schema: &Schema, spec: &PivotSpec) -> Result<()> {
    let mut seen: HashSet<&str> = HashSet::new();
    for (area, fields) in [("Rows", &spec.rows), ("Columns", &spec.columns)] {
        for f in fields.iter() {
            if schema.get(f.as_str()).is_none() {
                bail!("Pivot: column '{}' (in {}) was not found. Remove it or pick another column.", f, area);
            }
            if !seen.insert(f.as_str()) {
                bail!("Pivot: '{}' is used twice in Rows and Columns. Use each field once.", f);
            }
        }
    }
    for f in &spec.filters {
        if schema.get(f.field.as_str()).is_none() {
            bail!("Pivot: filter column '{}' was not found. Remove the filter or pick another column.", f.field);
        }
    }
    let mut labels: HashSet<(String, PivotShowAs)> = HashSet::new();
    for v in &spec.values {
        if v.agg == PivotAgg::Formula && v.time.is_none() {
            // R11: a formula measure: its columns are checked when it is worked out
            if crate::formula_measures::find_formula_measure(&v.field).is_none() {
                bail!("Pivot: the measure [{}] is not in the project any more. Remove it from Values, or make it again in Measures.", v.field);
            }
            if !labels.insert((v.label(), v.look.show_as)) {
                bail!("Pivot: '{}' is in Values twice. Remove one.", v.label());
            }
            continue;
        }
        if v.time.is_some_and(|t| t.agg == TimeAgg::Measure) {
            // a named measure (Phase 9 M5): its columns are checked when it is worked out
            if !labels.insert((v.label(), v.look.show_as)) {
                bail!("Pivot: '{}' is in Values twice. Remove one.", v.label());
            }
            continue;
        }
        let dt = schema
            .get(v.field.as_str())
            .ok_or_else(|| anyhow::anyhow!("Pivot: column '{}' (in Values) was not found. Remove it or pick another column.", v.field))?;
        if let Some(t) = &v.time {
            // a time aggregation (Phase 9 M3): the counts take any column, the others a number
            if t.agg.needs_number() && !dtype_is_numeric(dt) {
                bail!("Pivot: '{}' needs a number column, but '{}' is {}. Set it to a number in the schema, or use Count at closing.", v.label(), v.field, if dt.is_string() { "text".to_string() } else if dtype_is_date(dt) { "a date".to_string() } else { dt.to_string() });
            }
            if t.agg == TimeAgg::WAvgAtClosing {
                let Some(w) = v.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()) else {
                    bail!("Pivot: '{}' needs a weight column. Choose one (usually Balance).", v.label());
                };
                let wdt = schema.get(w).ok_or_else(|| anyhow::anyhow!("Pivot: the weight column '{}' of '{}' was not found.", w, v.label()))?;
                if !dtype_is_numeric(wdt) {
                    bail!("Pivot: the weight column '{}' of '{}' is not a number.", w, v.label());
                }
            }
            if !labels.insert((v.label(), v.look.show_as)) {
                bail!("Pivot: '{}' is in Values twice. Remove one.", v.label());
            }
            continue;
        }
        let needs_number = matches!(v.agg, PivotAgg::Sum | PivotAgg::Average | PivotAgg::Min | PivotAgg::Max | PivotAgg::WeightedAvg);
        if needs_number && !dtype_is_numeric(dt) {
            bail!(
                "Pivot: '{}' needs a number column, but '{}' is {}. Set it to a number in the schema (or with Set to Number), or use Count or Count distinct.",
                v.label(),
                v.field,
                if dt.is_string() { "text".to_string() } else if dtype_is_date(dt) { "a date".to_string() } else { dt.to_string() }
            );
        }
        if v.agg == PivotAgg::WeightedAvg {
            let w = v.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty());
            let Some(w) = w else {
                bail!("Pivot: '{}' needs a weight column. Choose one (usually Balance).", v.label());
            };
            let wdt = schema.get(w).ok_or_else(|| anyhow::anyhow!("Pivot: the weight column '{}' of '{}' was not found.", w, v.label()))?;
            if !dtype_is_numeric(wdt) {
                bail!("Pivot: the weight column '{}' of '{}' is not a number.", w, v.label());
            }
        }
        if !labels.insert((v.label(), v.look.show_as)) {
            bail!("Pivot: '{}' is in Values twice. Remove one.", v.label());
        }
    }
    if let Some(v) = spec.values.iter().find(|v| v.look.show_as != PivotShowAs::NoCalculation && v.time.as_ref().map_or(!v.agg.is_additive(), |t| !t.agg.is_additive() || t.is_m4())) {
        bail!(
            "Pivot: '{}' cannot be shown as a share ({}): parts of an {} do not add up to its total. Use Sum or Count, or choose No calculation.",
            v.label(),
            v.look.show_as.label(),
            v.time.map(|t| t.agg.label()).unwrap_or(v.agg.label()).to_lowercase()
        );
    }
    if let Some(s) = &spec.sort_by_value {
        if s.value_index >= spec.values.len() {
            bail!("Pivot: 'Sort by value' points to a value field that is no longer there. Choose it again.");
        }
    }
    Ok(())
}

/// The Polars expressions of one value field (a number in `__a{j}`, and `__m{j}` = 1 when the
/// weights of a weighted average mix positive and negative).
fn value_exprs(j: usize, v: &PivotValue, merged: bool) -> Vec<Expr> {
    let a = format!("__a{j}");
    if v.time.is_some() {
        // a time aggregation is worked out from the daily series (pivot_time.rs); this only keeps the cell alive
        return vec![len().cast(DataType::Float64).alias(&a)];
    }
    match v.agg {
        PivotAgg::Sum => vec![col(format!("__v{j}")).sum().cast(DataType::Float64).alias(&a)],
        PivotAgg::Average => vec![crate::merged_rows::mean(merged, col(format!("__v{j}"))).cast(DataType::Float64).alias(&a)],
        PivotAgg::Min => vec![col(format!("__v{j}")).min().cast(DataType::Float64).alias(&a)],
        PivotAgg::Max => vec![col(format!("__v{j}")).max().cast(DataType::Float64).alias(&a)],
        PivotAgg::Count => vec![crate::merged_rows::count_where(merged, col(format!("__s{j}")).is_not_null()).cast(DataType::Float64).alias(&a)],
        PivotAgg::CountDistinct => vec![col(format!("__s{j}")).drop_nulls().n_unique().cast(DataType::Float64).alias(&a)],
        // R11: a formula measure is worked out cell by cell after the pivot (`fill_formula_cells`); this only keeps the cell alive
        PivotAgg::Formula => vec![len().cast(DataType::Float64).alias(&a)],
        PivotAgg::WeightedAvg => {
            let (rate, mixed) = weighted_rate_exprs(col(format!("__v{j}")), col(format!("__w{j}")));
            vec![rate.cast(DataType::Float64).alias(&a), mixed.cast(DataType::Int64).alias(format!("__m{j}"))]
        }
    }
}

/// The filter of a pivot table as one condition (`None` when nothing is restricted).
pub(crate) fn filter_predicate(spec: &PivotSpec, schema: &Schema) -> Option<Expr> {
    let mut all: Option<Expr> = None;
    for f in &spec.filters {
        if f.values.is_empty() {
            continue;
        }
        let Some(dt) = schema.get(f.field.as_str()) else {
            continue;
        };
        let text = key_text_expr(&f.field, dt);
        let wanted: Vec<String> = f.values.iter().flatten().cloned().collect();
        let has_blank = f.values.iter().any(|v| v.is_none());
        let mut pred = lit(false);
        if !wanted.is_empty() {
            pred = pred.or(text.clone().is_in(lit(Series::new("wanted".into(), wanted))).fill_null(lit(false)));
        }
        if has_blank {
            pred = pred.or(text.is_null());
        }
        all = Some(match all {
            Some(a) => a.and(pred),
            None => pred,
        });
    }
    all
}

/// The data with only the columns the pivot needs, under their working names: `__k{i}` (key text),
/// `__o{i}` (key order, numbers and dates), `__v{j}`, `__w{j}`, `__s{j}`.
fn working_frame(lf: LazyFrame, spec: &PivotSpec, schema: &Schema) -> LazyFrame {
    let lf = match filter_predicate(spec, schema) {
        Some(p) => lf.filter(p),
        None => lf,
    };
    let mut exprs: Vec<Expr> = crate::merged_rows::carried(crate::merged_rows::is_merged(schema));
    for (i, f) in spec.rows.iter().chain(spec.columns.iter()).enumerate() {
        let dt = schema.get(f.as_str()).cloned().unwrap_or(DataType::String);
        exprs.push(key_text_expr(f, &dt).alias(format!("__k{i}")));
        if let Some(o) = key_order_expr(f, &dt) {
            exprs.push(o.alias(format!("__o{i}")));
        }
    }
    for (j, v) in spec.values.iter().enumerate() {
        if v.time.is_some() || v.agg == PivotAgg::Formula {
            continue;
        }
        let dt = schema.get(v.field.as_str()).cloned().unwrap_or(DataType::String);
        match v.agg {
            PivotAgg::Count | PivotAgg::CountDistinct => exprs.push(key_text_expr(&v.field, &dt).alias(format!("__s{j}"))),
            _ => exprs.push(col(v.field.as_str()).cast(DataType::Float64).alias(format!("__v{j}"))),
        }
        if v.agg == PivotAgg::WeightedAvg {
            if let Some(w) = v.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
                exprs.push(col(w).cast(DataType::Float64).alias(format!("__w{j}")));
            }
        }
    }
    lf.select(exprs)
}

/// The aggregation of `work` by the key fields `keys` (indexes into rows then columns); no keys
/// is one row for the whole data.
fn aggregate(work: &LazyFrame, merged: bool, spec: &PivotSpec, keys: &[usize], order_keys: &[usize]) -> LazyFrame {
    let mut aggs: Vec<Expr> = Vec::new();
    for (j, v) in spec.values.iter().enumerate() {
        aggs.extend(value_exprs(j, v, merged));
    }
    if keys.is_empty() {
        return work.clone().select(aggs);
    }
    for &i in keys {
        if order_keys.contains(&i) {
            aggs.push(col(format!("__o{i}")).first().alias(format!("__o{i}")));
        }
    }
    work.clone().group_by(keys.iter().map(|i| col(format!("__k{i}"))).collect::<Vec<_>>()).agg(aggs)
}

fn read_cells(
    df: &DataFrame,
    spec: &PivotSpec,
    keys: &[usize],
    row_n: usize,
    out: &mut Cells,
    orders: &mut [HashMap<Option<String>, f64>],
    mixed: &mut [usize],
) -> Result<()> {
    let key_cols: Vec<Vec<Option<String>>> = keys
        .iter()
        .map(|i| -> Result<Vec<Option<String>>> {
            Ok(df.column(&format!("__k{i}"))?.str()?.into_iter().map(|v| v.map(str::to_string)).collect())
        })
        .collect::<Result<_>>()?;
    let order_cols: Vec<Option<Vec<Option<f64>>>> = keys
        .iter()
        .map(|i| df.column(&format!("__o{i}")).ok().and_then(|s| s.f64().ok().map(|c| c.into_iter().collect())))
        .collect();
    let mut value_cols: Vec<Vec<Option<f64>>> = Vec::new();
    let mut mixed_cols: Vec<Option<Vec<Option<i64>>>> = Vec::new();
    for j in 0..spec.values.len() {
        value_cols.push(df.column(&format!("__a{j}"))?.f64()?.into_iter().map(|x| x.filter(|v| v.is_finite())).collect());
        mixed_cols.push(df.column(&format!("__m{j}")).ok().and_then(|s| s.i64().ok().map(|c| c.into_iter().collect())));
    }
    for r in 0..df.height() {
        let mut rk: Key = Vec::new();
        let mut ck: Key = Vec::new();
        for (pos, &i) in keys.iter().enumerate() {
            let text = key_cols.get(pos).and_then(|c| c.get(r)).cloned().flatten();
            if let Some(Some(oc)) = order_cols.get(pos).and_then(|o| o.as_ref()).map(|c| c.get(r).copied().flatten()) {
                orders[i].insert(text.clone(), oc);
            }
            if i < row_n {
                rk.push(text);
            } else {
                ck.push(text);
            }
        }
        for (j, m) in mixed_cols.iter().enumerate() {
            if let Some(m) = m {
                if m.get(r).copied().flatten().unwrap_or(0) > 0 {
                    mixed[j] += 1;
                }
            }
        }
        out.insert((rk, ck), value_cols.iter().map(|c| c.get(r).copied().flatten()).collect());
    }
    Ok(())
}

fn natural_cmp(a: &str, b: &str) -> Ordering {
    natural_sort_key(a).cmp(&natural_sort_key(b)).then_with(|| a.cmp(b))
}

/// One label of a key field: blanks last, numbers and dates by value, text in natural order.
fn cmp_label(orders: &HashMap<Option<String>, f64>, numeric: bool, order: &SortOrder, a: &Option<String>, b: &Option<String>) -> Ordering {
    cmp_label_in(orders, numeric, false, order, false, a, b)
}

/// Where a label of a lookup field sorts (M1): the values first, then "(blank)", "(blank key)", "(no match)", whatever the order chosen.
fn lookup_rank(k: &Option<String>) -> u8 {
    crate::model::key_rank(k)
}

fn cmp_label_in(orders: &HashMap<Option<String>, f64>, numeric: bool, lookup: bool, order: &SortOrder, descending: bool, a: &Option<String>, b: &Option<String>) -> Ordering {
    if lookup {
        let (ra, rb) = (lookup_rank(a), lookup_rank(b));
        if ra != rb && (ra > 0 || rb > 0) {
            return ra.cmp(&rb);
        }
    }
    if !order.is_natural() {
        // a custom list or Tenor (U3): blanks last, then the listed or parsed values in order
        return order.compare_dir(a, b, descending);
    }
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            if numeric {
                if let (Some(p), Some(q)) = (orders.get(a), orders.get(b)) {
                    let o = p.partial_cmp(q).unwrap_or(Ordering::Equal);
                    return if descending { o.reverse() } else { o };
                }
            }
            let o = natural_cmp(x, y);
            if descending { o.reverse() } else { o }
        }
    }
}

fn shown(k: &Option<String>) -> String {
    k.clone().unwrap_or_else(|| BLANK_LABEL.to_string())
}

fn key_label(k: &Key) -> String {
    k.iter().map(shown).collect::<Vec<_>>().join(" / ")
}

pub(crate) fn check_row_count(rows: usize) -> Result<()> {
    if rows > MAX_PIVOT_ROWS {
        bail!("Pivot: {} rows is too many (the most is {}). Remove a field from Rows or filter first.", rows, MAX_PIVOT_ROWS);
    }
    Ok(())
}

/// The pivot table of `lf` as a frame: label columns (the Rows fields), then the value columns
/// (one per column label and value field, then the totals), and a last row of column totals.
pub fn build_pivot(rows: impl Into<InputRows>, spec: &PivotSpec) -> Result<PivotBuild> {
    let rows = rows.into();
    let mut lf = pivot_input(rows.lazy()?, spec)?;
    let schema = lf.collect_schema().context("Could not read the column types for this pivot")?;
    validate_pivot(&schema, spec)?;
    let (nr, nc) = (spec.rows.len(), spec.columns.len());
    let all_fields: Vec<&String> = spec.rows.iter().chain(spec.columns.iter()).collect();
    let numeric_key: Vec<bool> = all_fields
        .iter()
        .map(|f| schema.get(f.as_str()).map(|dt| dtype_is_numeric(dt) || dtype_is_date(dt)).unwrap_or(false))
        .collect();

    let lf_time = if spec.has_time_values() { Some(lf.clone()) } else { None };
    let lf_formula = if spec.values.iter().any(|v| v.agg == PivotAgg::Formula && v.time.is_none()) { Some(lf.clone()) } else { None };
    let kept = match &rows {
        InputRows::Kept(t) => Some(t),
        InputRows::Lazy(_) => None,
    };
    let mut warnings = crate::pivot_time::stock_warnings(&lf, kept, spec, &schema)?;
    let rows_idx: Vec<usize> = (0..nr).collect();
    let cols_idx: Vec<usize> = (nr..nr + nc).collect();
    let all_idx: Vec<usize> = (0..nr + nc).collect();

    // the levels to aggregate; the first is the cells
    let mut levels: Vec<Vec<usize>> = vec![all_idx.clone()];
    if nc > 0 && nr > 0 {
        levels.push(rows_idx.clone()); // row totals
        levels.push(cols_idx.clone()); // column totals
    }
    levels.push(Vec::new()); // grand total
    // the subtotals (and the order by value of nested rows) need the first k row fields
    for k in 1..nr {
        let prefix: Vec<usize> = (0..k).collect();
        levels.push(prefix.clone());
        if nc > 0 {
            let mut with_cols = prefix;
            with_cols.extend(cols_idx.iter().copied());
            levels.push(with_cols);
        }
    }
    if spec.values.is_empty() {
        // no Values yet: only the labels are read, there is nothing to add up
        levels.retain(|k| !k.is_empty());
    }
    let order_keys: Vec<usize> = (0..nr + nc).filter(|i| numeric_key[*i]).collect();
    let fast = match kept {
        Some(t) => crate::fast_pivot::levels(t, spec, &schema, &levels, &order_keys)?,
        None => None,
    };
    let dfs = match fast {
        Some(dfs) => dfs,
        None => {
            let work = working_frame(lf, spec, &schema);
            let merged = crate::merged_rows::is_merged(&schema);
            let frames: Vec<LazyFrame> = levels.iter().enumerate().map(|(n, keys)| aggregate(&work, merged, spec, keys, if n == 0 { &order_keys } else { &[] })).collect();
            collect_all(frames).context("Could not calculate the pivot table")?
        }
    };

    let mut cells: Cells = HashMap::new();
    let mut orders: Vec<HashMap<Option<String>, f64>> = vec![HashMap::new(); nr + nc];
    let mut mixed = vec![0usize; spec.values.len()];
    for (keys, df) in levels.iter().zip(dfs.iter()) {
        read_cells(df, spec, keys, nr, &mut cells, &mut orders, &mut mixed)?;
    }

    // the keys that exist
    let mut row_keys: Vec<Key> = Vec::new();
    let mut col_keys: Vec<Key> = Vec::new();
    {
        let mut seen_r: HashSet<Key> = HashSet::new();
        let mut seen_c: HashSet<Key> = HashSet::new();
        for (rk, ck) in cells.keys() {
            if rk.len() == nr && ck.len() == nc {
                if seen_r.insert(rk.clone()) {
                    row_keys.push(rk.clone());
                }
                if seen_c.insert(ck.clone()) {
                    col_keys.push(ck.clone());
                }
            }
        }
    }
    check_row_count(row_keys.len())?;
    if col_keys.len() * spec.values.len().max(1) > MAX_PIVOT_COLUMNS {
        bail!(
            "Pivot: {} columns is too many (the most is {}). Remove a field from Columns, use fewer values or filter first.",
            col_keys.len() * spec.values.len().max(1),
            MAX_PIVOT_COLUMNS
        );
    }

    // the time aggregations (Phase 9 M3) are worked out from the daily series, cell by cell
    let time_result = match lf_time {
        Some(lf_time) => Some(crate::pivot_time::fill_time_cells(lf_time, kept, spec, &schema, &levels, nr, &row_keys, &col_keys, &mut cells)?),
        None => None,
    };
    // R11: the formula measures, cell by cell, with the cell's labels as their filters
    if let Some(lf_formula) = lf_formula {
        fill_formula_cells(lf_formula, spec, &schema, &mut cells)?;
    }
    let month_end = time_result.as_ref().is_some_and(|t| t.month_end);
    let heading = |v: &PivotValue| -> String {
        match &v.time {
            Some(t) => {
                let h = t.heading(&v.field, v.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()), month_end);
                // a change in a percent ratio is in percentage points
                if t.agg == TimeAgg::Measure && t.show == TimeShow::Difference && crate::measures::find_measure(&v.field).is_some_and(|m| m.is_percent_ratio()) {
                    format!("{} (pp)", h)
                } else {
                    h
                }
            }
            // the same value twice (as it is and as a share): the share says which it is
            None if v.look.show_as != PivotShowAs::NoCalculation && spec.values.iter().filter(|o| o.label() == v.label()).count() > 1 => format!("{} ({})", v.label(), v.look.show_as.label()),
            None => v.label(),
        }
    };

    if let Some(t) = &time_result {
        warnings.extend(t.extra.iter().cloned());
        for (j, a, b, as_of) in &t.spans {
            if let Some(v) = spec.values.get(*j) {
                warnings.push(crate::measures::span_note(&heading(v), *a, *b, *as_of));
            }
        }
    }

    let sort = spec.sort_by_value;
    let field_orders: Vec<(SortOrder, bool)> = all_fields
        .iter()
        .map(|f| spec.field_orders.iter().find(|o| o.field == **f).map(|o| (o.order.clone(), o.descending)).unwrap_or_default())
        .collect();
    let is_lookup: Vec<bool> = all_fields.iter().map(|f| spec.model_fields.iter().any(|m| &m.name == *f)).collect();
    let by_labels = |a: &Key, b: &Key, idx0: usize| -> Ordering {
        for (p, (x, y)) in a.iter().zip(b.iter()).enumerate() {
            let o = cmp_label_in(&orders[idx0 + p], numeric_key[idx0 + p], is_lookup[idx0 + p], &field_orders[idx0 + p].0, field_orders[idx0 + p].1, x, y);
            if o != Ordering::Equal {
                return o;
            }
        }
        Ordering::Equal
    };
    row_keys.sort_by(|a, b| {
        if let Some(s) = sort {
            // level by level: the group's total first, then its label
            for k in 1..=a.len() {
                // a lookup field's "(blank)" and "(no match)" stay last, whatever their totals
                if is_lookup[k - 1] {
                    let (ra, rb) = (lookup_rank(&a[k - 1]), lookup_rank(&b[k - 1]));
                    if ra != rb && (ra > 0 || rb > 0) {
                        return ra.cmp(&rb);
                    }
                }
                let total = |key: &Key| -> Option<f64> { cells.get(&(key[..k].to_vec(), Vec::new())).and_then(|v| v.get(s.value_index).copied().flatten()) };
                let (ta, tb) = (total(a), total(b));
                let o = match (ta, tb) {
                    (Some(x), Some(y)) => {
                        let o = x.partial_cmp(&y).unwrap_or(Ordering::Equal);
                        if s.descending { o.reverse() } else { o }
                    }
                    (None, None) => Ordering::Equal,
                    (None, Some(_)) => Ordering::Greater,
                    (Some(_), None) => Ordering::Less,
                };
                let o = o.then_with(|| cmp_label_in(&orders[k - 1], numeric_key[k - 1], is_lookup[k - 1], &field_orders[k - 1].0, field_orders[k - 1].1, &a[k - 1], &b[k - 1]));
                if o != Ordering::Equal {
                    return o;
                }
            }
            Ordering::Equal
        } else {
            by_labels(a, b, 0)
        }
    });
    col_keys.sort_by(|a, b| by_labels(a, b, nr));

    // the rows of the table
    let mut out_rows: Vec<RowKind> = Vec::new();
    for (n, rk) in row_keys.iter().enumerate() {
        out_rows.push(RowKind::Detail(rk.clone()));
        if spec.subtotals && nr >= 2 {
            let next = row_keys.get(n + 1);
            for k in (1..nr).rev() {
                let ends = match next {
                    Some(nx) => nx[..k] != rk[..k],
                    None => true,
                };
                if ends {
                    out_rows.push(RowKind::Subtotal(k, rk[..k].to_vec()));
                }
            }
        }
    }
    let show_grand_row = spec.column_totals && nr > 0 && !spec.values.is_empty();
    if show_grand_row {
        out_rows.push(RowKind::Grand);
    }
    if nr == 0 {
        out_rows = vec![RowKind::Grand];
    }

    // the value columns
    let multi = spec.values.len() > 1;
    let mut out_cols: Vec<(String, ColKind)> = Vec::new();
    if nc == 0 {
        for (j, v) in spec.values.iter().enumerate() {
            out_cols.push((heading(v), ColKind::Cell(Vec::new(), j)));
        }
    } else {
        for ck in &col_keys {
            if spec.values.is_empty() {
                // no Values yet: the headings of the Columns field over empty cells
                out_cols.push((key_label(ck), ColKind::Cell(ck.clone(), 0)));
            }
            for (j, v) in spec.values.iter().enumerate() {
                let name = if multi { format!("{} | {}", key_label(ck), heading(v)) } else { key_label(ck) };
                out_cols.push((name, ColKind::Cell(ck.clone(), j)));
            }
        }
        if spec.row_totals {
            for (j, v) in spec.values.iter().enumerate() {
                let name = if multi { format!("{} | {}", TOTAL_LABEL, heading(v)) } else { TOTAL_LABEL.to_string() };
                out_cols.push((name, ColKind::RowTotal(j)));
            }
        }
    }
    // names must be unique
    let mut used: HashSet<String> = spec.rows.iter().cloned().collect();
    for (name, _) in out_cols.iter_mut() {
        let base = name.clone();
        let mut n = 2;
        while !used.insert(name.clone()) {
            *name = format!("{base} ({n})");
            n += 1;
        }
    }

    // the cells by row, then by column, so a cell is found without copying its labels
    let mut by_row: HashMap<&[Option<String>], HashMap<&[Option<String>], &Vec<Option<f64>>>> = HashMap::new();
    for ((rk, ck), v) in &cells {
        by_row.entry(rk.as_slice()).or_default().insert(ck.as_slice(), v);
    }
    let at = |row: &[Option<String>], column: &[Option<String>], j: usize| -> Option<f64> { by_row.get(row)?.get(column)?.get(j).copied().flatten() };
    fn row_part(r: &RowKind) -> &[Option<String>] {
        match r {
            RowKind::Detail(k) | RowKind::Subtotal(_, k) => k,
            RowKind::Grand => &[],
        }
    }
    fn column_part(c: &ColKind) -> &[Option<String>] {
        match c {
            ColKind::Cell(k, _) => k,
            ColKind::RowTotal(_) => &[],
        }
    }
    // a cell of the table, before "show values as"
    let lookup = |r: &RowKind, c: &ColKind, j: usize| at(row_part(r), column_part(c), j);
    let denominator = |r: &RowKind, c: &ColKind, j: usize| -> Option<f64> {
        match spec.values.get(j).map(|v| v.look.show_as).unwrap_or_default() {
            PivotShowAs::NoCalculation => None,
            PivotShowAs::PctOfRowTotal => at(row_part(r), &[], j),
            PivotShowAs::PctOfColumnTotal => at(&[], column_part(c), j),
            PivotShowAs::PctOfGrandTotal => at(&[], &[], j),
        }
    };

    // label columns
    let label_names: Vec<String> = if nr == 0 { vec![NO_ROWS_COLUMN.to_string()] } else { spec.rows.clone() };
    let mut label_cols: Vec<Vec<String>> = vec![Vec::new(); label_names.len()];
    for r in &out_rows {
        let labels: Vec<String> = match r {
            RowKind::Detail(k) => k.iter().map(shown).collect(),
            RowKind::Subtotal(k, key) => {
                let mut l: Vec<String> = key.iter().map(shown).collect();
                if let Some(last) = l.last_mut() {
                    *last = format!("{} {}", last, TOTAL_LABEL);
                }
                l.resize(nr, String::new());
                let _ = k;
                l
            }
            RowKind::Grand => {
                if nr == 0 {
                    vec![NO_ROWS_LABEL.to_string()]
                } else {
                    let mut l = vec![String::new(); nr];
                    l[0] = GRAND_TOTAL_LABEL.to_string();
                    l
                }
            }
        };
        for (i, c) in label_cols.iter_mut().enumerate() {
            c.push(labels.get(i).cloned().unwrap_or_default());
        }
    }
    let mut notes: Vec<CellNote> = Vec::new();
    let mut series: Vec<Series> = label_names.iter().zip(label_cols).map(|(n, c)| Series::new(n.as_str().into(), c)).collect();
    for (name, ck) in &out_cols {
        let j = match ck {
            ColKind::Cell(_, j) | ColKind::RowTotal(j) => *j,
        };
        let show_as = spec.values.get(j).map(|v| v.look.show_as).unwrap_or_default();
        let values: Vec<Option<f64>> = out_rows
            .iter()
            .map(|r| {
                let v = lookup(r, ck, j);
                if show_as == PivotShowAs::NoCalculation {
                    v
                } else {
                    match (v, denominator(r, ck, j)) {
                        (Some(x), Some(d)) if d != 0.0 => Some(x / d * 100.0),
                        _ => None,
                    }
                }
            })
            .collect();
        let is_count = spec.values.get(j).is_some_and(|value| match &value.time {
            Some(t) => t.agg.is_count() && t.show != TimeShow::PercentChange,
            None => matches!(value.agg, PivotAgg::Count | PivotAgg::CountDistinct),
        }) && show_as == PivotShowAs::NoCalculation;
        // why a time cell is blank: its reason is the cell's tooltip
        if let Some(t) = &time_result {
            for (r, v) in values.iter().enumerate() {
                if v.is_some() {
                    continue;
                }
                let (rowpart, colpart): (Key, Key) = (
                    match &out_rows[r] {
                        RowKind::Detail(k) | RowKind::Subtotal(_, k) => k.clone(),
                        RowKind::Grand => Vec::new(),
                    },
                    match ck {
                        ColKind::Cell(k, _) => k.clone(),
                        ColKind::RowTotal(_) => Vec::new(),
                    },
                );
                if let Some(text) = t.notes.get(&(rowpart, colpart, j)) {
                    notes.push(CellNote { row: r, column: name.clone(), text: text.clone() });
                }
            }
        }
        if is_count {
            let ints: Vec<Option<i64>> = values.iter().map(|v| v.map(|x| x.round() as i64)).collect();
            series.push(Series::new(name.as_str().into(), ints));
        } else {
            series.push(Series::new(name.as_str().into(), values));
        }
    }
    let df = DataFrame::new(series).context("Could not arrange the pivot table")?;
    let row_keys: Vec<Vec<Option<String>>> = out_rows
        .iter()
        .map(|r| match r {
            RowKind::Detail(k) | RowKind::Subtotal(_, k) => k.clone(),
            RowKind::Grand => Vec::new(),
        })
        .collect();
    let col_keys: Vec<Vec<Option<String>>> = out_cols
        .iter()
        .map(|(_, c)| match c {
            ColKind::Cell(k, _) => k.clone(),
            ColKind::RowTotal(_) => Vec::new(),
        })
        .collect();
    let col_values: Vec<usize> = out_cols.iter().map(|(_, c)| match c { ColKind::Cell(_, j) | ColKind::RowTotal(j) => *j }).collect();
    let (time_rows, date_column, date_is_datetime) = match time_result {
        Some(t) => (t.rows, t.date_column, t.date_is_datetime),
        None => (HashMap::new(), String::new(), false),
    };
    Ok(PivotBuild { df, label_columns: label_names.len(), row_keys, col_keys, notes, warnings, time_rows, col_values, date_column, date_is_datetime })
}

/// Why Show rows is off on the cell of a named measure (Phase 9 M5): its number comes from several filtered series.
pub const MEASURE_NO_ROWS: &str = "This number combines several filtered series. Use Show rows on a column value instead.";

/// Whether the value column headed `col_name` of the pivot `spec` holds a named measure (its heading is the measure's name, then
/// the window, shift and show). With one value and Columns fields the headings are the column keys only, so every value column
/// is that value's.
pub fn is_measure_column(spec: &PivotSpec, col_name: &str) -> bool {
    let is_measure = |v: &PivotValue| v.time.is_some_and(|t| t.agg == TimeAgg::Measure);
    if spec.values.len() == 1 {
        return is_measure(&spec.values[0]);
    }
    let last = col_name.rsplit(" | ").next().unwrap_or(col_name);
    spec.values.iter().filter(|v| is_measure(v)).any(|v| last == v.field || last.starts_with(&format!("{} \u{b7} ", v.field)) || last.starts_with(&format!("{} (pp)", v.field)))
}

/// Why Show rows is off on the column `col_name` when it holds a named measure (Phase 13: a base measure has rows, a ratio or a
/// plan measure does not); `None` when the column is not a measure's or its rows can be listed.
pub fn measure_rows_reason(spec: &PivotSpec, col_name: &str) -> Option<String> {
    if !is_measure_column(spec, col_name) {
        return None;
    }
    let is_measure = |v: &PivotValue| v.time.is_some_and(|t| t.agg == TimeAgg::Measure);
    let value = if spec.values.len() == 1 {
        spec.values.first()?
    } else {
        let last = col_name.rsplit(" | ").next().unwrap_or(col_name);
        spec.values.iter().filter(|v| is_measure(v)).find(|v| last == v.field || last.starts_with(&format!("{} \u{b7} ", v.field)) || last.starts_with(&format!("{} (pp)", v.field)))?
    };
    measure_rows_filters(&value.field).err()
}

/// The rows behind one cell of a pivot (Phase 8 W6: "Show rows").
#[derive(Clone, Debug)]
pub struct CellRows {
    /// The pivot's own filters, then one condition per Rows and Columns field the cell stands for.
    pub conditions: Vec<crate::models::FilterCondition>,
    /// "Rows: Branch = Dhaka, Term = 1Y".
    pub title: String,
    /// Steps that follow the filter (a time cell's "Part" column).
    pub extra_steps: Vec<crate::models::TransformStep>,
    /// Said under the tab's title.
    pub note: Option<String>,
}

/// The drill level a pivot field stands for: a date part, a lookup field or a column.
fn level_of(spec: &PivotSpec, field: &str) -> crate::charts::spec::DrillLevel {
    use crate::charts::spec::DrillLevel;
    if let Some(f) = spec.date_fields.iter().find(|f| f.name == field) {
        return DrillLevel::of_part(f);
    }
    if let Some(f) = spec.model_fields.iter().find(|f| f.name == field) {
        return DrillLevel::of_model(f);
    }
    DrillLevel::column(field)
}

/// The condition "this field is `value`" for a pivot field: a date field (a part of a date column) reads its part.
fn field_condition(spec: &PivotSpec, field: &str, value: &Option<String>, keep: bool) -> crate::models::FilterCondition {
    let level = level_of(spec, field);
    level.condition(value.as_deref().unwrap_or(BLANK_LABEL), keep)
}

/// The rows a cell of the built pivot adds up: the pivot's filters and, for the cell's row and column, each field's value.
/// A subtotal row restricts only the fields it covers, a Total column and the grand total restrict none (so "Show rows" of a
/// total gives the rows of that total). `col_name` is the heading of the clicked value column.
pub fn cell_rows(spec: &PivotSpec, build: &PivotBuild, row: usize, col_name: &str) -> Result<CellRows> {
    let Some(row_key) = build.row_keys.get(row) else {
        bail!("Show rows: that cell is not in the pivot (row {}). Open the pivot again.", row + 1);
    };
    cell_rows_at(spec, build, row_key, col_name)
}

/// `cell_rows` for the Rows values a line stands for instead of a row of the table: a line of the Nested layout (Phase 9 P2). A
/// parent line has the first few Rows fields' values and gives every source row of that group, the Grand total none and gives all
/// of them; either way the pivot's own filters apply.
/// The pivot's own filters as filter conditions (a tab of the rows they keep).
pub fn filter_conditions(spec: &PivotSpec) -> Vec<crate::models::FilterCondition> {
    let mut conditions = Vec::new();
    for f in &spec.filters {
        if f.values.is_empty() {
            continue;
        }
        let level = level_of(spec, &f.field);
        let mut c = level.condition("", true);
        c.set_picked(f.values.iter().flatten().cloned().collect());
        c.or_blank = f.values.iter().any(|v| v.is_none());
        conditions.push(c);
    }
    conditions
}

pub fn cell_rows_at(spec: &PivotSpec, build: &PivotBuild, row_key: &[Option<String>], col_name: &str) -> Result<CellRows> {
    let names: Vec<String> = build.df.get_column_names().iter().map(|n| n.to_string()).collect();
    let Some(at) = names.iter().position(|n| n == col_name) else {
        bail!("Show rows: the column '{}' is not in the pivot. Open the pivot again.", col_name);
    };
    if at < build.label_columns {
        bail!("Show rows works on the value cells, not on the row labels. Double-click a number.");
    }
    let Some(col_key) = build.col_keys.get(at - build.label_columns) else {
        bail!("Show rows: the column '{}' is not in the pivot. Open the pivot again.", col_name);
    };
    if row_key.len() > spec.rows.len() {
        bail!("Show rows: that line has more values than the pivot has Rows fields. Open the pivot again.");
    }
    let value_at = build.col_values.get(at - build.label_columns).copied().unwrap_or(0);
    let time_cell = spec.values.get(value_at).is_some_and(|v| v.time.is_some());
    if time_cell {
        return time_cell_rows(spec, build, row_key, col_key, value_at);
    }
    let mut conditions = filter_conditions(spec);
    let mut parts: Vec<String> = Vec::new();
    for (i, v) in row_key.iter().enumerate() {
        if let Some(field) = spec.rows.get(i) {
            conditions.push(field_condition(spec, field, v, true));
            parts.push(format!("{} = {}", field, v.as_deref().unwrap_or(BLANK_LABEL)));
        }
    }
    for (i, v) in col_key.iter().enumerate() {
        if let Some(field) = spec.columns.get(i) {
            conditions.push(field_condition(spec, field, v, true));
            parts.push(format!("{} = {}", field, v.as_deref().unwrap_or(BLANK_LABEL)));
        }
    }
    let title = if parts.is_empty() { "Rows: all rows of the pivot".to_string() } else { format!("Rows: {}", parts.join(", ")) };
    Ok(CellRows { conditions, title, extra_steps: Vec::new(), note: None })
}

/// The rows behind a time cell (M3 follow-up): the cell's keys and filters on the other fields, and the dates its number is made
/// of. A Calendar field only picks the period, so it is not a condition: the rows are those of the dates the number reads.
fn time_cell_rows(spec: &PivotSpec, build: &PivotBuild, row_key: &[Option<String>], col_key: &[Option<String>], j: usize) -> Result<CellRows> {
    use crate::models::{CondOp, FilterCondition};
    let value = &spec.values[j];
    let calendar: HashSet<String> = match crate::model::scope().and_then(|c| c.calendar.clone()) {
        Some(cal) => crate::pivot_time::calendar_fields(spec, &cal),
        None => HashSet::new(),
    };
    // Phase 13: a base measure (a column, an aggregation, filters) has rows: the measure's own filters join the cell's
    let mut measure_filters: Vec<FilterCondition> = Vec::new();
    let mut scenario_note: Option<String> = None;
    if value.time.is_some_and(|t| t.agg == TimeAgg::Measure) {
        match measure_rows_filters(&value.field) {
            Ok(f) => measure_filters = f,
            Err(why) => bail!("{}", why),
        }
        if let Some(w) = crate::model::scope().and_then(|c| c.what_if.clone()) {
            if w.role_of(&value.field).is_some() {
                scenario_note = Some(format!("Scenario {} changes '{}' from the as-of month on; these are the actual rows, not the scenario's figures.", w.name, value.field));
            }
        }
    }
    let Some(tr) = build.time_rows.get(&(row_key.to_vec(), col_key.to_vec(), j)) else {
        bail!("Show rows: this cell is blank, so it has no rows. Point at it to see why.");
    };
    let mut conditions: Vec<FilterCondition> = Vec::new();
    for f in &spec.filters {
        if f.values.is_empty() || calendar.contains(&f.field) {
            continue;
        }
        let mut c = level_of(spec, &f.field).condition("", true);
        c.set_picked(f.values.iter().flatten().cloned().collect());
        c.or_blank = f.values.iter().any(|v| v.is_none());
        conditions.push(c);
    }
    let mut parts: Vec<String> = Vec::new();
    for (i, v) in row_key.iter().enumerate() {
        if let Some(field) = spec.rows.get(i) {
            parts.push(format!("{} = {}", field, v.as_deref().unwrap_or(BLANK_LABEL)));
            if !calendar.contains(field) {
                conditions.push(field_condition(spec, field, v, true));
            }
        }
    }
    for (i, v) in col_key.iter().enumerate() {
        if let Some(field) = spec.columns.get(i) {
            parts.push(format!("{} = {}", field, v.as_deref().unwrap_or(BLANK_LABEL)));
            if !calendar.contains(field) {
                conditions.push(field_condition(spec, field, v, true));
            }
        }
    }
    conditions.extend(measure_filters);
    let column = build.date_column.clone();
    if build.date_is_datetime {
        bail!("Show rows: '{}' is a Date and time column, so the rows of a day can't be picked from it. Convert it to a Date (Convert column type) in the data tab first.", column);
    }
    if column.is_empty() {
        bail!("Show rows: the date column of this pivot's tab is not known. Open the pivot again.");
    }
    let mut dates: Vec<String> = tr.dates.iter().map(|(d, _)| d.format("%Y-%m-%d").to_string()).collect();
    dates.sort();
    dates.dedup();
    conditions.push(FilterCondition { column: column.clone(), op: CondOp::InList, values: dates, ..Default::default() });
    let mut extra_steps = Vec::new();
    if tr.dates.iter().any(|(_, p)| p.is_some()) {
        // Period amount: the rows of the two dates it subtracts, told apart
        let end = tr.dates.iter().find(|(_, p)| *p == Some("End")).map(|(d, _)| d.format("%Y-%m-%d").to_string()).unwrap_or_default();
        extra_steps.push(crate::models::TransformStep::ConditionalColumn {
            new_col: "Part".to_string(),
            rules: vec![crate::models::CondRule { col_name: column, op: crate::models::FilterOp::Eq, compare_val: end, output_val: "End".to_string(), compare_is_col: false, values: Vec::new() }],
            fallback: "Start".to_string(),
            output_as_float: false,
            blank_result: Default::default(),
        });
    }
    let what = spec.values[j].label();
    let _ = value;
    let title = if parts.is_empty() { format!("Rows: {}", what) } else { format!("Rows: {} \u{b7} {}", parts.join(", "), what) };
    let note = match (tr.note, scenario_note) {
        (Some(a), Some(b)) => Some(format!("{} {}", a, b)),
        (Some(a), None) => Some(a.to_string()),
        (None, b) => b,
    };
    Ok(CellRows { conditions, title, extra_steps, note })
}

/// The filters of the base measure `name` that its rows are read with (Phase 13), or why its number has no rows to list: a
/// ratio or a plan measure combines several series, and a filter on a Calendar field picks days the rows cannot be cut by.
pub fn measure_rows_filters(name: &str) -> std::result::Result<Vec<crate::models::FilterCondition>, String> {
    use crate::measures::NamedMeasure;
    let Some(m) = crate::measures::find_measure(name) else {
        return Err(format!("The measure '{}' is not in the model, so it has no rows to show.", name));
    };
    match m {
        NamedMeasure::Base { filters, .. } => {
            let cal = crate::model::scope().and_then(|c| c.calendar.clone());
            if let Some(cal) = cal {
                if filters.iter().any(|f| f.lookup.as_ref().is_some_and(|l| l.lookup_tab == cal.tab)) {
                    return Err(format!("'{}' is filtered on a Calendar field, so its rows can't be listed. Filter it on a column of the tab, or use Show rows on a column value.", name));
                }
            }
            Ok(filters)
        }
        NamedMeasure::Ratio { .. } => Err(format!("'{}' is a ratio of several series, so it has no single set of rows. Use Show rows on its numerator or denominator measure.", name)),
        NamedMeasure::Plan { .. } => Err(format!("'{}' is a plan measure: the plan table's rows are not rows of this tab. Open the plan table to see them.", name)),
    }
}

/// Whether "Show rows" can read the cells of a tab (Phase 8 W6 follow-up): the tab's last pivot, and the steps that come
/// after it.
#[derive(Clone, Debug, PartialEq)]
pub enum PivotRows {
    /// The tab has no pivot (or a step does not run): there are no cells to show rows of.
    NotAPivot,
    /// The pivot is there but a later step took away what its cells stand for; the reason is in plain words.
    Unavailable(String),
    /// The cells can be read. `at` is the pivot's place among the steps, `spec` its settings, and `later_made` the columns
    /// that steps after it added, renamed or rewrote (a cell of those has no rows of its own).
    Readable { at: usize, spec: PivotSpec, later_made: Vec<String> },
}

/// Looks at the steps after a tab's last pivot. Steps that keep the pivot's row fields and its rows (filter, sort, a new column, a
/// column selection that keeps the row fields, Split date) leave "Show rows" on, because a cell is found again by its row
/// fields' values. A step that renames, drops or rewrites a row field, or makes a new table (group by, pivot, SQL, the banking
/// tools), turns it off and the reason names the step.
pub fn pivot_rows_of(steps: &[TransformStep], steps_run: usize) -> PivotRows {
    if steps_run != steps.len() {
        return PivotRows::NotAPivot;
    }
    let Some(at) = steps.iter().rposition(|s| !s.is_skipped() && matches!(s, TransformStep::PivotTable { .. })) else {
        return PivotRows::NotAPivot;
    };
    let Some(spec) = steps[at].as_pivot_spec() else { return PivotRows::NotAPivot };
    let labels: Vec<String> = if spec.rows.is_empty() { vec![NO_ROWS_COLUMN.to_string()] } else { spec.rows.clone() };
    let no = |what: String| PivotRows::Unavailable(format!("Show rows is off: {what} Take that step off the pivot tab to use it."));
    let mut later_made: Vec<String> = Vec::new();
    for s in &steps[at + 1..] {
        if s.is_skipped() {
            continue;
        }
        match s {
            TransformStep::SortRows { .. } | TransformStep::FilterRows { .. } | TransformStep::FilterGroup { .. } | TransformStep::SplitDate { .. } => {}
            TransformStep::CleanLineBreaks { columns, .. } => {
                if let Some(l) = labels.iter().find(|l| columns.contains(l)) {
                    return no(format!("a step after the pivot ({}) changes the text of '{}', a row field of the pivot.", s.title(), l));
                }
                later_made.extend(columns.iter().cloned());
            }
            TransformStep::ConditionalColumn { .. }
            | TransformStep::MathFormula { .. }
            | TransformStep::NormalizeEntity { .. } => {
                if let Some(c) = written_column(s) {
                    if labels.iter().any(|l| l == c) {
                        return no(format!("a step after the pivot ({}) writes over '{}', a row field of the pivot.", s.title(), c));
                    }
                    later_made.push(c.to_string());
                }
            }
            #[cfg(feature = "banking")]
            TransformStep::MaturityBucket { .. } | TransformStep::RateBand { .. } => {
                if let Some(c) = written_column(s) {
                    if labels.iter().any(|l| l == c) {
                        return no(format!("a step after the pivot ({}) writes over '{}', a row field of the pivot.", s.title(), c));
                    }
                    later_made.push(c.to_string());
                }
            }
            TransformStep::RenameColumn { old_name, new_name } => {
                if labels.contains(old_name) {
                    return no(format!("a step after the pivot renames '{}', a row field of the pivot, to '{}'.", old_name, new_name));
                }
                later_made.retain(|c| c != old_name);
                later_made.push(new_name.clone());
            }
            TransformStep::RoundColumn { column, .. } => {
                if labels.contains(column) {
                    return no(format!("a step after the pivot rounds '{}', a row field of the pivot.", column));
                }
            }
            TransformStep::ConvertToNumber { columns } | TransformStep::ChangeType { columns, .. } => {
                if let Some(l) = labels.iter().find(|l| columns.contains(l)) {
                    return no(format!("a step after the pivot sets '{}', a row field of the pivot, to another type.", l));
                }
                later_made.extend(columns.iter().cloned());
            }
            TransformStep::SelectAndReorderColumns { cols } => {
                if let Some(l) = labels.iter().find(|l| !cols.contains(l)) {
                    return no(format!("a step after the pivot leaves out '{}', a row field of the pivot.", l));
                }
            }
            TransformStep::PivotTable { .. } | TransformStep::GroupByPivot { .. } => {
                return no("a step after the pivot groups or pivots the table again, so its cells are not the first pivot's.".to_string());
            }
            other => {
                return no(format!("a step after the pivot ({}) makes a new table, so its cells are not the pivot's.", other.title()));
            }
        }
    }
    PivotRows::Readable { at, spec, later_made }
}

/// Finds the row of the built pivot that a row of the table on the screen (the pivot after the later steps) stands for: the
/// pivot's row fields, as text, are the key. Exactly one pivot row must match.
pub fn pivot_row_of_shown(build: &PivotBuild, shown: &DataFrame, shown_row: usize) -> Result<usize> {
    let n = build.label_columns;
    let names: Vec<String> = build.df.get_column_names().iter().take(n).map(|s| s.to_string()).collect();
    let text = |df: &DataFrame, name: &str, row: usize| -> Result<String> {
        let c = df.column(name).with_context(|| format!("Show rows: the column '{}' is no longer in the table. Open the pivot again.", name))?;
        Ok(match c.get(row) {
            Ok(AnyValue::Null) | Err(_) => String::new(),
            Ok(AnyValue::String(s)) => s.to_string(),
            Ok(AnyValue::StringOwned(s)) => s.to_string(),
            Ok(v) => format!("{}", v),
        })
    };
    if shown_row >= shown.height() {
        bail!("Show rows: that row is not in the table (row {}). Open the pivot again.", shown_row + 1);
    }
    let want: Vec<String> = names.iter().map(|n| text(shown, n, shown_row)).collect::<Result<_>>()?;
    let mut found: Option<usize> = None;
    for r in 0..build.df.height() {
        let mut same = true;
        for (n, w) in names.iter().zip(&want) {
            if text(&build.df, n, r)? != *w {
                same = false;
                break;
            }
        }
        if same {
            if found.is_some() {
                bail!("Show rows: two rows of the pivot read '{}', so this one cannot be told apart. Open the pivot again.", want.join(" / "));
            }
            found = Some(r);
        }
    }
    found.ok_or_else(|| anyhow::anyhow!("Show rows: the row '{}' is not in the pivot any more. Open the pivot again.", want.join(" / ")))
}

/// What the steps after a pivot did to its total rows (K5).
struct PivotTracking {
    /// The last pivot that has total rows, and the current names of its Rows columns.
    pivot: Option<(PivotSpec, Vec<String>)>,
    /// A step after it reshaped or rewrote the rows: its total rows can no longer be told apart.
    lost: bool,
}

/// The column a step writes (it replaces a column of that name).
fn written_column(step: &TransformStep) -> Option<&str> {
    match step {
        TransformStep::ConditionalColumn { new_col, .. }
        | TransformStep::MathFormula { new_col, .. }
        | TransformStep::NormalizeEntity { new_col, .. } => Some(new_col.as_str()),
        #[cfg(feature = "banking")]
        TransformStep::MaturityBucket { new_col, .. } | TransformStep::RateBand { new_col, .. } => Some(new_col.as_str()),
        _ => None,
    }
}

/// Follows the pivot's Rows columns through the steps. A step that keeps the rows and the label
/// columns (sort, filter, a new column, a rename of another column, a type change of another
/// column, a column selection that keeps the labels) keeps the total rows recognised; one that
/// reshapes the rows (another pivot or group, SQL, the banking tools) or rewrites a label column
/// loses them.
fn track_pivot_totals(steps: &[TransformStep]) -> PivotTracking {
    let mut t = PivotTracking { pivot: None, lost: false };
    for s in steps {
        if s.is_skipped() {
            continue;
        }
        if t.lost {
            // lost for good, unless a new pivot starts afresh
            if let TransformStep::PivotTable { .. } = s {
                t = pivot_tracking_of(s);
            }
            continue;
        }
        let Some((_, labels)) = t.pivot.as_mut() else {
            // (a pivot without total rows has nothing to lose; any other step before one changes nothing)
            if let TransformStep::PivotTable { .. } = s {
                t = pivot_tracking_of(s);
            }
            continue;
        };
        match s {
            TransformStep::PivotTable { .. } => t = pivot_tracking_of(s),
            // (Split date adds new columns and never writes one that exists)
            TransformStep::SortRows { .. } | TransformStep::FilterRows { .. } | TransformStep::FilterGroup { .. } | TransformStep::CleanLineBreaks { .. } | TransformStep::SplitDate { .. } => {}
            TransformStep::ConditionalColumn { .. }
            | TransformStep::MathFormula { .. }
            | TransformStep::NormalizeEntity { .. } => {
                if written_column(s).is_some_and(|c| labels.iter().any(|l| l == c)) {
                    t.lost = true;
                }
            }
            #[cfg(feature = "banking")]
            TransformStep::MaturityBucket { .. } | TransformStep::RateBand { .. } => {
                if written_column(s).is_some_and(|c| labels.iter().any(|l| l == c)) {
                    t.lost = true;
                }
            }
            TransformStep::RenameColumn { old_name, new_name } => {
                if let Some(l) = labels.iter_mut().find(|l| *l == old_name) {
                    *l = new_name.clone();
                }
            }
            TransformStep::RoundColumn { column, .. } => {
                if labels.contains(column) {
                    t.lost = true;
                }
            }
            TransformStep::ConvertToNumber { columns } | TransformStep::ChangeType { columns, .. } => {
                if columns.iter().any(|c| labels.contains(c)) {
                    t.lost = true;
                }
            }
            TransformStep::SelectAndReorderColumns { cols } => {
                if labels.iter().any(|l| !cols.contains(l)) {
                    t.lost = true;
                }
            }
            _ => t.lost = true,
        }
    }
    t
}

fn pivot_tracking_of(step: &TransformStep) -> PivotTracking {
    match step.as_pivot_spec() {
        // only a pivot with Rows has total rows (without Rows its one row, "All rows", is data), and only with Values a Grand total
        Some(spec) if !spec.rows.is_empty() && ((spec.column_totals && !spec.values.is_empty()) || (spec.subtotals && spec.rows.len() >= 2)) => {
            let labels = spec.rows.clone();
            PivotTracking { pivot: Some((spec, labels)), lost: false }
        }
        _ => PivotTracking { pivot: None, lost: false },
    }
}

/// The note shown with the summary row and in the status bar when the total rows of a pivot can no
/// longer be recognised (a later step reshaped the table).
pub const PIVOT_TOTALS_WARNING: &str = "Pivot totals may be included in these totals";

/// True when the tab has a pivot with total rows and a later step lost track of them.
pub fn pivot_totals_lost(steps: &[TransformStep]) -> bool {
    let t = track_pivot_totals(steps);
    t.lost && t.pivot.is_some()
}

/// A boolean expression that is true on the rows of a pivot that are totals (a subtotal or the
/// Grand total), for a tab whose last pivot is followed only by steps that keep its Rows columns
/// and its rows (`track_pivot_totals`). `None` when the tab has no such pivot, or the pivot has no
/// total rows, or a later step lost them (`pivot_totals_lost`).
///
/// The rows are told apart by their labels: a detail row has a label in every Rows column (a blank
/// is written "(blank)"), a subtotal or the Grand total leaves the last Rows column empty; with a
/// single Rows field the Grand total row is the label "Grand total".
pub fn total_rows_expr(steps: &[TransformStep]) -> Option<Expr> {
    let t = track_pivot_totals(steps);
    if t.lost {
        return None;
    }
    let (spec, labels) = t.pivot?;
    let nr = labels.len();
    if nr == 1 {
        return spec.column_totals.then(|| col(labels[0].as_str()).cast(DataType::String).eq(lit(GRAND_TOTAL_LABEL)).fill_null(false));
    }
    (spec.subtotals || spec.column_totals).then(|| col(labels[nr - 1].as_str()).cast(DataType::String).eq(lit("")).fill_null(false))
}

/// The pivot's rows without its totals (all rows when the tab has no pivot totals).
pub fn without_total_rows(lf: LazyFrame, steps: &[TransformStep]) -> LazyFrame {
    match total_rows_expr(steps) {
        Some(t) => lf.filter(t.not()),
        None => lf,
    }
}

/// The pivot as a step of a pipeline: the table, then lazy again.
/// The pivot's input: the table with its date fields (W2) added as columns.
pub fn pivot_input(lf: LazyFrame, spec: &PivotSpec) -> Result<LazyFrame> {
    if spec.date_fields.is_empty() && spec.model_fields.is_empty() {
        return Ok(lf);
    }
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types for this pivot")?;
    let lf = if spec.date_fields.is_empty() { lf } else { crate::dates::with_date_fields(lf, &spec.date_fields, &schema, "Pivot")? };
    // lookup fields (M1): a field that labels (Rows, Columns, Filters) is text with "(no match)"; one that is only a Values field keeps its type
    let wants = spec.model_fields.iter().filter(|f| spec.uses_field(&f.name)).map(|f| crate::model::LookupWant {
        field: f.clone(),
        out: f.name.clone(),
        as_: if spec.labels_with(&f.name) { crate::model::LookupAs::Text } else { crate::model::LookupAs::Raw },
        unmatched_out: None,
        blank_key_out: None,
    });
    crate::model::with_lookup_columns(lf, &wants.collect::<Vec<_>>(), "Pivot")
}

/// The last date of each date column of the table before the pivot's filters: a closing balance is read on it, whatever rows the filters
/// leave. A filter on the date itself (or a part of it, or the Calendar) is the reader's own choice of date, so it is kept. Empty
/// when there is no filter.
pub(crate) fn last_dates(lf: &LazyFrame, spec: &PivotSpec, schema: &Schema) -> Result<crate::formula_measures::LastDates> {
    let mut out = crate::formula_measures::LastDates::new();
    if spec.filters.iter().all(|f| f.values.is_empty()) {
        return Ok(out);
    }
    let calendar = crate::model::scope().and_then(|c| c.calendar.as_ref().map(|k| k.tab.clone())).filter(|t| !t.is_empty());
    let on_calendar = |field: &str| spec.model_fields.iter().any(|f| f.name == field && Some(&f.lookup_tab) == calendar.as_ref());
    let columns: Vec<String> = schema.iter().filter(|(_, t)| dtype_is_date(t)).map(|(n, _)| n.to_string()).collect();
    let mut exprs = Vec::new();
    for (i, c) in columns.iter().enumerate() {
        let picks = |f: &&crate::models::PivotFilter| f.field == *c || on_calendar(&f.field) || spec.date_fields.iter().any(|d| d.name == f.field && d.column == *c);
        let dates = PivotSpec { filters: spec.filters.iter().filter(picks).cloned().collect(), ..Default::default() };
        let day = col(c.as_str()).cast(DataType::Date).cast(DataType::Int32);
        exprs.push(match filter_predicate(&dates, schema) { Some(p) => day.filter(p), None => day }.max().alias(format!("__d{i}")));
    }
    if exprs.is_empty() {
        return Ok(out);
    }
    let df = lf.clone().select(exprs).collect().context("The last date of the table could not be read")?;
    for (i, c) in columns.into_iter().enumerate() {
        if let Some(d) = df.column(&format!("__d{i}"))?.i32()?.get(0).and_then(crate::dates::date_from_days) {
            out.insert(c, d);
        }
    }
    Ok(out)
}

/// R11: the cells of the formula measures in Values. The measure reads the pivot's rows (its filters applied, its lookup and date
/// fields added) with each Rows and Columns field as the text the pivot shows (a blank as "(blank)"), so a cell's labels are its
/// filter context: the cell of Dhaka is the measure with Region = Dhaka, a subtotal or total has fewer labels. The formula engine
/// groups the table once per aggregation and reads each cell from that.
fn fill_formula_cells(lf: LazyFrame, spec: &PivotSpec, schema: &Schema, cells: &mut Cells) -> Result<()> {
    let last = last_dates(&lf, spec, schema)?;
    let lf = match filter_predicate(spec, schema) {
        Some(p) => lf.filter(p),
        None => lf,
    };
    let fields: Vec<&String> = spec.rows.iter().chain(spec.columns.iter()).collect();
    let as_text: Vec<Expr> = fields.iter().map(|f| key_text_expr(f, schema.get(f.as_str()).unwrap_or(&DataType::String)).fill_null(lit(BLANK_LABEL)).alias(f.as_str())).collect();
    let mut lf = lf.with_columns(as_text);
    let needed = crate::formula_measures::columns_named(schema, &spec.data_tab, &fields);
    lf = lf.select(needed.iter().map(|c| col(c.as_str())).collect::<Vec<_>>());
    let mut df = lf.collect().context("Pivot: could not read the rows for the measures")?;
    // a filter can leave the columns in pieces of different sizes, which the engine's streaming group-by does not take
    df.as_single_chunk_par();
    for (j, v) in spec.values.iter().enumerate() {
        if v.agg != PivotAgg::Formula || v.time.is_some() {
            continue;
        }
        let mut run = crate::formula_measures::MeasureRun::new_on(&v.field, df.clone(), &spec.data_tab, &last).map_err(|e| anyhow::anyhow!("Pivot: {:#}", e))?;
        for ((rk, ck), vals) in cells.iter_mut() {
            let mut ctx = crate::formula_measures::FilterContext::new();
            for (i, k) in rk.iter().enumerate() {
                ctx.insert(spec.rows[i].clone(), k.clone().unwrap_or_else(|| BLANK_LABEL.to_string()));
            }
            for (i, k) in ck.iter().enumerate() {
                if let Some(f) = spec.columns.get(i) {
                    ctx.insert(f.clone(), k.clone().unwrap_or_else(|| BLANK_LABEL.to_string()));
                }
            }
            let x = run.at(&ctx).map_err(|e| anyhow::anyhow!("Pivot: [{}]: {:#}", v.field, e))?;
            if let Some(slot) = vals.get_mut(j) {
                *slot = x.as_number().filter(|n| n.is_finite());
            }
        }
    }
    Ok(())
}

pub fn apply_pivot_table(lf: LazyFrame, spec: &PivotSpec) -> Result<LazyFrame> {
    Ok(build_pivot(lf, spec)?.df.lazy())
}

/// For each weighted-average value field: how many cells (groups of Rows × Columns) have weights
/// of both signs, and so no rate. For the status-bar note.
pub fn pivot_mixed_sign_cells(rows: impl Into<InputRows>, spec: &PivotSpec) -> Result<Vec<(String, usize)>> {
    let rows = rows.into();
    let mut lf = pivot_input(rows.lazy()?, spec)?;
    let schema = lf.collect_schema().context("Could not read the column types for this pivot")?;
    validate_pivot(&schema, spec)?;
    if !spec.values.iter().any(|v| v.agg == PivotAgg::WeightedAvg) {
        return Ok(Vec::new());
    }
    let (nr, nc) = (spec.rows.len(), spec.columns.len());
    let keys: Vec<usize> = (0..nr + nc).collect();
    let fast = match &rows {
        InputRows::Kept(t) => crate::fast_pivot::levels(t, spec, &schema, std::slice::from_ref(&keys), &[])?.and_then(|mut v| v.pop()),
        InputRows::Lazy(_) => None,
    };
    let df = match fast {
        Some(df) => df,
        None => aggregate(&working_frame(lf, spec, &schema), crate::merged_rows::is_merged(&schema), spec, &keys, &[]).collect().context("Could not check the weights for mixed signs")?,
    };
    let mut out = Vec::new();
    for (j, v) in spec.values.iter().enumerate() {
        if v.agg != PivotAgg::WeightedAvg {
            continue;
        }
        let n = df
            .column(&format!("__m{j}"))
            .ok()
            .and_then(|c| c.i64().ok().map(|c| c.into_iter().flatten().filter(|m| *m > 0).count()))
            .unwrap_or(0);
        if n > 0 {
            out.push((v.label(), n));
        }
    }
    Ok(out)
}

/// The distinct values of a field for the Filters checklist, as text (`None` = blank), in natural
/// order with blank last, at most `limit` of them; the flag says there are more.
pub fn distinct_field_values(lf: LazyFrame, field: &str, limit: usize) -> Result<(Vec<Option<String>>, bool)> {
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types")?;
    let dt = schema
        .get(field)
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("Column '{}' was not found.", field))?;
    let numeric = dtype_is_numeric(&dt) || dtype_is_date(&dt);
    let order = key_order_expr(field, &dt).unwrap_or(lit(NULL).cast(DataType::Float64));
    let df = lf
        .select([key_text_expr(field, &dt).alias("__k"), order.alias("__o")])
        .group_by([col("__k")])
        .agg([col("__o").first()])
        .sort([if numeric { "__o" } else { "__k" }], SortMultipleOptions::default().with_nulls_last(true))
        .limit((limit + 1) as IdxSize)
        .collect()
        .with_context(|| format!("Could not list the values of '{}'", field))?;
    let texts: Vec<Option<String>> = df.column("__k")?.str()?.into_iter().map(|v| v.map(str::to_string)).collect();
    let orders: Vec<Option<f64>> = df.column("__o")?.f64()?.into_iter().collect();
    let mut order_map: HashMap<Option<String>, f64> = HashMap::new();
    for (t, o) in texts.iter().zip(orders.iter()) {
        if let Some(o) = o {
            order_map.insert(t.clone(), *o);
        }
    }
    let mut values = texts;
    values.sort_by(|a, b| cmp_label(&order_map, numeric, &SortOrder::Natural, a, b));
    let more = values.len() > limit;
    values.truncate(limit);
    Ok((values, more))
}

/// How one value column of a pivot is shown. The pivot's columns carry names of banks or buckets,
/// which say nothing about money or rates, so each one gets an explicit format: a share as a
/// percentage, a count as a whole number, a rate as it is (never divided into Crore), and money
/// in the pivot's scale (or the global one).
pub fn pivot_value_format(v: &PivotValue, decimals: usize, marked_rate: &dyn Fn(&str) -> bool) -> ColumnFormatSpec {
    let decimals = v.look.decimals.map_or(decimals, |d| d.min(PIVOT_MAX_DECIMALS) as usize);
    let percent = v.look.decimals.map_or(2, |d| d.min(PIVOT_MAX_DECIMALS) as usize);
    if v.look.show_as != PivotShowAs::NoCalculation {
        return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: percent };
    }
    if v.time.is_some_and(|t| t.show == TimeShow::PercentChange) {
        return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: percent };
    }
    if v.agg == PivotAgg::Formula && v.time.is_none() {
        // R11: a formula measure as a number with commas (its own kind says nothing about the unit)
        return ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: percent };
    }
    if v.time.is_some_and(|t| t.agg == TimeAgg::Measure) {
        // a named measure (M5): a percent ratio in percent (a difference of two is in percentage points), a plain ratio as a number,
        // a base measure as the column it adds up
        match crate::measures::find_measure(&v.field) {
            Some(crate::measures::NamedMeasure::Ratio { format: crate::measures::RatioFormat::Percent, .. }) => return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: percent },
            Some(crate::measures::NamedMeasure::Ratio { .. }) => return ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: percent },
            Some(crate::measures::NamedMeasure::Base { column, aggregation, .. }) => {
                if aggregation.is_count() {
                    return ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: v.look.decimals.map_or(0, |_| percent) };
                }
                return match classify_column_auto_format(&column) {
                    MetricFormatType::Auto => ColumnFormatSpec { fmt_type: v.look.scale.format_type().unwrap_or(MetricFormatType::Auto), decimals },
                    other => ColumnFormatSpec { fmt_type: other, decimals },
                };
            }
            Some(crate::measures::NamedMeasure::Plan { show, actual, column, .. }) => {
                // a budget or target: % achieved in percent; the plan and the difference as the actual is shown (a percent ratio in percent)
                if show == crate::measures::PlanShow::PercentAchieved {
                    return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: percent };
                }
                match crate::measures::find_measure(&actual) {
                    Some(crate::measures::NamedMeasure::Ratio { format: crate::measures::RatioFormat::Percent, .. }) => return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: percent },
                    Some(crate::measures::NamedMeasure::Ratio { .. }) => return ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: percent },
                    _ => {}
                }
                return match classify_column_auto_format(&column) {
                    MetricFormatType::Auto => ColumnFormatSpec { fmt_type: v.look.scale.format_type().unwrap_or(MetricFormatType::Auto), decimals },
                    other => ColumnFormatSpec { fmt_type: other, decimals },
                };
            }
            None => {}
        }
    }
    if matches!(v.agg, PivotAgg::Count | PivotAgg::CountDistinct) && v.time.is_none() || v.time.is_some_and(|t| t.agg.is_count()) {
        return ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: v.look.decimals.map_or(0, |_| percent) };
    }
    // RS: a column the owner marked Rate % is a percent, whatever its name says
    if marked_rate(&v.field) && v.time.is_none() && !matches!(v.agg, PivotAgg::Formula) {
        return ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals };
    }
    match classify_column_auto_format(&v.field) {
        MetricFormatType::Auto => ColumnFormatSpec { fmt_type: v.look.scale.format_type().unwrap_or(MetricFormatType::Auto), decimals },
        other => ColumnFormatSpec { fmt_type: other, decimals },
    }
}

/// The formats of the value columns of a pivot result with these `columns` (all columns of the
/// result: the label columns come first).
pub fn pivot_column_formats(spec: &PivotSpec, columns: &[String], decimals: usize, marked_rate: &dyn Fn(&str) -> bool) -> Vec<(String, ColumnFormatSpec)> {
    let label_n = spec.rows.len().max(1);
    if spec.values.is_empty() {
        return Vec::new();
    }
    columns
        .iter()
        .skip(label_n)
        .enumerate()
        .map(|(p, name)| (name.clone(), pivot_value_format(&spec.values[p % spec.values.len()], decimals, marked_rate)))
        .collect()
}

// ------------------------------------------------------------------ converting an old pivot step

/// What converting an old "Group/Pivot" step (`GroupByPivot`) to the new pivot (`PivotTable`) does:
/// the new settings, the output columns whose names change, and what the new pivot cannot keep.
#[derive(Clone, Debug, PartialEq)]
pub struct PivotConversion {
    pub spec: PivotSpec,
    /// (old column name, new column name), only the columns whose name changes.
    pub renames: Vec<(String, String)>,
    /// Other changes the owner must know about before confirming.
    pub notes: Vec<String>,
}

/// Plans the conversion of an old `GroupByPivot` step. Nothing is changed here; the caller shows
/// `renames` and `notes` and replaces the step only after the user confirms. A step the new
/// pivot cannot express exactly is refused with the reason.
pub fn convert_group_by_pivot(step: &TransformStep) -> Result<PivotConversion> {
    let TransformStep::GroupByPivot { group_cols, pivot_col, aggs, sort_by_col, top_n } = step.inner() else {
        bail!("Only an old Group/Pivot step can be converted.");
    };
    if group_cols.is_empty() {
        bail!("This Group/Pivot step has no grouping columns, so there is nothing to convert. Tick the grouping columns first.");
    }
    if aggs.is_empty() {
        bail!("This Group/Pivot step has no metrics, so there is nothing to convert. Add a metric first.");
    }
    let pct_count = aggs.iter().filter(|a| a.func == AggFunc::PctOfTotal).count();
    if pct_count != 0 && pct_count != aggs.len() {
        bail!(
            "This step mixes '% of total' metrics with other metrics. The new pivot shows all its values the same way ('Show values as'), so it cannot keep both. Split the step in two or remove one kind, then convert."
        );
    }
    let mut values: Vec<PivotValue> = Vec::with_capacity(aggs.len());
    for a in aggs {
        let (agg, weight_col) = match a.func {
            AggFunc::Sum | AggFunc::PctOfTotal => (PivotAgg::Sum, None),
            AggFunc::Count => (PivotAgg::Count, None),
            AggFunc::Mean => (PivotAgg::Average, None),
            AggFunc::Min => (PivotAgg::Min, None),
            AggFunc::Max => (PivotAgg::Max, None),
            AggFunc::WeightedAvg => {
                let w = a.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()).ok_or_else(|| {
                    anyhow::anyhow!("The metric '{}' is a weighted average without a weight column; choose one before converting.", a.alias)
                })?;
                (PivotAgg::WeightedAvg, Some(w.to_string()))
            }
        };
        let show_as = if pct_count > 0 { PivotShowAs::PctOfColumnTotal } else { PivotShowAs::NoCalculation };
        let v = PivotValue { field: a.target_col.clone(), agg, weight_col, time: None, look: ValueLook { show_as, ..Default::default() } };
        if values.iter().any(|o| o.label() == v.label()) {
            bail!(
                "The metrics '{}' and another one both calculate '{}'. The new pivot allows each calculation once; remove one, then convert.",
                a.alias,
                v.label()
            );
        }
        values.push(v);
    }
    let renames: Vec<(String, String)> = aggs
        .iter()
        .zip(&values)
        .filter(|(a, v)| a.alias != v.label())
        .map(|(a, v)| (a.alias.clone(), v.label()))
        .collect();
    let mut notes: Vec<String> = Vec::new();
    let mut sort_by_value = None;
    if let Some(sc) = sort_by_col.as_deref() {
        match aggs.iter().position(|a| a.alias == sc) {
            Some(i) => sort_by_value = Some(PivotSortByValue { value_index: i, descending: true }),
            None => notes.push(format!("The old step sorts by '{sc}', which is not a metric; the new pivot sorts the rows by their labels instead.")),
        }
    }
    if let Some(n) = top_n.filter(|n| *n > 0) {
        notes.push(format!("Top {n}: the new pivot has no Top-N limit, so it shows every row, not the first {n}."));
    }
    if pivot_col.as_deref().map(str::trim).is_some_and(|p| !p.is_empty()) {
        notes.push("The old step's pivot column was never used for the output; the new pivot has no Columns field set.".to_string());
    }
    if aggs.iter().any(|a| a.format_spec.fmt_type != MetricFormatType::Auto || a.format_spec.decimals != 2) {
        notes.push("Each metric's own format and decimals are replaced by the new pivot's Scale (as in View).".to_string());
    }
    if pct_count > 0 {
        notes.push("'% of total' metrics become Sum values shown as '% of column total' (the same shares, not rounded to 2 decimals in the data).".to_string());
    }
    notes.push("Rows are listed in natural label order, and the new pivot adds no Grand total row or Total column (switch them on with Edit pivot).".to_string());
    Ok(PivotConversion {
        spec: PivotSpec {
            rows: group_cols.clone(),
            columns: Vec::new(),
            values,
            filters: Vec::new(),
            row_totals: false,
            column_totals: false,
            subtotals: false,
            sort_by_value,
            field_orders: Vec::new(),
            date_fields: Vec::new(),
            model_fields: Vec::new(),
            layout: PivotLayout::SideBySide,
            data_tab: String::new(),
            display: PivotDisplay::default(),
        },
        renames,
        notes,
    })
}
