//! "Change type": a column's values as text, a whole number, a decimal number or a date (the type icon of a Data heading, and
//! the column menu's Change Type list).
//!
//! No value is changed or dropped silently: one that does not fit the new type stops the step and is named with its row. Text
//! read as a decimal number is the older "Set to Number" step and text read as a date is "Set to Date" (it needs the order of
//! day and month); this step does the rest.

use crate::engine::{dr_cr_unset_message, parse_banking_amount, AmountCell};
use crate::models::{SignConvention, TransformStep};
use crate::table_steps::DateOrder;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// The type a column is changed to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NewType {
    #[default]
    Text,
    Whole,
    Decimal,
    Date,
}

impl NewType {
    pub fn label(self) -> &'static str {
        match self {
            NewType::Text => "Text",
            NewType::Whole => "Whole number",
            NewType::Decimal => "Decimal number",
            NewType::Date => "Date",
        }
    }
    /// True when a column of type `dt` already is this type.
    pub fn is(self, dt: &DataType) -> bool {
        match self {
            NewType::Text => *dt == DataType::String,
            NewType::Whole => dt.is_integer(),
            NewType::Decimal => dt.is_float(),
            NewType::Date => *dt == DataType::Date,
        }
    }
}

/// A line of the type list: the type, and for a text date how it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypePick {
    pub to: NewType,
    pub order: Option<DateOrder>,
}

/// The type list, in the order it is shown.
pub const PICKS: [TypePick; 6] = [
    TypePick { to: NewType::Decimal, order: None },
    TypePick { to: NewType::Whole, order: None },
    TypePick { to: NewType::Date, order: Some(DateOrder::Dmy) },
    TypePick { to: NewType::Date, order: Some(DateOrder::Mdy) },
    TypePick { to: NewType::Date, order: Some(DateOrder::Iso) },
    TypePick { to: NewType::Text, order: None },
];

impl TypePick {
    pub fn label(self) -> &'static str {
        match (self.to, self.order) {
            (NewType::Date, Some(DateOrder::Dmy)) => "Date (day/month/year)",
            (NewType::Date, Some(DateOrder::Mdy)) => "Date (month/day/year)",
            (NewType::Date, Some(DateOrder::Iso)) => "Date (year-month-day)",
            (to, _) => to.label(),
        }
    }
}

/// The step that changes `column` (now of type `dt`) as picked, or why it cannot be changed.
pub fn step_for(column: &str, dt: &DataType, pick: TypePick) -> Result<TransformStep, String> {
    if pick.to.is(dt) {
        return Err(format!("'{column}' already is this type ({}).", pick.to.label()));
    }
    let columns = vec![column.to_string()];
    match (pick.to, dt) {
        (NewType::Decimal, DataType::String) => Ok(TransformStep::ConvertToNumber { columns }),
        (NewType::Date, DataType::String) => Ok(TransformStep::ConvertToDate { columns, order: pick.order.unwrap_or_default() }),
        _ => match refusal(column, dt, pick.to) {
            Some(why) => Err(why),
            None => Ok(TransformStep::ChangeType { columns, to: pick.to }),
        },
    }
}

/// Why a column of type `dt` cannot become `to` at all.
fn refusal(column: &str, dt: &DataType, to: NewType) -> Option<String> {
    let dates = dt.is_temporal();
    match to {
        NewType::Date if !matches!(dt, DataType::Datetime(..) | DataType::Date | DataType::String) => Some(format!("'{column}' holds {}, which is not a date. Change it to Text first if its digits are a date.", crate::model::type_word(dt))),
        NewType::Whole | NewType::Decimal if dates => Some(format!("'{column}' holds dates, not numbers. Date Parts gives the year, month or day as a number.")),
        _ if matches!(dt, DataType::List(_) | DataType::Binary) => Some(format!("'{column}' holds {dt}, which has no other type to change to.")),
        _ => None,
    }
}

/// Whole numbers up to here are exact as decimals (2^53).
const EXACT: f64 = 9_007_199_254_740_992.0;

fn stopped(column: &str, value: &str, row: usize, why: &str) -> PolarsError {
    let shown: String = value.chars().take(40).collect();
    PolarsError::ComputeError(format!("Change type stopped: column '{column}' has '{shown}' in row {}, which {why}, so no value was changed. Undo this step (Ctrl+Z), then fix or filter out such values.", row + 1).into())
}

/// A decimal as text: "100", "0.075", never with an exponent.
fn number_text(v: f64) -> String {
    format!("{v}")
}

fn whole_of(v: f64, column: &str, row: usize) -> PolarsResult<i64> {
    if !v.is_finite() || v.abs() > EXACT {
        return Err(stopped(column, &number_text(v), row, "is too large for an exact whole number"));
    }
    if v.fract() != 0.0 {
        return Err(stopped(column, &number_text(v), row, "has decimals (Round makes whole numbers first)"));
    }
    Ok(v as i64)
}

fn whole_of_text(raw: &str, column: &str, row: usize) -> PolarsResult<Option<i64>> {
    // digits are read as they are, so a long number keeps every digit
    if let Ok(v) = raw.trim().replace(',', "").parse::<i64>() {
        return Ok(Some(v));
    }
    match parse_banking_amount(raw, SignConvention::Unset, true) {
        AmountCell::Value(v) => whole_of(v, column, row).map(Some),
        AmountCell::Blank => Ok(None),
        AmountCell::NeedsSignConvention => Err(PolarsError::ComputeError(dr_cr_unset_message(column).into())),
        AmountCell::Invalid => Err(stopped(column, raw, row, "is not a number")),
    }
}

fn change(s: &Series, to: NewType, column: &str) -> PolarsResult<Series> {
    let name = s.name().clone();
    Ok(match (to, s.dtype()) {
        (NewType::Text, dt) if dt.is_float() => {
            let v = s.cast(&DataType::Float64)?;
            StringChunked::from_iter_options(name, v.f64()?.into_iter().map(|x| x.map(number_text))).into_series()
        }
        (NewType::Text, _) => s.cast(&DataType::String)?,
        (NewType::Whole, DataType::String) => {
            let v: Vec<Option<i64>> = s.str()?.into_iter().enumerate().map(|(row, x)| x.map_or(Ok(None), |x| whole_of_text(x, column, row))).collect::<PolarsResult<_>>()?;
            Series::new(name, v)
        }
        (NewType::Whole, dt) if dt.is_float() => {
            let v = s.cast(&DataType::Float64)?;
            let v: Vec<Option<i64>> = v.f64()?.into_iter().enumerate().map(|(row, x)| x.map(|x| whole_of(x, column, row)).transpose()).collect::<PolarsResult<_>>()?;
            Series::new(name, v)
        }
        (NewType::Whole, _) => s.strict_cast(&DataType::Int64)?,
        (NewType::Decimal, dt) if dt.is_integer() => {
            let v = s.strict_cast(&DataType::Int64)?;
            for (row, x) in v.i64()?.into_iter().enumerate() {
                if let Some(x) = x.filter(|x| x.unsigned_abs() > EXACT as u64) {
                    return Err(stopped(column, &x.to_string(), row, "has more digits than a decimal number can hold"));
                }
            }
            v.cast(&DataType::Float64)?
        }
        (NewType::Decimal, _) => s.strict_cast(&DataType::Float64)?,
        (NewType::Date, _) => s.strict_cast(&DataType::Date)?,
    })
}

/// The step on `lf`.
pub(crate) fn apply(mut lf: LazyFrame, columns: &[String], to: NewType) -> Result<LazyFrame> {
    let schema = lf.collect_schema().context("Could not read the column types for Change type")?;
    let (mut exprs, mut numbers) = (Vec::new(), Vec::new());
    for c in columns {
        let Some(dt) = schema.get(c.as_str()) else { bail!("Change type: column '{c}' is not in the table at this step.") };
        if let Some(why) = refusal(c, dt, to) {
            bail!("Change type: {why}");
        }
        match (to, dt) {
            _ if to.is(dt) => continue,
            (NewType::Date, DataType::String) => bail!("Change type: '{c}' is text. Use Set to Date, which says how the dates are written."),
            (NewType::Decimal, DataType::String) => {
                numbers.push(c.clone());
                continue;
            }
            _ => {}
        }
        let (name, out) = (c.clone(), match to {
            NewType::Text => DataType::String,
            NewType::Whole => DataType::Int64,
            NewType::Decimal => DataType::Float64,
            NewType::Date => DataType::Date,
        });
        exprs.push(col(c.as_str()).map(move |s: Series| change(&s, to, &name).map(Some), GetOutput::from_type(out)).alias(c.as_str()));
    }
    let lf = if exprs.is_empty() { lf } else { lf.with_columns(exprs) };
    if numbers.is_empty() { Ok(lf) } else { crate::to_number::apply(lf, &numbers) }
}

/// The Python of a "Change type" step: the same rules, for the exported script. `_mp_amount` must be there already.
pub(crate) const PY_CHANGE_TYPE_HELPER: &str = r#"
def _mp_change_type(lf, columns, to):
    from decimal import Decimal as _Dec
    schema = lf.collect_schema()

    def text(v):
        return str(int(v)) if v == v and abs(v) != float("inf") and v == int(v) else format(_Dec(repr(v)), "f")

    def stop(c, v, why):
        raise ValueError(f"Change type stopped: column '{c}' has '{v}', which {why}.")

    def whole(c, v):
        if isinstance(v, str):
            try:
                return int(v.strip().replace(",", ""))
            except ValueError:
                pass
            n = _mp_amount(v, c, "Unset", True)
            if n is None:
                if v.strip().lstrip("'").strip().lower() not in ("", "na", "n/a", "null"):
                    stop(c, v, "is not a number")
                return None
            v = n
        if v != v or abs(v) > 2**53:
            stop(c, v, "is too large for an exact whole number")
        if v != int(v):
            stop(c, v, "has decimals")
        return int(v)

    def decimal(c, v):
        if isinstance(v, str):
            n = _mp_amount(v, c, "Unset", True)
            if n is None and v.strip().lstrip("'").strip().lower() not in ("", "na", "n/a", "null"):
                stop(c, v, "is not a number")
            return n
        if abs(v) > 2**53:
            stop(c, v, "has more digits than a decimal number can hold")
        return float(v)

    exprs = []
    for c in columns:
        dt = schema[c]
        x = pl.col(c)
        if to == "Text":
            exprs.append(x.map_elements(text, return_dtype=pl.Utf8) if dt.is_float() else x.cast(pl.Utf8))
        elif to == "Whole":
            exprs.append(x if dt.is_integer() else x.map_elements(lambda v, c=c: whole(c, v), return_dtype=pl.Int64))
        elif to == "Decimal":
            exprs.append(x if dt.is_float() else x.map_elements(lambda v, c=c: decimal(c, v), return_dtype=pl.Float64))
        else:
            exprs.append(x.cast(pl.Date))
    return lf.with_columns(exprs)

"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: Series, to: NewType) -> Result<Series> {
        let name = s.name().to_string();
        let out = apply(DataFrame::new(vec![s.into()])?.lazy(), &[name.clone()], to)?.collect()?;
        Ok(out.column(&name)?.clone())
    }

    fn message(s: Series, to: NewType) -> String {
        format!("{:#}", run(s, to).expect_err("stops"))
    }

    #[test]
    fn numbers_and_dates_become_text_as_they_are() {
        let t = run(Series::new("a".into(), [Some(100.0), Some(0.075), None]), NewType::Text).expect("text");
        assert_eq!(t.str().expect("str").into_iter().collect::<Vec<_>>(), [Some("100"), Some("0.075"), None]);
        let d = Series::new("a".into(), [20757i32]).cast(&DataType::Date).expect("date");
        assert_eq!(run(d, NewType::Text).expect("text").str().expect("str").get(0), Some("2026-10-31"));
    }

    #[test]
    fn a_whole_number_never_loses_decimals_or_digits() {
        let w = run(Series::new("a".into(), ["1,200", "(45)", "", "12345678901234567"]), NewType::Whole).expect("whole");
        assert_eq!(w.i64().expect("i64").into_iter().collect::<Vec<_>>(), [Some(1200), Some(-45), None, Some(12345678901234567)]);
        assert!(message(Series::new("a".into(), [1.0, 2.5]), NewType::Whole).contains("'a' has '2.5' in row 2, which has decimals"));
        assert!(message(Series::new("a".into(), ["5", "Dhaka"]), NewType::Whole).contains("'a' has 'Dhaka' in row 2, which is not a number"));
        assert!(message(Series::new("a".into(), [1, 12345678901234567i64]), NewType::Decimal).contains("more digits than a decimal number can hold"));
    }

    #[test]
    fn the_pick_chooses_the_step_or_says_why_not() {
        let date = TypePick { to: NewType::Date, order: Some(DateOrder::Mdy) };
        assert!(matches!(step_for("a", &DataType::String, date), Ok(TransformStep::ConvertToDate { order: DateOrder::Mdy, .. })));
        assert!(matches!(step_for("a", &DataType::String, PICKS[0]), Ok(TransformStep::ConvertToNumber { .. })));
        assert!(matches!(step_for("a", &DataType::Int64, PICKS[5]), Ok(TransformStep::ChangeType { to: NewType::Text, .. })));
        assert!(step_for("a", &DataType::Int64, date).is_err_and(|e| e.contains("not a date")));
        assert!(step_for("a", &DataType::Date, PICKS[0]).is_err_and(|e| e.contains("holds dates")));
        assert!(step_for("a", &DataType::Int64, PICKS[1]).is_err_and(|e| e.contains("already")));
    }
}
