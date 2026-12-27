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

/// What a new file's first rows say about a column whose name alone can't tell: "Cost of funds" (or "CoF") is a rate when every
/// number read is between 0 and 100, and an amount otherwise. The Columns and types window shows the pick, to be changed there.
pub fn read_from_sample(series: &polars::prelude::Series) -> Option<TreatAs> {
    let tokens = crate::models::column_name_tokens(series.name());
    let has = |w: &str| tokens.iter().any(|t| t == w);
    if !(has("cof") || has("cost") && (has("fund") || has("funds"))) {
        return None;
    }
    let text = series.str().ok()?;
    let mut seen = false;
    for v in text.into_iter().flatten().map(str::trim).filter(|v| !v.is_empty()) {
        if !v.trim_end_matches('%').trim().parse::<f64>().is_ok_and(|n| (0.0..=100.0).contains(&n)) {
            return None;
        }
        seen = true;
    }
    seen.then_some(TreatAs::Rate)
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
        // a split's tables keep the column names of the full table, and so its choices
        if let crate::models::TabSource::SplitTable { base, .. } = source {
            return Roles::of_source(base);
        }
        if let crate::models::TabSource::SingleFile { config, .. } = source {
            for c in config.columns.iter().filter(|c| !c.drop) {
                if let Some(t) = c.treat_as {
                    out.insert(c.final_name(), t);
                }
            }
        }
        Roles(out)
    }

    /// The choices of every open table (the first table with a column of that name wins).
    pub fn of_sources<'a>(sources: impl Iterator<Item = &'a crate::models::TabSource>) -> Roles {
        let mut out = std::collections::BTreeMap::new();
        for (col, how) in sources.flat_map(|s| Roles::of_source(s).0) {
            out.entry(col).or_insert(how);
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

impl Roles {
    /// The roles with those of the linked columns `fields` ("Branch master \u{b7} Rate"), as their own tables mark them (v6 T4).
    /// The tables are read from the open project's model.
    pub fn with_linked(mut self, fields: &[crate::model::ModelFieldRef]) -> Roles {
        let Some(scope) = crate::model::scope().filter(|_| !fields.is_empty()) else { return self };
        for f in fields {
            let table = scope.links.iter().find(|l| l.link.data_tab == f.data_tab && l.link.lookup_tab == f.lookup_tab).and_then(|l| l.lookup.as_ref());
            if let Some(how) = table.and_then(|t| Roles::of_source(&t.source).chosen(&f.column)) {
                self.0.insert(f.name.clone(), how);
            }
        }
        self
    }

    /// Whether a linked column is a rate: its own table's mark, else the column's name (never the table's: "Rate table \u{b7} Limit").
    pub fn linked_is_rate(&self, f: &crate::model::ModelFieldRef) -> bool {
        is_rate(self.chosen(&f.name), &f.column)
    }

    /// A column the owner marked Rate % (not a name guess): shown in percent wherever it is shown.
    pub fn marked_rate(&self, col: &str) -> bool {
        self.chosen(col) == Some(TreatAs::Rate)
    }

    /// RS: a column marked Rate % is shown as a percent, never divided into Crore, whatever its name says (the grid, the
    /// summary row, the status bar, copies, exports and the tab's chart all read the tab's formats). Only a column still on
    /// Auto changes: a number format the owner picked wins.
    pub fn apply_formats(&self, formats: &mut std::collections::HashMap<String, crate::models::ColumnFormatSpec>) {
        use crate::models::{ColumnFormatSpec, MetricFormatType};
        for (col, how) in &self.0 {
            if *how != TreatAs::Rate {
                continue;
            }
            let f = formats.entry(col.clone()).or_insert_with(ColumnFormatSpec::default);
            if f.fmt_type == MetricFormatType::Auto {
                f.fmt_type = MetricFormatType::PercentAsIs;
            }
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

/// How a script the app writes for the owner (the Python chart starter, the Python snippets) totals a number column by group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptValue {
    /// A balance or another plain number: added up.
    Total(String),
    /// A rate: averaged with the balance as the weight (the owner's rule, 7 Dec 2026), never added.
    WeightedRate { rate: String, weight: String },
    /// A rate with no balance column to weigh it by: a plain average, and the script says so.
    PlainRate(String),
}

impl ScriptValue {
    /// The column the value is shown under.
    pub fn column(&self) -> &str {
        match self {
            ScriptValue::Total(c) | ScriptValue::PlainRate(c) => c,
            ScriptValue::WeightedRate { rate, .. } => rate,
        }
    }
}

/// The number column a written script should show first, and how it is totalled: a balance first, then another plain number
/// (never an ID / key), and only when there is neither, a rate (weighted by the balance column as `measures::rate_weight_column`
/// picks it, else a plain average). `None` when the table has no number column a script can use.
pub fn script_value(numeric: &[String], control: Option<&str>, roles: &Roles) -> Option<ScriptValue> {
    let shown = |c: &str| TreatAs::shown(roles.chosen(c), c);
    if let Some(c) = numeric.iter().find(|c| shown(c) == TreatAs::Balance).or_else(|| numeric.iter().find(|c| shown(c) == TreatAs::Plain)) {
        return Some(ScriptValue::Total(c.clone()));
    }
    script_rate(numeric, control, roles)
}

/// The first rate column, weighted by the balance when there is one, else a plain average; `None` when no column is a rate.
pub fn script_rate(numeric: &[String], control: Option<&str>, roles: &Roles) -> Option<ScriptValue> {
    let rate = numeric.iter().find(|c| roles.is_rate(c))?;
    Some(match crate::measures::rate_weight_column(numeric, control, rate, roles) {
        Some(weight) => ScriptValue::WeightedRate { rate: rate.clone(), weight },
        None => ScriptValue::PlainRate(rate.clone()),
    })
}
