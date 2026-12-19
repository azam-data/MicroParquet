//! v6 D2: "Treat as" - how a column's numbers are to be read (plain, balance, rate or ID).
//!
//! The choice is stored in the column's schema (`ColumnSchemaConfig::treat_as`). `None` means "the app's own guess from the
//! name", which is what the rest of the app has always used, so nothing changes until the owner picks something else.
use crate::models::{SummaryAgg, SummarySpec};
use serde::{Deserialize, Serialize};

/// The four readings of a column.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreatAs {
    /// Any other column: numbers add up.
    Plain,
    /// A stock (balance, outstanding): numbers add up across accounts, never across dates.
    Balance,
    /// A rate in percent: averaged with a weight, never added.
    Rate,
    /// An account number, code or key: counted, never added.
    Id,
}

impl TreatAs {
    pub const ALL: [TreatAs; 4] = [TreatAs::Plain, TreatAs::Balance, TreatAs::Rate, TreatAs::Id];

    /// The wording of the prototype's "Treat as" list.
    pub fn label(self) -> &'static str {
        match self {
            TreatAs::Plain => "Plain",
            TreatAs::Balance => "Balance",
            TreatAs::Rate => "Rate %",
            TreatAs::Id => "ID / key",
        }
    }

    /// The app's guess from the column name (the prototype's `guessRole`).
    pub fn guess(col_name: &str) -> TreatAs {
        if crate::summary::is_rate_like_name(col_name) {
            TreatAs::Rate
        } else if crate::models::TabState::is_likely_id_column(col_name) {
            TreatAs::Id
        } else if crate::models::column_name_tokens(col_name).iter().any(|t| matches!(t.as_str(), "bal" | "balance" | "outstanding")) {
            TreatAs::Balance
        } else {
            TreatAs::Plain
        }
    }

    /// What the dialog shows: the owner's choice, else the guess.
    pub fn shown(chosen: Option<TreatAs>, col_name: &str) -> TreatAs {
        chosen.unwrap_or_else(|| TreatAs::guess(col_name))
    }

    /// What to store after the dialog: nothing when the pick is the guess (so the guess may improve later).
    pub fn to_store(picked: TreatAs, col_name: &str) -> Option<TreatAs> {
        (picked != TreatAs::guess(col_name)).then_some(picked)
    }

    /// The summary this reading gives the column. A rate is a weighted average by the tab's control column, or no summary
    /// when there is none (a sum of rates is meaningless).
    pub fn summary(self, control_col: Option<&str>, col_name: &str) -> SummarySpec {
        match self {
            TreatAs::Plain | TreatAs::Balance => SummarySpec { agg: SummaryAgg::Sum, weight_col: None },
            TreatAs::Id => SummarySpec { agg: SummaryAgg::Count, weight_col: None },
            TreatAs::Rate => match control_col.filter(|c| *c != col_name) {
                Some(c) => SummarySpec { agg: SummaryAgg::WeightedAvg, weight_col: Some(c.to_string()) },
                None => SummarySpec { agg: SummaryAgg::None, weight_col: None },
            },
        }
    }
}
