//! "Set to Number" (Text → number): text columns read as numbers with the rules of a number column in Columns and types
//! (currency signs, thousands commas, (brackets) and a trailing minus, "-" = 0; blank, NA, N/A and NULL stay blank).
//!
//! Q3b: a value that is not a number stops the step and is named with its row. It used to turn blank, so a text column could
//! silently become a column of blanks (36 of 36 in the owner's file).

use crate::engine::{dr_cr_unset_message, parse_banking_amount, AmountCell};
use crate::models::SignConvention;
use anyhow::{Context, Result};
use polars::prelude::*;

/// The step on `lf`: each of `columns` read as Float64.
pub(crate) fn apply(lf: LazyFrame, columns: &[String]) -> Result<LazyFrame> {
    let mut lf = lf;
    let schema = lf
        .collect_schema()
        .context("Could not read the column types for Set to Number")?;
    let mut exprs: Vec<Expr> = Vec::with_capacity(columns.len());
    for c in columns {
        if schema.get(c.as_str()).is_none() {
            anyhow::bail!("Set to Number: column '{}' does not exist at this step.", c);
        }
        let name = c.clone();
        exprs.push(
            col(c.as_str())
                .cast(DataType::String)
                .map(
                    move |s: Series| {
                        let ca = s.str()?;
                        let mut out: Vec<Option<f64>> = Vec::with_capacity(ca.len());
                        for (row, v) in ca.into_iter().enumerate() {
                            out.push(match v.map(|v| (v, parse_banking_amount(v, SignConvention::Unset, true))) {
                                Some((_, AmountCell::Value(x))) => Some(x),
                                Some((_, AmountCell::NeedsSignConvention)) => {
                                    return Err(PolarsError::ComputeError(
                                        dr_cr_unset_message(&name).into(),
                                    ))
                                }
                                // Q3b: a value that is not a number stops the step and is named; it never turns blank
                                Some((raw, AmountCell::Invalid)) => {
                                    return Err(PolarsError::ComputeError(
                                        invalid_message(&name, raw, row).into(),
                                    ))
                                }
                                Some((_, AmountCell::Blank)) | None => None,
                            });
                        }
                        Ok(Some(Float64Chunked::from_iter(out).into_series()))
                    },
                    GetOutput::from_type(DataType::Float64),
                )
                .alias(c.as_str()),
        );
    }
    Ok(lf.with_columns(exprs))
}

/// Set to Number met a value that is not a number: the column, the value (cut to 40 characters) and its row, counted from 1.
fn invalid_message(col_name: &str, raw: &str, row: usize) -> String {
    let shown: String = raw.chars().take(40).collect();
    format!(
        "Set to Number stopped: column '{}' has '{}' in row {}, which is not a number, so no value was turned blank. \
Undo this step (Ctrl+Z), then fix or filter out such values, or keep the column as text.",
        col_name,
        shown,
        row + 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(values: &[Option<&str>]) -> Result<Vec<Option<f64>>> {
        let df = DataFrame::new(vec![Series::new("Amount".into(), values).into()])?;
        let out = apply(df.lazy(), &["Amount".to_string()])?.collect()?;
        Ok(out.column("Amount")?.f64()?.into_iter().collect())
    }

    #[test]
    fn q3b_numbers_are_read_and_blanks_stay_blank() {
        let v = run(&[Some("1,200"), Some("(45.5)"), Some("-"), Some(""), Some("N/A"), None]).expect("reads");
        assert_eq!(v, vec![Some(1200.0), Some(-45.5), Some(0.0), None, None, None]);
    }

    #[test]
    fn q3b_a_word_stops_the_step_and_is_named_with_its_row() {
        let e = run(&[Some("1,200"), Some("Dhaka"), Some("5")]).expect_err("stops");
        let msg = format!("{e:#}");
        assert!(msg.contains("'Amount' has 'Dhaka' in row 2") && msg.contains("no value was turned blank"), "{msg}");
    }
}
