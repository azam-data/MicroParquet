//! One item of a viewer file: its totals and how its numbers are worked out from them, for any level and pick.

use super::tables::{self, Tables};
use crate::charts::spec::ChartSpec;
use crate::dashboard::{compute_item, ItemData, ItemRequest, ItemSource, PageFilter};
use crate::kpi::KpiSpec;
use crate::measures::{ColumnKind, NamedMeasure};
use crate::model::{CalendarScope, DateLink, Link, ModelContext, ModelTab, SavedFormulaMeasure, ScopeLink};
use crate::models::PivotSpec;
use crate::project::SavedExtendedChart;
use crate::treat_as::TreatAs;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What the item is, without where its table comes from.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Look {
    Chart { spec: Box<ChartSpec>, data_tab: String },
    Pivot(Box<PivotSpec>),
    Kpi { spec: Box<KpiSpec>, tab: String },
    Extended(Box<SavedExtendedChart>),
}

impl Look {
    pub fn of(source: &ItemSource) -> Option<Look> {
        Some(match source {
            // the chart's data tab is not saved with a chart, so it is kept beside it
            ItemSource::Chart { spec, .. } => Look::Chart { data_tab: spec.data_tab.clone(), spec: Box::new(spec.clone()) },
            ItemSource::Pivot { spec, .. } => Look::Pivot(Box::new(spec.clone())),
            ItemSource::Kpi { spec, tab_key, .. } => Look::Kpi { spec: Box::new(spec.clone()), tab: tab_key.clone() },
            ItemSource::Extended { chart, .. } => Look::Extended(Box::new(chart.clone())),
            ItemSource::Text(_) | ItemSource::Image(_) | ItemSource::Slicer { .. } | ItemSource::Protected(_) => return None,
        })
    }

    /// The item over table `name`.
    pub fn over(&self, name: &str, treat: &BTreeMap<String, TreatAs>) -> ItemSource {
        let (base, steps) = (tables::source(name, treat), Vec::new());
        match self {
            Look::Chart { spec, data_tab } => ItemSource::Chart { base, steps, spec: ChartSpec { data_tab: data_tab.clone(), ..(**spec).clone() } },
            Look::Pivot(spec) => ItemSource::Pivot { base, steps, spec: (**spec).clone() },
            Look::Kpi { spec, tab } => ItemSource::Kpi { spec: (**spec).clone(), tab_key: tab.clone(), base, steps },
            Look::Extended(chart) => ItemSource::Extended { base, steps, chart: (**chart).clone() },
        }
    }

    /// Takes out what the reader may not have and the numbers do not need: a Python chart's script and the tables it reads.
    pub fn scrub(&mut self) {
        if let Look::Chart { spec, .. } = self {
            scrub_chart(spec);
        }
    }
}

pub(super) fn scrub_chart(spec: &mut ChartSpec) {
    if let Some(p) = &mut spec.python {
        p.script.clear();
        p.tables.clear();
        if let Some(i) = &mut p.last {
            i.file.clear();
        }
    }
}

/// A link of the model with its lookup table in the file.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HeldLink {
    pub link: Link,
    pub title: String,
    pub table: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct HeldCalendar {
    pub settings: crate::dates::CalendarSettings,
    pub tab: String,
    pub date_links: Vec<DateLink>,
    /// Days since 1 Jan 1970.
    pub as_of: Option<i32>,
}

/// The part of the project's model the item reads.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct HeldModel {
    pub links: Vec<HeldLink>,
    pub calendar: Option<HeldCalendar>,
    pub kinds: Vec<ColumnKind>,
    pub measures: Vec<NamedMeasure>,
}

impl HeldModel {
    pub fn context(&self, titles: &[(String, String)]) -> ModelContext {
        let none = BTreeMap::new();
        ModelContext {
            links: self.links.iter().map(|l| ScopeLink { link: l.link.clone(), lookup: Some(ModelTab { key: l.link.lookup_tab.clone(), title: l.title.clone(), nickname: None, source: tables::source(&l.table, &none), steps: Vec::new() }), refusal: None }).collect(),
            temp_dir: std::env::temp_dir(),
            calendar: self.calendar.as_ref().map(|c| CalendarScope { settings: c.settings, tab: c.tab.clone(), date_links: c.date_links.clone(), as_of: c.as_of.and_then(crate::dates::date_from_days), titles: titles.to_vec() }),
            kinds: self.kinds.clone(),
            measures: self.measures.clone(),
            ..Default::default()
        }
    }
}

/// Totals that give every level and every pick.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Totals {
    pub look: Look,
    pub table: String,
    pub treat: BTreeMap<String, TreatAs>,
    pub model: Option<HeldModel>,
    pub formulas: Vec<SavedFormulaMeasure>,
    /// The title of the item's own table by its key, as a formula and the notes name it.
    pub titles: Vec<(String, String)>,
    /// The picks that are always on.
    pub always: Vec<(PageFilter, Vec<String>)>,
    /// The fields a pick can be on.
    pub fields: BTreeSet<String>,
}

/// Ready answers, for numbers that can't be added up from totals: one for each level and pick.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Answers {
    pub list: Vec<(String, ItemData)>,
    /// The item's picks can be made only one at a time.
    pub one_pick: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum Way {
    Totals(Box<Totals>),
    Answers(Answers),
}

/// How an item shows its numbers: the divisor, the decimals and the unit's word.
pub type Scale = Option<(f64, usize, String)>;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedItem {
    pub title: String,
    pub data_tab: Option<String>,
    pub scale: Scale,
    /// What the item is, for a click on it.
    pub look: Look,
    pub way: Way,
}

/// An item of an opened file.
#[derive(Clone, Debug)]
pub struct HeldItem {
    /// Tells it from the same item of a file opened before.
    pub mark: String,
    pub saved: SavedItem,
    pub tables: Tables,
}

/// What a card says for a pick the file has no numbers for.
pub const NOT_IN_FILE: &str = "This file has no numbers for this choice on this card. Pick one value at a time, or clear a filter.";

/// The name of a state: the picks in the order of their fields, and the levels gone down.
pub fn state_key(picks: &[(PageFilter, Vec<String>)], drill: &[String]) -> String {
    let mut all: Vec<(&str, Vec<&str>)> = picks
        .iter()
        .map(|(f, v)| {
            let mut v: Vec<&str> = v.iter().map(String::as_str).collect();
            if f.kind.is_range() {
                // its two ends, in their order
                v.push("range");
            } else {
                v.sort();
                v.dedup();
            }
            (f.field.as_str(), v)
        })
        .collect();
    all.sort();
    // the same pick by a filter and by a click is one pick
    all.dedup();
    serde_json::json!([all, drill]).to_string()
}

impl HeldItem {
    pub fn compute(&self, picks: &[(PageFilter, Vec<String>)], drill: &[String]) -> Result<ItemData> {
        match &self.saved.way {
            Way::Answers(a) => {
                let key = state_key(picks, drill);
                match a.list.iter().find(|x| x.0 == key) {
                    Some((_, d)) => Ok(d.clone()),
                    None => bail!("{NOT_IN_FILE}"),
                }
            }
            Way::Totals(t) => {
                if let Some((f, _)) = picks.iter().find(|(f, _)| !t.fields.contains(&f.field)) {
                    bail!("This file has no numbers of this card by '{}', so that choice can't reach it.", f.label);
                }
                let req = ItemRequest { item_id: String::new(), source: t.look.over(&t.table, &t.treat), picks: picks.iter().chain(&t.always).cloned().collect(), drill: drill.to_vec(), temp_dir: std::env::temp_dir() };
                let model = t.model.as_ref().map(|m| Arc::new(m.context(&t.titles)));
                let titles = Some(Arc::new(t.titles.clone()));
                tables::with(self.tables.clone(), || crate::model::with_scope(model, || crate::formula_measures::with_measures_scope(Some(Arc::new(t.formulas.clone())), || crate::formula_measures::with_table_titles_scope(titles, || compute_item(&req)))))
            }
        }
    }

    /// The item as its project had it, for what a click on it means.
    pub fn inner(&self) -> ItemSource {
        self.saved.look.over("", &BTreeMap::new())
    }
}

/// An answer without what the reader may not have.
pub fn scrub_answer(d: &mut ItemData) {
    if let ItemData::Chart(c) = d {
        scrub_chart(&mut c.spec);
        c.spec.filters.clear();
        if let Some(i) = &mut c.picture {
            i.file.clear();
        }
    }
}
