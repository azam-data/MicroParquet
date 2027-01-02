//! v6 G3a: the Data steps the prototype's step log uses that had no step behind them:
//!  - `Text.Upper` / `Text.Lower` (ChangeCase): text columns in capitals or small letters (Data ▸ Transform ▸ UPPERCASE);
//!  - `Table.Trim` (TrimText): spaces at the ends cut and every run of spaces inside made one (Data ▸ Transform ▸ Trim & Clean);
//!  - `Table.AddColumn` (FormulaColumn): a new column worked out from a formula on each row, written as an SQL expression;
//!  - `Check.Total` (CheckTotal): stops the steps when a number column's total is not the expected one (Data ▸ Transform ▸
//!    Check total). The table goes on unchanged when the total is right.
//!
//! Each fails with a plain message on a missing column or a column of the wrong type: nothing is changed silently.

use crate::models::TransformStep;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// Capitals or small letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextCase {
    #[default]
    Upper,
    Lower,
}

impl TextCase {
    pub fn label(self) -> &'static str {
        match self {
            TextCase::Upper => "Uppercase",
            TextCase::Lower => "Lowercase",
        }
    }
}

/// The difference `Check.Total` allows when it is not given: half of the smallest coin (0.005), so a total kept to two
/// decimals passes however the rows are added up.
pub const DEFAULT_TOLERANCE: f64 = 0.005;

/// The text columns a step works on: the listed ones (each must be a text column), or every text column when none is listed.
fn text_columns(lf: &mut LazyFrame, columns: &[String], what: &str) -> Result<Vec<String>> {
    let schema = lf.collect_schema().with_context(|| format!("Could not read the column types for {what}"))?;
    if columns.is_empty() {
        return Ok(schema.iter().filter(|(_, dt)| **dt == DataType::String).map(|(n, _)| n.to_string()).collect());
    }
    for c in columns {
        match schema.get(c) {
            None => bail!("{what}: the column '{c}' does not exist at this step. Pick the column again, or check an earlier rename."),
            Some(DataType::String) => {}
            Some(dt) => bail!("{what}: the column '{c}' holds {}, not text. {what} works on text columns only.", crate::model::type_word(&dt)),
        }
    }
    Ok(columns.to_vec())
}

/// Adds one of this module's steps to a plan. Any other step is returned unchanged.
pub fn apply(lf: LazyFrame, step: &TransformStep) -> Result<LazyFrame> {
    let mut lf = lf;
    match step {
        TransformStep::ChangeCase { columns, case } => {
            let cols = text_columns(&mut lf, columns, case.label())?;
            let exprs: Vec<Expr> = cols
                .iter()
                .map(|c| match case {
                    TextCase::Upper => col(c).str().to_uppercase().alias(c),
                    TextCase::Lower => col(c).str().to_lowercase().alias(c),
                })
                .collect();
            Ok(lf.with_columns(exprs))
        }
        TransformStep::TrimText { columns } => {
            let cols = text_columns(&mut lf, columns, "Trim")?;
            let exprs: Vec<Expr> = cols.iter().map(|c| col(c).str().replace_all(lit(r"\s+"), lit(" "), false).str().strip_chars(lit(" ")).alias(c)).collect();
            Ok(lf.with_columns(exprs))
        }
        TransformStep::FormulaColumn { new_col, formula } => {
            if new_col.trim().is_empty() {
                bail!("Add column: give the new column a name.");
            }
            let schema = lf.collect_schema().context("Could not read the column types for Add column")?;
            if schema.get(new_col).is_some() {
                bail!("Add column: the table already has a column '{new_col}'. Give the new column another name.");
            }
            let expr = polars::sql::sql_expr(formula).map_err(|e| anyhow::anyhow!("Add column '{new_col}': the formula {formula} could not be read ({e}). Write it like (Rate_Pct - Cost_Of_Funds) * 100; put a column name with spaces in double quotes."))?;
            let mut out = lf.with_column(expr.alias(new_col));
            out.collect_schema().map_err(|e| anyhow::anyhow!("Add column '{new_col}': the formula {formula} uses a column that is not in the table at this step, or mixes text and numbers ({e})."))?;
            Ok(out)
        }
        TransformStep::CheckTotal { column, expected, tolerance } => {
            let total = column_total(&lf, column)?;
            if !expected.is_finite() || !tolerance.is_finite() || *tolerance < 0.0 {
                bail!("Check total: the expected total and the difference allowed must be numbers (the difference 0 or more).");
            }
            let diff = total - expected;
            if diff.abs() > *tolerance {
                bail!(
                    "Check total stopped the steps: the total of '{column}' is {}, not {} (a difference of {}). Find what changed, or put the new total in the Check.Total step.",
                    crate::models::format_with_commas(total, 2),
                    crate::models::format_with_commas(*expected, 2),
                    crate::models::format_with_commas(diff, 2)
                );
            }
            Ok(lf)
        }
        _ => Ok(lf),
    }
}

/// The total of number column `column` (blanks count as nothing), worked out by the engine.
pub fn column_total(lf: &LazyFrame, column: &str) -> Result<f64> {
    let mut lf = lf.clone();
    let schema = lf.collect_schema().context("Could not read the column types for Check total")?;
    match schema.get(column) {
        None => bail!("Check total: the column '{column}' does not exist at this step. Pick the column again, or check an earlier rename."),
        Some(dt) if !dt.is_numeric() => bail!("Check total: the column '{column}' holds {}, not numbers. Check total works on number columns.", crate::model::type_word(&dt)),
        Some(_) => {}
    }
    let df = lf.select([col(column).cast(DataType::Float64).sum()]).collect().context("Check total: could not add up the column")?;
    let v = df.column(column).ok().and_then(|s| s.f64().ok().and_then(|c| c.get(0)));
    Ok(v.unwrap_or(0.0))
}

/// The step's kind in a few words (the steps list's first word).
pub fn kind_label(step: &TransformStep) -> &'static str {
    match step {
        TransformStep::ChangeCase { case, .. } => case.label(),
        TransformStep::TrimText { .. } => "Trim & Clean",
        TransformStep::FormulaColumn { .. } => "Add column",
        TransformStep::CheckTotal { .. } => "Check total",
        _ => "",
    }
}

fn columns_text(columns: &[String]) -> String {
    if columns.is_empty() {
        "all text columns".to_string()
    } else {
        columns.join(", ")
    }
}

/// The step's label in the steps list.
pub fn short_label(step: &TransformStep) -> String {
    match step {
        TransformStep::ChangeCase { columns, case } => format!("{} [{}]", case.label(), columns_text(columns)),
        TransformStep::TrimText { columns } => format!("Trim & Clean [{}]", columns_text(columns)),
        TransformStep::FormulaColumn { new_col, formula } => format!("Add column {new_col} = {formula}"),
        TransformStep::CheckTotal { column, expected, .. } => format!("Check total: {column} = {} (stops if not)", crate::models::format_with_commas(*expected, 2)),
        _ => String::new(),
    }
}

fn py_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn py_columns(columns: &[String]) -> String {
    if columns.is_empty() {
        "[c for c, t in lf.collect_schema().items() if t == pl.String]".to_string()
    } else {
        format!("[{}]", columns.iter().map(|c| py_str(c)).collect::<Vec<_>>().join(", "))
    }
}

/// The step in the exported Python script (Polars), doing what the app does.
pub fn python(step: &TransformStep) -> String {
    match step {
        TransformStep::ChangeCase { columns, case } => {
            let f = match case {
                TextCase::Upper => "to_uppercase",
                TextCase::Lower => "to_lowercase",
            };
            format!("lf = lf.with_columns([pl.col(_c).str.{f}().alias(_c) for _c in {}])\n\n", py_columns(columns))
        }
        TransformStep::TrimText { columns } => {
            format!("lf = lf.with_columns([pl.col(_c).str.replace_all(r\"\\s+\", \" \").str.strip_chars(\" \").alias(_c) for _c in {}])\n\n", py_columns(columns))
        }
        TransformStep::FormulaColumn { new_col, formula } => format!("lf = lf.with_columns(pl.sql_expr({}).alias({}))\n\n", py_str(formula), py_str(new_col)),
        TransformStep::CheckTotal { column, expected, tolerance } => format!(
            "_total = lf.select(pl.col({c}).cast(pl.Float64).sum()).collect().item() or 0.0\nif abs(_total - {expected:?}) > {tolerance:?}:\n    raise ValueError(f\"Check total stopped the steps: the total of {{{c}}} is {{_total:,.2f}}, not {expected:?}\")\n\n",
            c = py_str(column)
        ),
        _ => String::new(),
    }
}
