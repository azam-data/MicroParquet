//! The design gallery: ready-made drawings that are filled with the user's own columns.
//!
//! - `assets/designs/designs.json`: the list of designs and whole pages, and what each design asks for.
//! - `assets/designs/designs.js`: how each one is drawn and what it says, run by the small script engine of `recipes::engine`.
//! - `assets/designs/everyday.js`: the same for the everyday charts.
//! - `data`: the numbers a design is given, worked out by the app's own rules (rates weighted, balances on their last date).
//! - `fit`: which columns of a table a design can take.
//! - `draw`: the drawing in a rectangle.
//! - `gallery`: what the gallery works out: the user's tables, a design on one of them, the designs the user kept, a whole page.
//! - `picture`: a whole page as one picture, and the small pictures of the plain charts.
//! - `samples`: the made-up tables the gallery shows a design with.

pub mod data;
pub mod draw;
pub mod fit;
pub mod gallery;
pub mod picture;
pub mod samples;

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The form's name among the extended charts.
pub const KIND: &str = "Design";
pub(crate) const SCRIPT: &str = include_str!("../../assets/designs/designs.js");
/// The everyday charts: smoothed lines, columns, a pie. It uses the helpers of `SCRIPT`, so it is read after it.
pub(crate) const EVERYDAY: &str = include_str!("../../assets/designs/everyday.js");
/// The small pictures of the plain charts in the gallery's list.
pub(crate) const ICONS: &str = include_str!("../../assets/designs/chart_icons.js");
/// The outlines of the 64 districts, for the design that draws them (credit in the file and in `THIRD_PARTY_NOTICES.md`).
pub(crate) const DISTRICTS: &str = include_str!("../../assets/designs/districts.js");
const LIST: &str = include_str!("../../assets/designs/designs.json");

/// What a part of a design takes, and how its column is read.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// Names to group by.
    Name,
    /// A column with exactly two different values.
    Side,
    /// Time buckets, or a due date or days left put into buckets.
    Bucket,
    /// A month a thing falls due in.
    DueMonth,
    /// Days left, or a due date counted from the table's date.
    DaysLeft,
    /// Dates, one for each month.
    Month,
    /// Dates as they are.
    Day,
    /// A number that orders or places things.
    Number,
    /// A rate that makes the groups, to a hundredth.
    RateKey,
    /// Lengths of time in words: "91 days", "5 years".
    Tenor,
    /// Districts of Bangladesh.
    Place,
    /// "At least" or "at most".
    Rule,
    /// The item another item is part of; blank for the one at the top.
    Parent,
    Weekday,
    Hour,
    /// An amount: added up, and a balance read on its last date.
    Amount,
    /// A rate: averaged, weighted by its amount.
    Rate,
    /// An amount as it stands: one row for each thing.
    Money,
    /// Any number as it stands: one row for each thing.
    Plain,
    Score,
}

impl Part {
    /// It is a figure of a group; the others make the groups.
    pub fn is_value(self) -> bool {
        matches!(self, Part::Amount | Part::Rate | Part::Money | Part::Plain | Part::Score)
    }

    pub fn is_amount(self) -> bool {
        matches!(self, Part::Amount | Part::Money)
    }

    /// A figure that is read as it stands, never added up.
    pub fn as_it_stands(self) -> bool {
        matches!(self, Part::Money | Part::Plain | Part::Score)
    }
}

/// A part of a design that a column is picked for.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Role {
    pub key: String,
    pub label: String,
    pub kind: Part,
    /// Its column in the design's sample table.
    pub sample: String,
    /// Words in a column's name that speak for it, with "|" between them.
    #[serde(default)]
    pub words: String,
    /// Never guessed for a column without one of the words.
    #[serde(default)]
    pub named: bool,
}

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Design {
    pub id: String,
    topic: String,
    topic_gen: String,
    name: String,
    name_gen: String,
    ask: String,
    ask_gen: String,
    /// Its sample table (`samples`).
    pub table: String,
    /// The sample's rows it is about: a column and its value.
    #[serde(default)]
    pub only: Option<(String, String)>,
    pub roles: Vec<Role>,
}

/// The words of an edition: MicroParquet speaks of banking, the general edition does not.
fn worded<'a>(bank: &'a str, general: &'a str) -> &'a str {
    if crate::edition::HAS_BANKING { bank } else { general }
}

impl Design {
    pub fn name(&self) -> &str {
        worded(&self.name, &self.name_gen)
    }

    pub fn topic(&self) -> &str {
        worded(&self.topic, &self.topic_gen)
    }

    /// The question the design answers.
    pub fn ask(&self) -> &str {
        worded(&self.ask, &self.ask_gen)
    }

    pub fn role(&self, key: &str) -> Option<&Role> {
        self.roles.iter().find(|r| r.key == key)
    }
}

/// A design on a whole page: how many of the page's 12 columns it takes, and its height beside the others.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct PageTile {
    pub design: String,
    pub wide: usize,
    pub high: usize,
}

/// A whole page: figures on top, designs under them.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    name: String,
    name_gen: String,
    ask: String,
    ask_gen: String,
    pub figures: Vec<String>,
    pub tiles: Vec<PageTile>,
}

impl Page {
    pub fn name(&self) -> &str {
        worded(&self.name, &self.name_gen)
    }

    /// The question the page answers.
    pub fn ask(&self) -> &str {
        worded(&self.ask, &self.ask_gen)
    }
}

#[derive(Deserialize, Default)]
struct List {
    designs: Vec<Design>,
    /// The figures on top of the whole pages.
    figures: Vec<Design>,
    pages: Vec<Page>,
    needs: std::collections::BTreeMap<String, String>,
}

fn list() -> &'static List {
    static LIST_READ: OnceLock<List> = OnceLock::new();
    // the list is part of the app; `every_design_is_listed` reads it in the tests
    LIST_READ.get_or_init(|| serde_json::from_str(LIST).unwrap_or_default())
}

pub fn all() -> &'static [Design] {
    &list().designs
}

pub fn pages() -> &'static [Page] {
    &list().pages
}

pub fn find(id: &str) -> Option<&'static Design> {
    all().iter().chain(&list().figures).find(|d| d.id == id)
}

/// Whether it is a figure of a whole page: a number and a line, on a card of its own name.
pub fn is_figure(id: &str) -> bool {
    list().figures.iter().any(|d| d.id == id)
}

/// What a part needs, in words: "month-end dates".
pub fn needs(part: Part) -> String {
    let key = serde_json::to_value(part).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    list().needs.get(&key).cloned().unwrap_or(key)
}

/// The colours of a design.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum LookKind {
    /// The app's own, light or dark with the page.
    #[default]
    App,
    Blue,
    /// The bright colours of `charts::looks::ChartPalette::Colourful`, on the app's own page, light or dark.
    Colourful,
}

impl LookKind {
    pub const ALL: [LookKind; 3] = [LookKind::App, LookKind::Blue, LookKind::Colourful];

    /// The look of this name.
    pub fn named(label: &str) -> Option<LookKind> {
        LookKind::ALL.into_iter().find(|l| l.label() == label)
    }

    pub fn label(self) -> &'static str {
        match self {
            LookKind::App => "App colours",
            LookKind::Blue => "Pale blue",
            LookKind::Colourful => "Colourful",
        }
    }
}

/// The column picked for a part.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct DesignPick {
    pub role: String,
    pub column: String,
}

/// "Rows where `column` is `value`".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct OnlyRows {
    pub column: String,
    pub value: String,
}

/// A design as a chart of the project uses it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct DesignUse {
    pub id: String,
    pub picks: Vec<DesignPick>,
    pub only: Option<OnlyRows>,
    pub look: LookKind,
}

impl DesignUse {
    pub fn column(&self, role: &str) -> Option<&str> {
        self.picks.iter().find(|p| p.role == role).map(|p| p.column.as_str()).filter(|c| !c.trim().is_empty())
    }

    pub fn design(&self) -> Result<&'static Design, String> {
        find(&self.id).ok_or_else(|| format!("This version of the app has no design called '{}'. Update the app.", self.id))
    }

    /// The columns in use, once each.
    pub fn columns(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for c in self.picks.iter().map(|p| &p.column).chain(self.only.iter().map(|o| &o.column)) {
            if !c.trim().is_empty() && !out.contains(c) {
                out.push(c.clone());
            }
        }
        out
    }
}

/// A column's name as the designs write it: "Now_Pct" is "Now %".
pub fn spoken(column: &str) -> String {
    let words: Vec<&str> = column.split(|c: char| c == '_' || c.is_whitespace()).filter(|w| !w.is_empty()).map(|w| if matches!(w.to_ascii_lowercase().as_str(), "pct" | "percent") { "%" } else { w }).collect();
    if words.is_empty() { column.to_string() } else { words.join(" ") }
}
