//! Checks the trial adds on top of the app's own: mistakes the app takes today although the number would be wrong.

use micro_parquet::measures::NamedMeasure;
use micro_parquet::models::{CondOp, FilterCondition};
use micro_parquet::steps_lang::measure_cmds::MeasuresState;
use micro_parquet::treat_as::{is_balance, is_rate};
use polars::prelude::{DataFrame, DataType, Series};

/// Refuses a plain average of an interest rate, however it is written: the rate is averaged by balance.
pub fn plain_average(text: &str, columns: &[String]) -> anyhow::Result<()> {
    let Some(balance) = columns.iter().find(|c| is_balance(None, c)) else { return Ok(()) };
    let squeezed: String = text.to_lowercase().chars().filter(|c| !matches!(c, ' ' | '"' | '\\' | '\'')).collect();
    for rate in columns.iter().filter(|c| is_rate(None, c)) {
        let r = rate.to_lowercase();
        let in_formula = [format!("avg({r})"), format!("mean({r})")].iter().any(|w| squeezed.contains(w)) || squeezed.match_indices("avg(").any(|(i, _)| {
            let inside = squeezed.get(i + 4..).and_then(|s| s.split(')').next()).unwrap_or_default();
            !squeezed.get(..i).unwrap_or_default().ends_with('w') && inside.ends_with(&format!("[{r}]"))
        });
        let in_record = squeezed.split(['{', '}']).any(|rec| rec.contains(&format!("={r}")) && ["agg=average", "func=mean"].iter().any(|w| rec.contains(w)));
        let in_chart = squeezed.lines().any(|l| l.starts_with("visual.") && l.contains(&format!("value={r}")) && l.contains("agg=average"));
        if in_formula || in_record || in_chart {
            anyhow::bail!("{rate} is an interest rate, so a plain average gives a wrong number. Weight it by {balance}: agg = \"WeightedAvg\" with {balance} as the weight in a pivot or chart, WAVG(Table[{rate}], Table[{balance}]) in a measure, SUM({rate} * {balance}) / SUM({balance}) in Table.Sql.");
        }
    }
    Ok(())
}

/// Refuses a column measure on a column that is not there, and a ratio of measures that are not there.
pub fn parts_exist(m: &NamedMeasure, all: &MeasuresState, table: &DataFrame) -> anyhow::Result<()> {
    match m {
        NamedMeasure::Base { name, column, .. } if table.column(column).is_err() => {
            anyhow::bail!("The measure \"{name}\" reads the column \"{column}\", which the table does not have.")
        }
        NamedMeasure::Ratio { name, numerator, denominator, .. } => {
            for t in numerator.iter().chain(denominator) {
                if !all.model.iter().any(|o| matches!(o, NamedMeasure::Base { .. }) && o.name() == t.measure) {
                    anyhow::bail!("The ratio \"{name}\" uses \"{}\", which is not a column measure of the project. For a ratio in one line, use Measure.Add with DIVIDE(SUM(Table[A]), SUM(Table[B])).", t.measure);
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// The different values of a text column, in the order they first come. None for a column that is not text.
pub fn text_values(c: &Series) -> anyhow::Result<Option<Vec<String>>> {
    if *c.dtype() != DataType::String {
        return Ok(None);
    }
    let mut out: Vec<String> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for v in c.str()?.into_iter().flatten() {
        if seen.insert(v) {
            out.push(v.to_string());
        }
    }
    Ok(Some(out))
}

/// Refuses a filter that names a value the text column does not have: it would keep nothing, or leave out nothing, without a word.
pub fn values_exist(conditions: &[FilterCondition], rows: &DataFrame) -> anyhow::Result<()> {
    const SHOWN: usize = 14;
    for c in conditions.iter().filter(|c| c.part.is_none() && matches!(c.op, CondOp::Equals | CondOp::NotEquals | CondOp::InList | CondOp::NotInList)) {
        let Some(have) = rows.column(&c.column).ok().map(text_values).transpose()?.flatten() else { continue };
        let asked: Vec<&String> = if c.values.is_empty() { vec![&c.value] } else { c.values.iter().collect() };
        for v in asked.into_iter().filter(|v| !have.contains(v)) {
            let mut elsewhere = Vec::new();
            for o in rows.get_columns() {
                if text_values(o)?.is_some_and(|l| l.contains(v)) {
                    elsewhere.push(o.name().to_string());
                }
            }
            let help = if elsewhere.is_empty() && have.len() <= SHOWN { format!("Its values are {}.", have.join(", ")) } else if elsewhere.is_empty() { "Look at the values the columns hold.".into() } else { format!("It is a value of {}.", elsewhere.join(" and ")) };
            anyhow::bail!("The column {} has no value \"{v}\". {help}", c.column);
        }
    }
    Ok(())
}
