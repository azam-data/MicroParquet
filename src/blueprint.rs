//! The dashboard's JSON blueprint: its pages and cards without any numbers, and what it takes to apply one to another
//! project (the v6 "JSON / PBIT Importer" window). A blueprint names data tables, their columns, measures and chart or
//! pivot tabs; importing it matches each of those names (a "slot") to something in the open project. A card that uses a
//! slot with no match is left out and counted: it is never pointed at a different column by guesswork.

use crate::dashboard::{DashItem, DashItemKind, DashPage, Dashboard};
use crate::file_format::{upgrade_at, Formats, Part, CURRENT, FORMAT_KEY};
use crate::kpi::{KpiSource, TableStat};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const KIND: &str = "pivotry-dashboard-blueprint";

/// A tab the blueprint's cards read, by the key they use and the title it had.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TabName {
    pub key: String,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct Blueprint {
    pub dashboard: Dashboard,
    pub tabs: Vec<TabName>,
}

/// The blueprint as JSON (pages, cards, places, filters; no numbers and no design pictures). `tabs` names every tab of the
/// project, so that the keys in the cards can be read elsewhere.
pub fn to_json(dash: &Dashboard, tabs: &[TabName]) -> Result<String> {
    let mut d = dash.clone();
    d.templates.clear();
    let used = used_tab_keys(&d);
    let tabs: Vec<&TabName> = tabs.iter().filter(|t| used.contains(&t.key)).collect();
    let body = serde_json::to_value(&d).context("The dashboard could not be turned into a blueprint.")?;
    let out = serde_json::json!({ "kind": KIND, FORMAT_KEY: CURRENT, "tables": tabs, "dashboard": body });
    Ok(serde_json::to_string_pretty(&out)?)
}

pub fn export(dash: &Dashboard, tabs: &[TabName], path: &Path) -> Result<String> {
    if dash.pages.is_empty() {
        bail!("The dashboard has no pages to put in a blueprint.");
    }
    let text = to_json(dash, tabs)?;
    let tmp = path.with_extension("json.part");
    crate::whole_file::write_through(&tmp, text.as_bytes()).with_context(|| format!("The file {} could not be written. Close it and try again.", path.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("The file {} could not be replaced. Close it and try again.", path.display()))?;
    Ok(format!("JSON blueprint written to {}.", path.display()))
}

pub fn parse(text: &str) -> Result<Blueprint> {
    if text.starts_with("PK") {
        bail!("This is a Power BI file (.pbit or .pbix), which the app can't read yet. Paste or open a JSON blueprint exported from this app.");
    }
    let mut v: serde_json::Value = serde_json::from_str(text).context("This is not JSON. Paste or open a JSON blueprint exported from this app.")?;
    if v.get("kind").and_then(|k| k.as_str()) != Some(KIND) {
        bail!("This JSON is not a dashboard blueprint. Export one from the Dashboard page: Export \u{25be} \u{2192} Export JSON blueprint.");
    }
    let from = Formats::APP.check(&v, FORMAT_KEY)?;
    upgrade_at(&mut v, "/dashboard", Part::Dashboard, from)?;
    let tabs: Vec<TabName> = serde_json::from_value(v.get("tables").cloned().unwrap_or_default()).context("The blueprint's list of tables is damaged. Export it again.")?;
    let mut dashboard: Dashboard = serde_json::from_value(v.get("dashboard").cloned().unwrap_or_default()).context("The blueprint's dashboard could not be read. Export it again with this version of the app.")?;
    dashboard.validate()?;
    // the design pictures are not in a blueprint, so a page or a slot that needs one stands without it
    for p in &mut dashboard.pages {
        p.background = None;
        p.slots.clear();
        p.items.iter_mut().for_each(|i| i.slot = None);
    }
    Ok(Blueprint { dashboard, tabs })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SlotKind {
    Table,
    Field,
    Measure,
    /// A chart or pivot tab that a card shows.
    Tab,
}

impl SlotKind {
    pub fn word(self) -> &'static str {
        match self {
            SlotKind::Table => "Table",
            SlotKind::Field => "Field",
            SlotKind::Measure => "Measure",
            SlotKind::Tab => "Chart or pivot",
        }
    }
}

/// One name the blueprint needs. `table` is the blueprint's table key for a field, else empty.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Slot {
    pub kind: SlotKind,
    pub table: String,
    pub name: String,
}

impl Blueprint {
    pub fn tab_title<'a>(&'a self, key: &'a str) -> &'a str {
        self.tabs.iter().find(|t| t.key == key).map(|t| t.title.as_str()).unwrap_or(key)
    }

    /// Every slot, tables first (a field's targets depend on its table).
    pub fn slots(&self) -> Vec<Slot> {
        let mut out = std::collections::BTreeSet::new();
        for p in &self.dashboard.pages {
            for i in &p.items {
                let mut item = i.clone();
                visit_item(&mut item, &mut |s, _| {
                    out.insert(s);
                });
            }
            for f in &p.filters {
                let mut f = f.clone();
                visit_filter(&mut f, &mut |s, _| {
                    out.insert(s);
                });
            }
        }
        out.into_iter().collect()
    }
}

/// Calls `f` with each slot of the card and a place to write the matched name.
fn visit_item(item: &mut DashItem, f: &mut dyn FnMut(Slot, &mut String)) {
    fn table(key: &mut String, f: &mut dyn FnMut(Slot, &mut String)) -> String {
        let old = key.clone();
        f(Slot { kind: SlotKind::Table, table: String::new(), name: old.clone() }, key);
        old
    }
    fn field(t: &str, name: &mut String, f: &mut dyn FnMut(Slot, &mut String)) {
        if !name.is_empty() {
            f(Slot { kind: SlotKind::Field, table: t.to_string(), name: name.clone() }, name);
        }
    }
    match &mut item.kind {
        DashItemKind::Chart(k) | DashItemKind::Pivot(k) => {
            let name = k.clone();
            f(Slot { kind: SlotKind::Tab, table: String::new(), name }, k);
        }
        DashItemKind::Kpi(spec) => {
            let mut card_table = None;
            match &mut spec.source {
                KpiSource::Measure(name) => {
                    if !name.is_empty() {
                        f(Slot { kind: SlotKind::Measure, table: String::new(), name: name.clone() }, name);
                    }
                }
                KpiSource::Value { tab, value } => {
                    let t = table(tab, f);
                    field(&t, &mut value.field, f);
                    if let Some(w) = value.weight_col.as_mut() {
                        field(&t, w, f);
                    }
                    card_table = Some(t);
                }
            }
            if let Some(t) = card_table {
                if let Some(TableStat::TopShare { dim, .. }) = spec.table_stat.as_mut() {
                    field(&t, dim, f);
                }
                if let Some(c) = spec.closing_on.as_mut() {
                    field(&t, c, f);
                }
            }
        }
        DashItemKind::TableChart(chart) => {
            let t = table(&mut chart.tab, f);
            let c = &mut chart.chart;
            // a name the chart reads through a link or a date part is the model's, not a column of this table
            if c.category_model.is_none() && c.category_part.is_none() {
                field(&t, &mut c.category, f);
            }
            if c.series_model.is_none() && c.series_part.is_none() {
                if let Some(s) = c.series.as_mut() {
                    field(&t, s, f);
                }
            }
            if c.facet_model.is_none() && c.facet_part.is_none() {
                if let Some(s) = c.facet.as_mut() {
                    field(&t, s, f);
                }
            }
            if c.value_models.is_empty() {
                for s in [c.value.as_mut(), c.weight.as_mut()].into_iter().flatten() {
                    field(&t, s, f);
                }
                for m in c.measures.iter_mut().chain(c.size.as_mut()) {
                    for s in [m.column.as_mut(), m.weight.as_mut()].into_iter().flatten() {
                        field(&t, s, f);
                    }
                }
            }
            for fl in &mut c.filters {
                field(&t, &mut fl.column, f);
            }
            for d in &mut c.drill {
                if d.model.is_none() && d.part.is_none() {
                    field(&t, &mut d.name, f);
                }
            }
        }
        DashItemKind::Extended(e) => {
            let t = table(&mut e.tab, f);
            field(&t, &mut e.cat_col, f);
            field(&t, &mut e.val_col, f);
            field(&t, &mut e.val2_col, f);
            for c in [&mut e.date_col, &mut e.end_col, &mut e.level2_col, &mut e.target_col, &mut e.weight_col].into_iter().chain(&mut e.rate_cols) {
                field(&t, c, f);
            }
        }
        DashItemKind::Text(_) | DashItemKind::Image(_) | DashItemKind::Slicer(_) => {}
    }
}

fn visit_filter(filter: &mut crate::dashboard::PageFilter, f: &mut dyn FnMut(Slot, &mut String)) {
    let t = filter.tab.clone();
    f(Slot { kind: SlotKind::Table, table: String::new(), name: t.clone() }, &mut filter.tab);
    if filter.model.is_none() {
        let name = filter.field.clone();
        let renamed = filter.label == name;
        f(Slot { kind: SlotKind::Field, table: t, name }, &mut filter.field);
        if renamed {
            filter.label = filter.field.clone();
        }
    }
}

fn used_tab_keys(d: &Dashboard) -> HashSet<String> {
    let mut keys = HashSet::new();
    for p in &d.pages {
        for i in &p.items {
            visit_item(&mut i.clone(), &mut |s, _| {
                if matches!(s.kind, SlotKind::Table | SlotKind::Tab) {
                    keys.insert(s.name);
                }
            });
        }
        keys.extend(p.filters.iter().map(|f| f.tab.clone()));
    }
    keys
}

/// What the open project offers.
#[derive(Clone, Debug, Default)]
pub struct Targets {
    /// The data tables: project key, title, column names.
    pub tables: Vec<(String, String, Vec<String>)>,
    /// Chart and pivot tabs: project key, title.
    pub tabs: Vec<(String, String)>,
    pub measures: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Match {
    Same,
    /// The same name but for capitals, spaces and underscores.
    Close,
}

fn loose(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').flat_map(char::to_lowercase).collect()
}

/// The choices of a slot as (value, what is shown). A field's choices are the columns of the table its own table was
/// matched to.
pub fn choices(slot: &Slot, targets: &Targets, mapping: &Mapping) -> Vec<(String, String)> {
    match slot.kind {
        SlotKind::Table => targets.tables.iter().map(|(k, t, _)| (k.clone(), t.clone())).collect(),
        SlotKind::Tab => targets.tabs.clone(),
        SlotKind::Measure => targets.measures.iter().map(|m| (m.clone(), m.clone())).collect(),
        SlotKind::Field => {
            let table = mapping.get(&Slot { kind: SlotKind::Table, table: String::new(), name: slot.table.clone() });
            targets.tables.iter().filter(|(k, _, _)| Some(k) == table).flat_map(|(_, _, cols)| cols.iter().map(|c| (c.clone(), c.clone()))).collect()
        }
    }
}

/// Slot → the chosen value in this project. A slot that is absent has no match.
pub type Mapping = BTreeMap<Slot, String>;

/// The match of one slot by name. Two equally good names are no match: the owner picks.
pub fn match_of(bp: &Blueprint, slot: &Slot, targets: &Targets, mapping: &Mapping) -> Option<(String, Match)> {
    let wanted = match slot.kind {
        SlotKind::Table | SlotKind::Tab => bp.tab_title(&slot.name).to_string(),
        _ => slot.name.clone(),
    };
    let all = choices(slot, targets, mapping);
    for (how, same) in [(Match::Same, true), (Match::Close, false)] {
        let hits: Vec<&(String, String)> = all.iter().filter(|(_, shown)| if same { *shown == wanted } else { loose(shown) == loose(&wanted) }).collect();
        match hits.as_slice() {
            [(v, _)] => return Some((v.clone(), how)),
            [] => {}
            _ => return None,
        }
    }
    None
}

/// Matches every slot by name, tables first.
pub fn auto_match(bp: &Blueprint, targets: &Targets) -> Mapping {
    let mut m = Mapping::new();
    for slot in bp.slots() {
        if let Some((v, _)) = match_of(bp, &slot, targets, &m) {
            m.insert(slot, v);
        }
    }
    m
}

/// The pages ready to add to the open dashboard.
#[derive(Debug)]
pub struct Applied {
    pub pages: Vec<DashPage>,
    pub cards: usize,
    /// Cards and page filters left out because something they use has no match.
    pub left_out: usize,
}

/// Renames every slot to its match and gives pages, cards and filters ids that `fresh` says are free.
pub fn apply(bp: &Blueprint, mapping: &Mapping, fresh: &mut dyn FnMut(&str) -> String) -> Result<Applied> {
    let mut out = Applied { pages: Vec::new(), cards: 0, left_out: 0 };
    for page in &bp.dashboard.pages {
        let mut p = page.clone();
        p.id = fresh("p");
        p.items.clear();
        p.filters.clear();
        let mut filter_ids: HashMap<String, String> = HashMap::new();
        for f in &page.filters {
            let mut f = f.clone();
            let mut ok = true;
            visit_filter(&mut f, &mut |s, place| match mapping.get(&s) {
                Some(v) => *place = v.clone(),
                None => ok = false,
            });
            if ok {
                let id = fresh("f");
                filter_ids.insert(std::mem::replace(&mut f.id, id.clone()), id);
                p.filters.push(f);
            } else {
                out.left_out += 1;
            }
        }
        for i in &page.items {
            let mut i = i.clone();
            let mut ok = true;
            visit_item(&mut i, &mut |s, place| match mapping.get(&s) {
                Some(v) => *place = v.clone(),
                None => ok = false,
            });
            // a slicer's card goes with its filter
            if let DashItemKind::Slicer(s) = &mut i.kind {
                match filter_ids.get(&s.filter) {
                    Some(n) => s.filter = n.clone(),
                    None => ok = false,
                }
            }
            if ok {
                i.id = fresh("i");
                out.cards += 1;
                p.items.push(i);
            } else {
                out.left_out += 1;
            }
        }
        // what a reader had picked belonged to the other project's data; bookmarks follow the filters' new ids
        p.state = Default::default();
        for v in &mut p.views {
            v.picks.retain_mut(|(id, _)| filter_ids.get(id).map(|n| *id = n.clone()).is_some());
            v.latest.retain_mut(|id| filter_ids.get(id).map(|n| *id = n.clone()).is_some());
            v.cross = None;
        }
        out.pages.push(p);
    }
    if out.cards == 0 {
        bail!("No card of this blueprint can be added: match its tables and fields first.");
    }
    Ok(out)
}
