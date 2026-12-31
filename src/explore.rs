//! DS6: Auto-explore (the X-ray) — offline, deterministic, rule-based starter dashboard composer.
//!
//! Profiles any Polars `DataFrame` without AI, recognises banking shapes (deposit, advances,
//! trial balance, investment, maturity ladder) or general BI tables, composes at most 12
//! reconciled tiles on a 3×4 grid, and fails loudly with a notice tile when a column is
//! all-null or mixed-type.

use crate::charts::spec::{ChartAgg, ChartKind, ChartSpec};
use crate::dashboard::{DashItem, DashItemKind, DashPage, DashRect, PageFilter, PageLayout, TableChartSpec, TextSize, TextSpec, GRID_GAP, PAGE_W};
use crate::dates::{CalendarSettings, DateFieldRef, DatePart};
use crate::kpi::{KpiSource, KpiSpec, KpiUnit, TableStat};
use crate::models::{PivotAgg, PivotValue};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

pub const MAX_EXPLORE_TILES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnRole {
    Date,
    Measure,
    Rate,
    Dimension,
    Identifier,
    Flag,
    Text,
    MixedBad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TableShape {
    Deposit,
    Advances,
    TrialBalance,
    Investment,
    MaturityLadder,
    Generic,
}

impl TableShape {
    pub fn label(self) -> &'static str {
        match self {
            TableShape::Deposit => "Deposit portfolio",
            TableShape::Advances => "Loans & advances",
            TableShape::TrialBalance => "Trial balance",
            TableShape::Investment => "Investment book",
            TableShape::MaturityLadder => "Maturity ladder",
            TableShape::Generic => "General table",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnProfile {
    pub name: String,
    pub role: ColumnRole,
    pub null_count: usize,
    pub distinct_count: usize,
    pub sum: Option<f64>,
    pub mean: Option<f64>,
    pub top3_share: Option<f64>,
    pub interestingness: f64,
    pub bad_reason: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ExploreTileKind {
    KpiSum { field: String, total: f64 },
    KpiCount { total_rows: usize },
    KpiMean {
        field: String,
        mean: f64,
        /// R4: the balance column the rate is weighted by, as MicroParquet weights rates; `None` = a plain average.
        #[serde(default)]
        weight: Option<String>,
    },
    KpiTopShare { dim: String, measure: String, top_k: usize, share_pct: f64 },
    Trend {
        date_col: String,
        measure: String,
        series: Option<String>,
        /// R3: the points of the line: each date, each month or each year (whichever keeps the line readable).
        #[serde(default)]
        grain: TrendGrain,
    },
    TopBar { dim: String, measure: String, top_n: usize, reconciled_sum: f64 },
    Donut { dim: String, measure: String, reconciled_sum: f64 },
    Histogram { measure: String },
    DataQuality { flagged_cols: Vec<(String, usize)>, total_rows: usize },
    Notice { message: String },
}

/// The points of a trend line (R3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrendGrain {
    #[default]
    Day,
    Month,
    Year,
}

/// A trend shows each date when there are at most this many, else each month when there are at most `TREND_MAX_MONTHS`, else each year.
pub const TREND_MAX_DATES: usize = 36;
pub const TREND_MAX_MONTHS: usize = 120;
/// A trend's Top N: more than any trend has points, so none of them folds into "Other".
const TREND_ALL_POINTS: usize = 100_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExploreTile {
    pub id: String,
    pub title: String,
    pub why: String,
    pub kind: ExploreTileKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExplorePlan {
    pub table_name: String,
    pub shape: TableShape,
    pub total_rows: usize,
    pub as_of_col: Option<String>,
    pub as_of_latest: Option<String>,
    pub main_measure: Option<String>,
    pub table_total: Option<f64>,
    pub profiles: Vec<ColumnProfile>,
    pub tiles: Vec<ExploreTile>,
    pub page_filters: Vec<String>,
    pub dropped_tiles: Vec<String>,
    pub banner: String,
}

fn name_has_any(lower: &str, keys: &[&str]) -> bool {
    keys.iter().any(|k| lower.contains(k))
}

/// A rate is stored in percent (9.5 = 9.5%), so its card says "9.50%", as the Data page does.
fn rate_unit(field: &str) -> KpiUnit {
    if crate::treat_as::is_rate(None, field) { KpiUnit::Percent } else { KpiUnit::AsIs }
}

fn is_rate_name(lower: &str) -> bool {
    name_has_any(lower, &["rate", "yield", "apr", "margin", "ratio", "pct", "percent", "bps", "spread", "nim", "roe", "roa"])
}

fn is_measure_name(lower: &str) -> bool {
    name_has_any(
        lower,
        &[
            "balance", "amount", "amt", "outstanding", "principal", "revenue", "sales",
            "profit", "cost", "debit", "credit", "value", "deposit", "loan", "advance",
            "limit", "exposure", "provision", "ecl", "total", "net", "gross", "nav", "mv",
        ],
    )
}

fn is_date_name(lower: &str) -> bool {
    name_has_any(lower, &["date", "as_of", "asof", "month", "period", "maturity", "report_dt", "txn_dt"])
}

fn is_id_name(lower: &str) -> bool {
    lower == "id"
        || lower.ends_with("_id")
        || lower.ends_with("_no")
        || lower.ends_with("_num")
        || lower.ends_with("_code")
        || name_has_any(lower, &["account_no", "acct_no", "cif", "customer_id", "txn_id", "gl_code"])
}

fn is_flag_name(lower: &str) -> bool {
    lower.starts_with("is_") || lower.starts_with("has_") || name_has_any(lower, &["flag", "active", "defaulted"])
}

fn detect_mixed_string_column(s: &Series) -> Option<String> {
    let Ok(ca) = s.str() else { return None };
    let mut num_like = 0usize;
    let mut text_like = 0usize;
    let mut inspected = 0usize;
    for val in ca.into_iter().flatten() {
        let t = val.trim();
        if t.is_empty() {
            continue;
        }
        inspected += 1;
        if inspected > 500 {
            break;
        }
        let cleaned = t.replace(',', "");
        if cleaned.parse::<f64>().is_ok() {
            num_like += 1;
        } else {
            text_like += 1;
        }
    }
    if inspected >= 4 && num_like >= 2 && text_like >= 2 {
        Some(format!(
            "Column '{}' mixes numeric ({}) and text ({}) values",
            s.name(),
            num_like,
            text_like
        ))
    } else {
        None
    }
}

/// Profiles every column of `df` deterministically (no RNG, no AI).
pub fn profile_columns(df: &DataFrame) -> Vec<ColumnProfile> {
    let n_rows = df.height();
    let mut out = Vec::with_capacity(df.width());

    for s in df.get_columns() {
        let name = s.name().to_string();
        let lower = name.to_ascii_lowercase();
        let null_count = s.null_count();
        let non_null = n_rows.saturating_sub(null_count);
        let distinct_count = s.n_unique().unwrap_or(0);

        if non_null == 0 && n_rows > 0 {
            out.push(ColumnProfile {
                name,
                role: ColumnRole::MixedBad,
                null_count,
                distinct_count: 0,
                sum: None,
                mean: None,
                top3_share: None,
                interestingness: 0.0,
                bad_reason: Some(format!("Column '{}' is 100% null ({} rows)", s.name(), crate::models::format_with_commas(n_rows as f64, 0))),
            });
            continue;
        }

        let dt = s.dtype();
        let is_num = dt.is_numeric();
        let is_dt = matches!(dt, DataType::Date | DataType::Datetime(_, _));

        let (role, bad_reason) = if is_dt || (!is_num && is_date_name(&lower)) {
            (ColumnRole::Date, None)
        } else if matches!(dt, DataType::Boolean) || (is_flag_name(&lower) && distinct_count <= 3) {
            (ColumnRole::Flag, None)
        } else if is_num {
            if is_id_name(&lower) {
                (ColumnRole::Identifier, None)
            } else if is_rate_name(&lower) || crate::summary::is_rate_like_name(&name) {
                (ColumnRole::Rate, None)
            } else if is_measure_name(&lower) || dt.is_float() || distinct_count > 10 {
                (ColumnRole::Measure, None)
            } else if distinct_count <= 2 {
                (ColumnRole::Flag, None)
            } else {
                (ColumnRole::Measure, None)
            }
        } else if let Some(why) = detect_mixed_string_column(s) {
            (ColumnRole::MixedBad, Some(why))
        } else if is_id_name(&lower) || (non_null > 20 && distinct_count as f64 / non_null as f64 > 0.85) {
            (ColumnRole::Identifier, None)
        } else if distinct_count >= 2 && distinct_count <= 50 {
            (ColumnRole::Dimension, None)
        } else {
            (ColumnRole::Text, None)
        };

        let (sum, mean) = if is_num {
            if let Ok(f) = s.cast(&DataType::Float64) {
                if let Ok(ca) = f.f64() {
                    (ca.sum(), ca.mean())
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        // Score dimensions: 3..=20 distinct values is ideal; bonus for known analytical dimensions.
        let interestingness = if role == ColumnRole::Dimension {
            let card_score = if (3..=20).contains(&distinct_count) {
                100.0 - ((distinct_count as f64 - 8.0).abs() * 2.5)
            } else if distinct_count == 2 {
                55.0
            } else {
                (60.0 - (distinct_count as f64 - 20.0)).max(10.0)
            };
            let bonus = if name_has_any(
                &lower,
                &["branch", "product", "segment", "region", "wing", "category", "cl_status", "bucket", "tenor", "gl_head", "account_type", "channel"],
            ) {
                25.0
            } else {
                0.0
            };
            let null_penalty = if n_rows > 0 { (null_count as f64 / n_rows as f64) * 40.0 } else { 0.0 };
            (card_score + bonus - null_penalty).max(0.0)
        } else {
            0.0
        };

        out.push(ColumnProfile {
            name,
            role,
            null_count,
            distinct_count,
            sum,
            mean,
            top3_share: None,
            interestingness,
            bad_reason,
        });
    }
    out
}

/// Recognises banking table shapes (deposit, advances, trial balance, investment, maturity ladder)
/// or falls back to `TableShape::Generic`.
pub fn detect_shape(profiles: &[ColumnProfile]) -> TableShape {
    let names: Vec<String> = profiles.iter().map(|p| p.name.to_ascii_lowercase()).collect();
    let has = |keys: &[&str]| names.iter().any(|n| name_has_any(n, keys));

    if has(&["bucket", "tenor", "maturity_bucket", "gap_bucket"]) && has(&["inflow", "outflow", "balance", "amount"]) {
        return TableShape::MaturityLadder;
    }
    if has(&["gl_code", "gl_head", "account_head"]) && has(&["debit", "credit", "closing_balance", "balance"]) {
        return TableShape::TrialBalance;
    }
    if has(&["cl_status", "dpd", "overdue", "sanction", "loan", "advance", "provision", "ecl"]) {
        return TableShape::Advances;
    }
    if has(&["deposit", "casa", "fdr", "tdr", "savings", "mudaraba"]) {
        return TableShape::Deposit;
    }
    if has(&["isin", "coupon", "bond", "tbill", "treasury", "face_value", "market_value", "book_value"]) {
        return TableShape::Investment;
    }
    TableShape::Generic
}

/// The sum of `measure` for each value of `dim` over the whole table, largest absolute sum first. A blank or empty
/// `dim` is one group, "(blank)"; a measure cell that is blank, NaN or infinite is left out. One Polars group-by, so it is
/// the same number on a 1,000-row and a 1,000,000-row table.
pub fn group_sums(lf: LazyFrame, dim: &str, measure: &str) -> Result<Vec<(String, f64)>, String> {
    let k = col(dim).cast(DataType::String);
    let df = lf
        .select([
            when(k.clone().is_null().or(k.clone().eq(lit(""))))
                .then(lit("(blank)"))
                .otherwise(k)
                .alias("__k"),
            col(measure).cast(DataType::Float64).alias("__v"),
        ])
        .filter(col("__v").is_not_null().and(col("__v").is_finite()))
        .group_by([col("__k")])
        .agg([col("__v").sum()])
        .collect()
        .map_err(|e| format!("Could not add up '{measure}' by '{dim}': {e}"))?;
    let keys = df.column("__k").and_then(|c| c.str().cloned()).map_err(|e| format!("Could not read the groups of '{dim}': {e}"))?;
    let vals = df.column("__v").and_then(|c| c.f64().cloned()).map_err(|e| format!("Could not read the sums of '{measure}': {e}"))?;
    let mut rows: Vec<(String, f64)> = keys
        .into_iter()
        .zip(&vals)
        .map(|(k, v)| (k.unwrap_or("(blank)").to_string(), v.unwrap_or(0.0)))
        .collect();
    rows.sort_by(|a, b| {
        b.1.abs()
            .partial_cmp(&a.1.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(&b.0))
    });
    Ok(rows)
}

/// The share, in percent, of the absolute sums of the top `k` groups (from `group_sums`) in the absolute sum of all
/// groups. `None` when every group sums to zero.
pub fn top_share_pct(grouped: &[(String, f64)], k: usize) -> Option<f64> {
    let top: f64 = grouped.iter().take(k).map(|(_, v)| v.abs()).sum();
    let all: f64 = grouped.iter().map(|(_, v)| v.abs()).sum();
    (all > 0.0).then(|| top / all * 100.0)
}

fn group_sum(df: &DataFrame, dim_col: &str, measure_col: &str) -> Vec<(String, f64)> {
    group_sums(df.clone().lazy(), dim_col, measure_col).unwrap_or_default()
}

/// How a trend over `c` is drawn, and how many points it has: refused when `c` is not a date column or has fewer than two dates.
fn trend_grain(df: &DataFrame, c: &str) -> Result<(TrendGrain, usize), String> {
    let s = df.column(c).map_err(|e| format!("Trend dropped: '{c}' could not be read ({e})"))?;
    if !matches!(s.dtype(), DataType::Date | DataType::Datetime(_, _)) {
        return Err(format!("Trend dropped: '{c}' is text, not a date. Set its type to Date when the file is loaded."));
    }
    let count = |e: Expr| -> Result<usize, String> {
        let out = df.clone().lazy().select([e.drop_nulls().n_unique().cast(DataType::UInt64).alias("__n")]).collect().map_err(|e| format!("Trend dropped: the dates of '{c}' could not be counted ({e})"))?;
        Ok(out.column("__n").ok().and_then(|x| x.u64().ok()).and_then(|x| x.get(0)).unwrap_or(0) as usize)
    };
    let days = count(col(c).cast(DataType::Date))?;
    if days < 2 {
        return Err(format!("Trend dropped: '{c}' has {} date{}, so there is no trend to draw.", days, if days == 1 { "" } else { "s" }));
    }
    if days <= TREND_MAX_DATES {
        return Ok((TrendGrain::Day, days));
    }
    let d = col(c).cast(DataType::Date);
    let months = count(d.clone().dt().year().cast(DataType::Int64) * lit(12i64) + d.dt().month().cast(DataType::Int64))?;
    if months <= TREND_MAX_MONTHS {
        return Ok((TrendGrain::Month, months));
    }
    Ok((TrendGrain::Year, count(col(c).cast(DataType::Date).dt().year())?))
}

/// The chart of a trend, top-N, mix or distribution tile, read from the whole table of the tab (R3).
fn tile_chart(tile: &ExploreTile) -> Option<ChartSpec> {
    let base = |kind: ChartKind, category: &str, measure: &str| ChartSpec { kind, category: category.to_string(), value: Some(measure.to_string()), agg: ChartAgg::Sum, title: tile.title.clone(), ..Default::default() };
    Some(match &tile.kind {
        ExploreTileKind::Trend { date_col, measure, grain, .. } => {
            let part = match grain {
                TrendGrain::Day => None,
                TrendGrain::Month => Some(DatePart::MonthYear),
                TrendGrain::Year => Some(DatePart::Year),
            };
            let mut s = base(ChartKind::Line, date_col, measure);
            if let Some(p) = part {
                let f = DateFieldRef::new(date_col, p, CalendarSettings::default());
                s.category = f.name.clone();
                // months and years in calendar order, never by their names
                if let Some(o) = f.sort_order() {
                    s.order = o;
                }
                s.category_part = Some(f);
            }
            // every point is drawn: none of them folds into "Other"
            s.top_n = TREND_ALL_POINTS;
            s
        }
        ExploreTileKind::TopBar { dim, measure, top_n, .. } => {
            // the largest first; the rest fold into "Other", so the bars still add up to the table's total
            let mut s = base(ChartKind::Bar, dim, measure);
            s.by_value = true;
            s.top_n = *top_n;
            s.horizontal = true;
            s
        }
        ExploreTileKind::Donut { dim, measure, .. } => {
            let mut s = base(ChartKind::Donut, dim, measure);
            s.donut_top = Some(DONUT_PARTS);
            s
        }
        ExploreTileKind::Histogram { measure } => {
            base(ChartKind::Histogram, "", measure)
        }
        _ => return None,
    })
}

/// A mix (donut) tile draws this many parts at most; the rest are one part, "Other".
pub const DONUT_PARTS: usize = 8;

/// The largest value of `col` read as text (ISO dates sort in date order).
fn latest_date_label(df: &DataFrame, c: &str) -> Option<String> {
    let out = df.clone().lazy().select([col(c).cast(DataType::String).max().alias("__m")]).collect().ok()?;
    out.column("__m").ok()?.str().ok()?.get(0).map(|s| s.to_string())
}

/// R2: Auto-Explore over the whole table, the tab's LazyFrame after its steps (run it on the worker), never the rows on
/// screen. The table is read once; every count, sum and share below is over all of its rows.
pub fn explore_lazy(lf: LazyFrame, table_name: &str) -> anyhow::Result<ExplorePlan> {
    explore_lazy_as(lf, table_name, &Default::default())
}

/// `explore_lazy` with the owner's Treat-as choices: a column marked as a rate is never added up, whatever its name says.
pub fn explore_lazy_as(lf: LazyFrame, table_name: &str, roles: &crate::treat_as::Roles) -> anyhow::Result<ExplorePlan> {
    let df = lf.collect().map_err(|e| anyhow::anyhow!("Could not read the whole of '{table_name}' to explore it: {e}"))?;
    Ok(explore_table_as(&df, table_name, roles))
}

/// Composes a deterministic, reconciled starter dashboard plan (at most 12 tiles) for `df`.
pub fn explore_table(df: &DataFrame, table_name: &str) -> ExplorePlan {
    explore_table_as(df, table_name, &Default::default())
}

fn explore_table_as(df: &DataFrame, table_name: &str, roles: &crate::treat_as::Roles) -> ExplorePlan {
    use crate::treat_as::TreatAs;
    let mut profiles = profile_columns(df);
    for p in profiles.iter_mut().filter(|p| matches!(p.role, ColumnRole::Measure | ColumnRole::Rate)) {
        match roles.chosen(&p.name) {
            Some(TreatAs::Rate) => p.role = ColumnRole::Rate,
            Some(TreatAs::Balance | TreatAs::Plain) => p.role = ColumnRole::Measure,
            _ => {}
        }
    }
    let shape = detect_shape(&profiles);
    let total_rows = df.height();

    // Pick main measure: prefer explicit balance/amount/sales name, else largest |sum|.
    let main_measure_prof = profiles
        .iter()
        .filter(|p| p.role == ColumnRole::Measure && p.sum.is_some())
        .max_by(|a, b| {
            let a_pref = is_measure_name(&a.name.to_ascii_lowercase()) as u8;
            let b_pref = is_measure_name(&b.name.to_ascii_lowercase()) as u8;
            a_pref
                .cmp(&b_pref)
                .then_with(|| {
                    a.sum
                        .unwrap_or(0.0)
                        .abs()
                        .partial_cmp(&b.sum.unwrap_or(0.0).abs())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| b.name.cmp(&a.name))
        });

    let main_measure = main_measure_prof.map(|p| p.name.clone());
    let table_total = main_measure_prof.and_then(|p| p.sum);

    let as_of_col = profiles.iter().find(|p| p.role == ColumnRole::Date).map(|p| p.name.clone());
    let as_of_latest = as_of_col.as_deref().and_then(|c| latest_date_label(df, c));
    let rate_col = profiles.iter().find(|p| p.role == ColumnRole::Rate && p.mean.is_some());

    let mut dims: Vec<&ColumnProfile> = profiles.iter().filter(|p| p.role == ColumnRole::Dimension).collect();
    dims.sort_by(|a, b| {
        b.interestingness
            .partial_cmp(&a.interestingness)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut tiles: Vec<ExploreTile> = Vec::new();
    let mut dropped_tiles: Vec<String> = Vec::new();
    let mut idx = 0usize;
    let mut next_id = |prefix: &str| {
        idx += 1;
        format!("ex_{prefix}_{idx}")
    };

    // Row 1: KPI strip (up to 4 KPI cards)
    if let (Some(m), Some(tot)) = (&main_measure, table_total) {
        tiles.push(ExploreTile {
            id: next_id("kpi"),
            title: format!("Total {m}"),
            why: format!("Main numeric measure of '{table_name}' ({})", shape.label()),
            kind: ExploreTileKind::KpiSum { field: m.clone(), total: tot },
        });
    }
    tiles.push(ExploreTile {
        id: next_id("kpi"),
        title: "Total rows".into(),
        why: format!("Row count of '{table_name}'"),
        kind: ExploreTileKind::KpiCount { total_rows },
    });
    if let Some(rc) = rate_col {
        if let Some(mean) = rc.mean {
            // a rate is weighted by the balance, as in MicroParquet; a plain average only when the table has no balance column
            let numeric: Vec<String> = profiles.iter().filter(|p| p.sum.is_some()).map(|p| p.name.clone()).collect();
            let weight = crate::measures::rate_weight_column(&numeric, None, &rc.name, &Default::default());
            let (title, why) = match &weight {
                Some(w) => (format!("{} (weighted by {})", rc.name, w), format!("Rate column '{}' weighted by '{}'", rc.name, w)),
                None => (format!("Average {}", rc.name), format!("Mean of rate column '{}' (no balance column to weight it by)", rc.name)),
            };
            tiles.push(ExploreTile { id: next_id("kpi"), title, why, kind: ExploreTileKind::KpiMean { field: rc.name.clone(), mean, weight } });
        }
    }
    if let (Some(m), Some(tot), Some(d0)) = (&main_measure, table_total, dims.first()) {
        if tot.abs() > 1e-9 {
            let grouped = group_sum(df, &d0.name, m);
            let grouped_sum: f64 = grouped.iter().map(|(_, v)| *v).sum();
            if (grouped_sum - tot).abs() <= 1e-3 * tot.abs().max(1.0) {
                let share = top_share_pct(&grouped, 3).unwrap_or(0.0);
                tiles.push(ExploreTile {
                    id: next_id("kpi"),
                    title: format!("Top-3 {} share", d0.name),
                    why: format!("Concentration of '{m}' across top 3 '{}' values", d0.name),
                    kind: ExploreTileKind::KpiTopShare {
                        dim: d0.name.clone(),
                        measure: m.clone(),
                        top_k: 3,
                        share_pct: share,
                    },
                });
            } else {
                dropped_tiles.push(format!("Top-3 {} share dropped: sum {:.2} != table total {:.2}", d0.name, grouped_sum, tot));
            }
        }
    }

    // Row 2: Trend + Top-10 Bar + Donut
    if let (Some(dt), Some(m)) = (&as_of_col, &main_measure) {
        // R3: one line of the total (no series, so no line folds into "Other"), over a real date column with at least two dates
        match trend_grain(df, dt) {
            Ok((grain, points)) => tiles.push(ExploreTile {
                id: next_id("trend"),
                title: format!("{m} over {dt}"),
                why: format!("Time trend of '{m}' by '{dt}' ({points} points)"),
                kind: ExploreTileKind::Trend { date_col: dt.clone(), measure: m.clone(), series: None, grain },
            }),
            Err(why) => dropped_tiles.push(why),
        }
    }
    if let (Some(m), Some(tot), Some(d0)) = (&main_measure, table_total, dims.first()) {
        let grouped = group_sum(df, &d0.name, m);
        let grouped_sum: f64 = grouped.iter().map(|(_, v)| *v).sum();
        if (grouped_sum - tot).abs() <= 1e-3 * tot.abs().max(1.0) {
            tiles.push(ExploreTile {
                id: next_id("bar"),
                title: format!("{m} by {}", d0.name),
                why: format!("Highest-scoring dimension '{}' ({} values)", d0.name, d0.distinct_count),
                kind: ExploreTileKind::TopBar {
                    dim: d0.name.clone(),
                    measure: m.clone(),
                    top_n: 10,
                    reconciled_sum: grouped_sum,
                },
            });
        } else {
            dropped_tiles.push(format!("Bar by {} dropped: sum {:.2} != table total {:.2}", d0.name, grouped_sum, tot));
        }
    }
    if let (Some(m), Some(tot), Some(d1)) = (&main_measure, table_total, dims.get(1)) {
        let grouped = group_sum(df, &d1.name, m);
        let grouped_sum: f64 = grouped.iter().map(|(_, v)| *v).sum();
        if (grouped_sum - tot).abs() <= 1e-3 * tot.abs().max(1.0) {
            tiles.push(ExploreTile {
                id: next_id("donut"),
                title: format!("{m} mix by {}", d1.name),
                why: format!("Second dimension '{}' ({} values)", d1.name, d1.distinct_count),
                kind: ExploreTileKind::Donut {
                    dim: d1.name.clone(),
                    measure: m.clone(),
                    reconciled_sum: grouped_sum,
                },
            });
        } else {
            dropped_tiles.push(format!("Donut by {} dropped: sum {:.2} != table total {:.2}", d1.name, grouped_sum, tot));
        }
    }

    // Row 3: Secondary dimension bar + Distribution histogram + Data quality + Bad-column notices
    if let (Some(m), Some(tot), Some(d2)) = (&main_measure, table_total, dims.get(2)) {
        let grouped = group_sum(df, &d2.name, m);
        let grouped_sum: f64 = grouped.iter().map(|(_, v)| *v).sum();
        if (grouped_sum - tot).abs() <= 1e-3 * tot.abs().max(1.0) {
            tiles.push(ExploreTile {
                id: next_id("bar"),
                title: format!("{m} by {}", d2.name),
                why: format!("Third dimension '{}' ({} values)", d2.name, d2.distinct_count),
                kind: ExploreTileKind::TopBar {
                    dim: d2.name.clone(),
                    measure: m.clone(),
                    top_n: 10,
                    reconciled_sum: grouped_sum,
                },
            });
        }
    }
    if let Some(m) = &main_measure {
        tiles.push(ExploreTile {
            id: next_id("hist"),
            title: format!("Distribution of {m}"),
            why: format!("Spread and outliers of '{m}'"),
            kind: ExploreTileKind::Histogram { measure: m.clone() },
        });
    }

    // Additional measure KPIs if we still have room (keeps 6..=12 tiles on simple tables)
    for extra_m in profiles.iter().filter(|p| p.role == ColumnRole::Measure && Some(&p.name) != main_measure.as_ref()) {
        if tiles.len() >= MAX_EXPLORE_TILES - 2 {
            break;
        }
        if let Some(s) = extra_m.sum {
            tiles.push(ExploreTile {
                id: next_id("kpi"),
                title: format!("Total {}", extra_m.name),
                why: format!("Additional numeric measure '{}'", extra_m.name),
                kind: ExploreTileKind::KpiSum { field: extra_m.name.clone(), total: s },
            });
        }
    }

    // Data quality tile
    let null_cols: Vec<(String, usize)> = profiles
        .iter()
        .filter(|p| p.null_count > 0)
        .map(|p| (p.name.clone(), p.null_count))
        .collect();
    if tiles.len() < MAX_EXPLORE_TILES {
        tiles.push(ExploreTile {
            id: next_id("dq"),
            title: "Data quality".into(),
            why: "Null and completeness check across all columns".into(),
            kind: ExploreTileKind::DataQuality { flagged_cols: null_cols, total_rows },
        });
    }

    // Fail loudly: emit a Notice tile for any bad/mixed-type/all-null column.
    for bad in profiles.iter().filter(|p| p.role == ColumnRole::MixedBad) {
        if let Some(msg) = &bad.bad_reason {
            if tiles.len() >= MAX_EXPLORE_TILES {
                tiles.pop();
            }
            tiles.push(ExploreTile {
                id: next_id("notice"),
                title: format!("Check column '{}'", bad.name),
                why: "Auto-explore flagged a column issue".into(),
                kind: ExploreTileKind::Notice { message: msg.clone() },
            });
        }
    }

    tiles.truncate(MAX_EXPLORE_TILES);

    let mut page_filters = Vec::new();
    if let Some(dt) = &as_of_col {
        page_filters.push(dt.clone());
    }
    for d in dims.iter().take(2) {
        page_filters.push(d.name.clone());
    }

    let mut banner = format!(
        "Starter dashboard generated offline from '{}' ({}) — fully editable.",
        table_name,
        shape.label()
    );
    banner.push_str(" Double-click a card to see the rows behind its number.");
    // R3: a tile left out says why on the banner (a trend over a text date column, a bar whose groups don't add up)
    if !dropped_tiles.is_empty() {
        let notes: Vec<String> = dropped_tiles.iter().map(|d| if d.ends_with('.') { d.clone() } else { format!("{d}.") }).collect();
        banner.push_str(&format!(" {}", notes.join(" ")));
    }

    ExplorePlan {
        table_name: table_name.to_string(),
        shape,
        total_rows,
        as_of_col,
        as_of_latest,
        main_measure,
        table_total,
        profiles,
        tiles,
        page_filters,
        dropped_tiles,
        banner,
    }
}

/// A KPI card over the whole table of `tab_key` (R2): no calendar, no period, so it works on a plain opened file.
fn table_card(tile: &ExploreTile, tab_key: &str, field: &str, agg: PivotAgg, stat: TableStat, unit: KpiUnit, decimals: usize) -> DashItemKind {
    DashItemKind::Kpi(KpiSpec {
        title: tile.title.clone(),
        source: KpiSource::Value {
            tab: tab_key.to_string(),
            value: PivotValue { field: field.to_string(), agg, weight_col: None, time: None, ..Default::default() },
        },
        unit,
        decimals,
        table_stat: Some(stat),
        ..Default::default()
    })
}

/// Converts an `ExplorePlan` into real, editable dashboard pages (R3): a summary page of cards (4 a row, each a card's height, on a
/// free page) and a charts page (3 a
/// row, 2 rows, so each chart has room for its labels and two more charts can be added before the cells get smaller). A plan with
/// no charts gives the summary page alone.
pub fn explore_plan_to_dashboard_pages(plan: &ExplorePlan, tab_key: &str) -> Vec<DashPage> {
    let (mut cards, mut charts): (Vec<DashItem>, Vec<DashItem>) = (Vec::new(), Vec::new());
    // R10: a balance is never added across dates: a card on a balance column (and a rate weighted by it) reads the last date of
    // the table's snapshot date column only
    let dates: Vec<String> = plan.profiles.iter().filter(|p| p.role == ColumnRole::Date).map(|p| p.name.clone()).collect();
    let snapshot = crate::measures::snapshot_column(&dates, None);
    let close = |mut k: DashItemKind, balance: &str| -> DashItemKind {
        if let (DashItemKind::Kpi(spec), Some(d)) = (&mut k, snapshot.as_ref()) {
            if crate::measures::suggest(balance) == Some(crate::measures::ColumnTag::Balance) {
                spec.closing_on = Some(d.clone());
            }
        }
        k
    };
    for tile in &plan.tiles {
        let kind = match &tile.kind {
            // R2: the numbers are live cards over the whole table (after its steps and the page's filters), worked out by the
            // engine each time the table changes; nothing here is a number fixed at explore time.
            ExploreTileKind::KpiSum { field, .. } => close(table_card(tile, tab_key, field, PivotAgg::Sum, TableStat::Value, KpiUnit::Auto, 2), field),
            ExploreTileKind::KpiMean { field, weight: Some(w), .. } => {
                let mut k = table_card(tile, tab_key, field, PivotAgg::WeightedAvg, TableStat::Value, rate_unit(field), 2);
                if let DashItemKind::Kpi(spec) = &mut k {
                    if let KpiSource::Value { value, .. } = &mut spec.source {
                        value.weight_col = Some(w.clone());
                    }
                }
                close(k, w)
            }
            ExploreTileKind::KpiMean { field, .. } => table_card(tile, tab_key, field, PivotAgg::Average, TableStat::Value, rate_unit(field), 2),
            ExploreTileKind::KpiCount { .. } => table_card(tile, tab_key, "", PivotAgg::Count, TableStat::Rows, KpiUnit::AsIs, 0),
            ExploreTileKind::KpiTopShare { dim, measure, top_k, .. } => {
                close(table_card(tile, tab_key, measure, PivotAgg::Sum, TableStat::TopShare { dim: dim.clone(), k: *top_k }, KpiUnit::Percent, 1), measure)
            }
            ExploreTileKind::DataQuality { .. } => table_card(tile, tab_key, "", PivotAgg::Count, TableStat::BlankCells, KpiUnit::AsIs, 0),
            // small words, so the warning fits a card's cell
            ExploreTileKind::Notice { message } => DashItemKind::Text(TextSpec { text: format!("Warning: {message}\n{}", tile.why), size: TextSize::Small, ..Default::default() }),
            // R3: trend, top-N, mix and distribution are charts over the whole table of the tab, worked out by the engine
            _ => match tile_chart(tile) {
                Some(chart) => DashItemKind::TableChart(Box::new(TableChartSpec { tab: tab_key.to_string(), chart })),
                None => DashItemKind::Text(TextSpec { text: format!("{}\n{}", tile.title, tile.why), size: TextSize::Small, ..Default::default() }),
            },
        };
        let item = DashItem { id: tile.id.clone(), title_override: Some(tile.title.clone()), kind, rect: None, slot: None, unit: None, span: None, immune: false };
        if matches!(item.kind, DashItemKind::TableChart(_)) {
            charts.push(item);
        } else {
            cards.push(item);
        }
    }

    let filters = |page: &str| -> Vec<PageFilter> {
        plan.page_filters
            .iter()
            .enumerate()
            .map(|(i, field)| PageFilter { id: format!("{page}_f{}", i + 1), tab: tab_key.to_string(), field: field.clone(), label: field.clone(), multi: true, ..Default::default() })
            .collect()
    };
    // the cards are a card's height, not a share of the page (a grid made each card half the page tall, mostly empty)
    let w = (PAGE_W - GRID_GAP * (EXPLORE_CARDS_PER_ROW - 1) as f64) / EXPLORE_CARDS_PER_ROW as f64;
    for (i, c) in cards.iter_mut().enumerate() {
        let (col, row) = ((i % EXPLORE_CARDS_PER_ROW) as f64, (i / EXPLORE_CARDS_PER_ROW) as f64);
        c.rect = Some(DashRect { x: col * (w + GRID_GAP), y: row * (EXPLORE_CARD_H + GRID_GAP), w, h: EXPLORE_CARD_H });
    }
    let mut pages = vec![DashPage {
        id: "explore_p1".into(),
        title: format!("Explore: {}", plan.table_name),
        layout: PageLayout::Free,
        grid_per_row: Some(EXPLORE_CARDS_PER_ROW),
        items: cards,
        filters: filters("explore_p1"),
        ..Default::default()
    }];
    if !charts.is_empty() {
        pages.push(DashPage {
            id: "explore_p2".into(),
            title: format!("Charts: {}", plan.table_name),
            layout: PageLayout::Grid { per_row: EXPLORE_CHARTS_PER_ROW },
            grid_rows: Some(EXPLORE_CHART_ROWS),
            items: charts,
            filters: filters("explore_p2"),
            ..Default::default()
        });
    }
    pages
}

/// The summary page's cards a row, and the charts page's charts a row and rows (R3: at 125% display scaling and 100% zoom, a chart
/// of a 2 × 3 grid has room for its title, labels and notes; a 3 × 4 grid of mixed cards and charts did not).
pub const EXPLORE_CARDS_PER_ROW: usize = 4;
/// A summary card's height, in page units (a page is 1000 × 625).
pub const EXPLORE_CARD_H: f64 = 130.0;
pub const EXPLORE_CHARTS_PER_ROW: usize = 3;
pub const EXPLORE_CHART_ROWS: usize = 2;
