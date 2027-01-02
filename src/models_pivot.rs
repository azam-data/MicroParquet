//! The settings a pivot table is made of: its values, filters, layout and how the Pivots page shows it. Split from `models` (which
//! re-exports all of it).

use crate::models::*;
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

/// One value field of a pivot table.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotValue {
    pub field: String,
    #[serde(default)]
    pub agg: PivotAgg,
    /// The weight column of a weighted average (also of "W.Avg at closing").
    #[serde(default)]
    pub weight_col: Option<String>,
    /// A time aggregation (Phase 9 M3): when set it is the aggregation and `agg` is not used. Not written when none, so old pivots
    /// keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeValue>,
    /// How this value is shown: "Show values as", the scale and the decimals (format 19).
    #[serde(default, skip_serializing_if = "ValueLook::is_default")]
    pub look: ValueLook,
}

/// How one value of a pivot is shown.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ValueLook {
    #[serde(default)]
    pub show_as: PivotShowAs,
    #[serde(default)]
    pub scale: PivotScale,
    /// `None`: as set in the View menu.
    #[serde(default)]
    pub decimals: Option<u8>,
}

impl ValueLook {
    pub fn is_default(&self) -> bool {
        *self == ValueLook::default()
    }
}

/// The most decimals a value can be given.
pub const PIVOT_MAX_DECIMALS: u8 = 4;

/// What the Pivots page draws on top of the pivot's numbers (format 19). None of it changes the flat table.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotDisplay {
    /// The Grand total line is the first line, not the last.
    #[serde(default)]
    pub totals_top: bool,
    /// A group's label is written once, not on every line under it (Outline and Tabular).
    #[serde(default)]
    pub hide_repeats: bool,
    #[serde(default)]
    pub data_bars: bool,
    #[serde(default)]
    pub heatmap: bool,
    #[serde(default)]
    pub sparklines: bool,
    /// The field a sparkline runs across; empty: the first Columns field.
    #[serde(default)]
    pub spark_field: String,
    /// The groups that are folded, each by its Rows values from the outermost.
    #[serde(default)]
    pub collapsed: Vec<Vec<Option<String>>>,
}

impl PivotDisplay {
    pub fn is_default(&self) -> bool {
        *self == PivotDisplay::default()
    }
}

impl PivotValue {
    /// What a share is called on the value's chip: "%GT", "%Row", "%Col".
    pub fn share_word(&self) -> Option<&'static str> {
        match self.look.show_as {
            PivotShowAs::NoCalculation => None,
            PivotShowAs::PctOfRowTotal => Some("%Row"),
            PivotShowAs::PctOfColumnTotal => Some("%Col"),
            PivotShowAs::PctOfGrandTotal => Some("%GT"),
        }
    }

    /// "Sum of Balance", "W.Avg of Rate by Balance", "Closing balance of Balance".
    pub fn label(&self) -> String {
        if let Some(t) = &self.time {
            return t.heading(&self.field, self.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()), false);
        }
        match (&self.agg, self.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty())) {
            (PivotAgg::WeightedAvg, Some(w)) => format!("W.Avg of {} by {}", self.field, w),
            // R11: a formula measure is headed by its name
            (PivotAgg::Formula, _) => self.field.clone(),
            (a, _) => format!("{} of {}", a.label(), self.field),
        }
    }
}

/// A filter of a pivot table: only rows whose field is one of `values` are used; `None` is a blank value.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotFilter {
    pub field: String,
    #[serde(default)]
    pub values: Vec<Option<String>>,
}

/// "Show values as" of a pivot table.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum PivotShowAs {
    #[default]
    NoCalculation,
    PctOfRowTotal,
    PctOfColumnTotal,
    PctOfGrandTotal,
}

impl PivotShowAs {
    pub fn all() -> &'static [PivotShowAs] {
        &[PivotShowAs::NoCalculation, PivotShowAs::PctOfRowTotal, PivotShowAs::PctOfColumnTotal, PivotShowAs::PctOfGrandTotal]
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotShowAs::NoCalculation => "No calculation",
            PivotShowAs::PctOfRowTotal => "% of row total",
            PivotShowAs::PctOfColumnTotal => "% of column total",
            PivotShowAs::PctOfGrandTotal => "% of grand total",
        }
    }
}

/// The scale a pivot's value columns are shown in. The numbers stay in BDT; this sets each value
/// column's display format (so the global scale is not applied a second time).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotScale {
    /// As set in the View menu.
    #[default]
    Global,
    Plain,
    Thousand,
    Lakh,
    Million,
    Crore,
    Billion,
}

impl PivotScale {
    pub fn all() -> &'static [PivotScale] {
        &[PivotScale::Global, PivotScale::Plain, PivotScale::Thousand, PivotScale::Lakh, PivotScale::Million, PivotScale::Crore, PivotScale::Billion]
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotScale::Global => "As in View",
            PivotScale::Plain => "Plain",
            PivotScale::Thousand => "Thousand",
            PivotScale::Lakh => "Lakh",
            PivotScale::Million => "Million",
            PivotScale::Crore => "Crore",
            PivotScale::Billion => "Billion",
        }
    }

    /// The column format that shows this scale; `None` follows the global setting.
    pub fn format_type(&self) -> Option<MetricFormatType> {
        match self {
            PivotScale::Global => None,
            PivotScale::Plain => Some(MetricFormatType::StandardCommas),
            PivotScale::Thousand => Some(MetricFormatType::BdtThousand),
            PivotScale::Lakh => Some(MetricFormatType::BdtLakh),
            PivotScale::Million => Some(MetricFormatType::BdtMillion),
            PivotScale::Crore => Some(MetricFormatType::BdtCrore),
            PivotScale::Billion => Some(MetricFormatType::BdtBillion),
        }
    }
}

/// "Sort by value": the rows are ordered by the row total of one value field instead of by their labels.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PivotSortByValue {
    /// Index into the pivot's value fields.
    pub value_index: usize,
    /// Highest first.
    #[serde(default)]
    pub descending: bool,
}

/// How a pivot is shown (Phase 9 P2). The pivot step's result is the flat table in both; this only chooses how the screen, the Excel
/// export and the PDF export draw it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotLayout {
    /// One column for each Rows field, subtotals (when ticked) on rows of their own: the layout of every pivot made before Phase 9.
    #[default]
    SideBySide,
    /// One column for each Rows field, each group on a line of its own with its subtotal, its rows under it.
    Outline,
    /// Excel's Compact form: all Rows fields in one "Row Labels" column, each parent row carrying its subtotal, children indented.
    Nested {
        /// An empty line after each top-level group.
        #[serde(default)]
        blank_line_after_group: bool,
    },
}

impl PivotLayout {
    pub fn is_default(&self) -> bool {
        *self == PivotLayout::SideBySide
    }

    pub fn is_nested(&self) -> bool {
        matches!(self, PivotLayout::Nested { .. })
    }

    /// Groups on lines of their own (Nested and Outline): the exports and dashboard cards draw it that way too.
    pub fn is_grouped(&self) -> bool {
        matches!(self, PivotLayout::Nested { .. } | PivotLayout::Outline)
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotLayout::SideBySide => "Side by side",
            PivotLayout::Outline => "Outline",
            PivotLayout::Nested { .. } => "Nested (Excel style)",
        }
    }

    /// "Blank line after each group" (false for Side by side).
    pub fn blank_line(&self) -> bool {
        matches!(self, PivotLayout::Nested { blank_line_after_group: true })
    }
}

/// Everything a pivot table is made of (the step `PivotTable`, the builder dialog and the engine share it).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PivotSpec {
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub values: Vec<PivotValue>,
    #[serde(default)]
    pub filters: Vec<PivotFilter>,
    #[serde(default = "default_true")]
    pub row_totals: bool,
    #[serde(default = "default_true")]
    pub column_totals: bool,
    #[serde(default)]
    pub subtotals: bool,
    #[serde(default)]
    pub sort_by_value: Option<PivotSortByValue>,
    /// The order of the labels of a Rows or Columns field other than Natural (Phase 6 U3).
    #[serde(default)]
    pub field_orders: Vec<PivotFieldOrder>,
    /// Date parts used as fields ("Open Date · Month", Phase 8 W2): added as columns before grouping.
    #[serde(default)]
    pub date_fields: Vec<crate::dates::DateFieldRef>,
    /// Lookup columns used as fields ("Branch master · Region", Phase 9 M1): joined on the worker before grouping, never added to the tab.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_fields: Vec<crate::model::ModelFieldRef>,
    /// How the pivot is shown (Phase 9 P2). Side by side is not written, so pivots made before keep their bytes.
    #[serde(default, skip_serializing_if = "PivotLayout::is_default")]
    pub layout: PivotLayout,
    /// The data tab the pivot was made on, by its project key (Phase 9 M3): its date link gives the time aggregations their dates and
    /// its column tags give the stock warning. Empty (not written) outside a project and on every pivot made before M3.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub data_tab: String,
    /// Totals position, repeat labels, data bars, heatmap, sparklines and folded groups (format 19).
    #[serde(default, skip_serializing_if = "PivotDisplay::is_default")]
    pub display: PivotDisplay,
}

impl PivotSpec {
    /// The columns of the table the pivot reads: its fields, weights and filters, without what it makes itself (date parts) or
    /// reads from the model (linked fields, measures).
    pub fn table_columns(&self) -> Vec<String> {
        let measure = |v: &PivotValue| v.agg == PivotAgg::Formula || v.time.is_some_and(|t| t.agg == TimeAgg::Measure);
        let values = self.values.iter().filter(|v| !measure(v)).flat_map(|v| std::iter::once(&v.field).chain(v.weight_col.as_ref()));
        let named = self.rows.iter().chain(&self.columns).chain(self.filters.iter().map(|f| &f.field)).chain(values);
        let made = |n: &str| self.date_fields.iter().any(|d| d.name == n) || self.model_fields.iter().any(|m| m.name == n);
        let mut out: Vec<String> = Vec::new();
        for n in named.filter(|n| !made(n)).chain(self.date_fields.iter().map(|d| &d.column)) {
            if !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    /// True when a value is a time aggregation.
    pub fn has_time_values(&self) -> bool {
        self.values.iter().any(|v| v.time.is_some())
    }

    /// True when the field is in Rows, Columns, Filters or Values.
    pub fn uses_field(&self, name: &str) -> bool {
        self.labels_with(name) || self.values.iter().any(|v| v.field == name || v.weight_col.as_deref() == Some(name))
    }

    /// True when the field labels the pivot (Rows, Columns or Filters), where a lookup field is text.
    pub fn labels_with(&self, name: &str) -> bool {
        self.rows.iter().chain(self.columns.iter()).any(|f| f == name) || self.filters.iter().any(|f| f.field == name)
    }
}

/// The order chosen for one Rows or Columns field of a pivot (Phase 6 U3).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotFieldOrder {
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub order: crate::sort_lists::SortOrder,
    /// The order turned round (format 30): Z to A, the end of a list first. Blanks stay last. Only written when it is on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}
