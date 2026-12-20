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

/// M2: the owner's "Treat as" choices of one table, by final column name. A column with no choice is read from its name, as
/// before. Pivots, KPI cards, the shelves and measures ask this (never the name alone), so a column marked Rate % is always a
/// balance-weighted average and a rate-like name marked Plain is summed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roles(std::collections::BTreeMap<String, TreatAs>);

impl Roles {
    /// The choices stored in a single file's schema (a dropped column has none). Other sources have none.
    pub fn of_source(source: &crate::models::TabSource) -> Roles {
        let mut out = std::collections::BTreeMap::new();
        if let crate::models::TabSource::SingleFile { config, .. } = source {
            for c in config.columns.iter().filter(|c| !c.drop) {
                if let Some(t) = c.treat_as {
                    out.insert(c.final_name(), t);
                }
            }
        }
        Roles(out)
    }

    /// Roles from explicit pairs (tests and callers that already hold the choices).
    pub fn from_pairs<I: IntoIterator<Item = (String, TreatAs)>>(pairs: I) -> Roles {
        Roles(pairs.into_iter().collect())
    }

    /// The owner's choice for a column, if any.
    pub fn chosen(&self, col: &str) -> Option<TreatAs> {
        self.0.get(col).copied()
    }

    /// A rate: averaged with a balance weight, never added.
    pub fn is_rate(&self, col: &str) -> bool {
        is_rate(self.chosen(col), col)
    }

    /// A balance (a stock): added across accounts, never across dates.
    pub fn is_balance(&self, col: &str) -> bool {
        is_balance(self.chosen(col), col)
    }

    /// The Model tag a plain table's column gets: a balance is a Stock; a column marked Rate % or ID / key has none; otherwise
    /// what the name suggests (a flow such as "Interest Income").
    pub fn tag(&self, col: &str) -> Option<crate::measures::ColumnTag> {
        use crate::measures::ColumnTag;
        match self.chosen(col) {
            Some(TreatAs::Balance) => Some(ColumnTag::Balance),
            Some(TreatAs::Rate | TreatAs::Id) => None,
            Some(TreatAs::Plain) => crate::measures::suggest(col).filter(|t| *t != ColumnTag::Balance),
            None => crate::measures::suggest(col),
        }
    }
}

/// A rate, by the owner's choice or else by name.
pub fn is_rate(chosen: Option<TreatAs>, col: &str) -> bool {
    match chosen {
        Some(t) => t == TreatAs::Rate,
        None => crate::summary::is_rate_like_name(col),
    }
}

/// A balance, by the owner's choice or else by name (`measures::suggest`).
pub fn is_balance(chosen: Option<TreatAs>, col: &str) -> bool {
    match chosen {
        Some(t) => t == TreatAs::Balance,
        None => crate::measures::suggest(col) == Some(crate::measures::ColumnTag::Balance),
    }
}
