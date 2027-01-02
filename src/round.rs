//! v6 D1: the Round step. Rounds one number column in place to 0 to 6 decimal places, three ways, as the prototype's Round
//! menu (Data ▸ Transform ▸ Round ▾) describes them:
//!  - Round: half away from zero (2.345 → 2.35, −2.345 → −2.35), like Excel ROUND;
//!  - Round up: away from zero, like Excel ROUNDUP;
//!  - Round down: toward zero, like Excel ROUNDDOWN.
//!
//! A value is first read to 15 significant digits (as Excel and the prototype do), so 2.675, stored as 2.67499999…, rounds to
//! 2.68 and not 2.67. Blanks stay blank. Whole-number columns already have no decimals, so they are left as they are. A text
//! or date column is refused with a plain message: rounding never turns text into numbers silently.

use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// The most decimal places the menu offers.
pub const MAX_PLACES: u8 = 6;

/// How a value is rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoundMode {
    /// Half away from zero.
    #[default]
    Nearest,
    /// Away from zero.
    Up,
    /// Toward zero.
    Down,
}

impl RoundMode {
    pub const ALL: [RoundMode; 3] = [RoundMode::Nearest, RoundMode::Up, RoundMode::Down];

    /// The menu's name for the mode, also the start of the step's label.
    pub fn label(self) -> &'static str {
        match self {
            RoundMode::Nearest => "Round",
            RoundMode::Up => "Round up",
            RoundMode::Down => "Round down",
        }
    }

    /// The menu's small line under the name (prototype's openRoundMenu).
    pub fn hint(self) -> &'static str {
        match self {
            RoundMode::Nearest => "2.345 \u{2192} 2.35, \u{2212}2.345 \u{2192} \u{2212}2.35",
            RoundMode::Up => "away from zero, like Excel ROUNDUP",
            RoundMode::Down => "toward zero, like Excel ROUNDDOWN",
        }
    }

    /// The Polars function the Python export writes for the mode (its helper in `macros`).
    pub fn python_name(self) -> &'static str {
        match self {
            RoundMode::Nearest => "nearest",
            RoundMode::Up => "up",
            RoundMode::Down => "down",
        }
    }
}

/// The step's label: "Round up Balance to 2 dp".
pub fn step_label(column: &str, mode: RoundMode, places: u8) -> String {
    format!("{} {} to {} dp", mode.label(), column, places)
}

/// One value rounded. `places` above `MAX_PLACES` is treated as `MAX_PLACES`. NaN and infinities are returned unchanged.
pub fn round_value(x: f64, mode: RoundMode, places: u8) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = 10f64.powi(i32::from(places.min(MAX_PLACES)));
    // the scaled size read to 15 significant digits, as JavaScript's toPrecision(15) and Excel do
    let scaled = to_15_digits(x.abs() * f);
    let m = match mode {
        RoundMode::Nearest => scaled.round(),
        RoundMode::Up => scaled.ceil(),
        RoundMode::Down => scaled.floor(),
    };
    let out = m / f;
    if x < 0.0 {
        -out
    } else {
        out
    }
}

fn to_15_digits(v: f64) -> f64 {
    format!("{:.14e}", v).parse::<f64>().unwrap_or(v)
}

/// Adds the Round step to a plan: column `column` rounded in place. Fails with a plain message when the column is missing or
/// is not a number column.
pub fn apply_round(lf: LazyFrame, column: &str, mode: RoundMode, places: u8) -> Result<LazyFrame> {
    let mut lf = lf;
    let schema = lf.collect_schema().context("Could not read the column types for Round")?;
    let Some(dt) = schema.get(column) else {
        bail!("Round: the column '{column}' does not exist at this step. Pick the column again.");
    };
    if places > MAX_PLACES {
        bail!("Round: {places} decimal places is more than the {MAX_PLACES} the step allows.");
    }
    if dt.is_integer() {
        return Ok(lf);
    }
    if !dt.is_float() && !matches!(dt, DataType::Decimal(..)) {
        bail!("Round: the column '{column}' holds {}, not numbers. Round works on number columns only; use Text \u{2192} number first if it holds amounts as text.", crate::model::type_word(&dt));
    }
    let expr = col(column)
        .cast(DataType::Float64)
        .map(
            move |s: Series| {
                let ca = s.f64()?;
                let out: Float64Chunked = ca.apply_values(|x| round_value(x, mode, places));
                Ok(Some(out.into_series()))
            },
            GetOutput::from_type(DataType::Float64),
        )
        .alias(column);
    Ok(lf.with_column(expr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_match_the_prototype_examples() {
        assert_eq!(round_value(2.345, RoundMode::Nearest, 2), 2.35);
        assert_eq!(round_value(-2.345, RoundMode::Nearest, 2), -2.35);
        assert_eq!(round_value(2.341, RoundMode::Up, 2), 2.35);
        assert_eq!(round_value(-2.341, RoundMode::Up, 2), -2.35);
        assert_eq!(round_value(2.349, RoundMode::Down, 2), 2.34);
        assert_eq!(round_value(-2.349, RoundMode::Down, 2), -2.34);
    }

    #[test]
    fn binary_float_error_does_not_change_the_result() {
        // 2.675 is stored as 2.67499999…; Excel and the prototype give 2.68
        assert_eq!(round_value(2.675, RoundMode::Nearest, 2), 2.68);
        assert_eq!(round_value(1.005, RoundMode::Nearest, 2), 1.01);
        // 0.1 + 0.2 = 0.30000000000000004 must not round up to 0.31
        assert_eq!(round_value(0.1 + 0.2, RoundMode::Up, 2), 0.3);
        assert_eq!(round_value(1234567.5, RoundMode::Nearest, 0), 1234568.0);
        assert_eq!(round_value(1.23456789, RoundMode::Down, 6), 1.234567);
    }

    #[test]
    fn edges() {
        assert_eq!(round_value(5.5, RoundMode::Nearest, 0), 6.0);
        assert_eq!(round_value(-5.5, RoundMode::Nearest, 0), -6.0);
        assert_eq!(round_value(0.0, RoundMode::Up, 3), 0.0);
        assert!(round_value(f64::NAN, RoundMode::Up, 2).is_nan());
        assert_eq!(round_value(9.99, RoundMode::Up, 9), round_value(9.99, RoundMode::Up, MAX_PLACES));
    }
}
