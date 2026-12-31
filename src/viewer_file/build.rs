//! Makes the contents of a viewer file from the open dashboard: for each item the merged table that gives every level and pick, or the
//! ready answers when its numbers can't be added up; each one checked against the author's own numbers before it goes in.

use super::compare::same;
use super::file::{key, FilterValues, Manifest, Pack, Shown, FORMAT};
use super::held::{scrub_answer, HeldCalendar, HeldItem, HeldLink, HeldModel, Look, SavedItem, Scale, Totals, Way};
use super::merge::{self, Merged};
use super::needs::{Needs, Table};
use super::states::{self, Axis, Picks};
use super::tables;
use crate::dashboard::{self, compute_item, DashItemKind, DashPage, Dashboard, ItemData, ItemRequest, ItemSource, PageFilter};
use crate::jobs::JobCtx;
use crate::models::{TabSource, TransformStep};
use crate::slicers::SlicerKind;
use crate::treat_as::{Roles, TreatAs};
use anyhow::{anyhow, bail, Context, Result};
use polars::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The rows the author's table is read in while the file is made.
const ROWS: &str = "rows";
const CALENDAR: &str = "calendar";
/// A merged table with more lines than this is as good as the data itself: the item keeps ready answers instead.
const MOST_LINES: usize = 2_000_000;
/// The check and the ready answers read the rows once a state: the more rows, the fewer states.
const CHECKED: (usize, usize, usize) = (60_000_000, 16, 160);
const ANSWERED: (usize, usize, usize) = (600_000_000, 60, 2_500);

fn room(of: (usize, usize, usize), rows: usize) -> usize {
    (of.0 / rows.max(1)).clamp(of.1, of.2)
}

/// An item of the dashboard as the page resolves it.
#[derive(Clone, Debug)]
pub struct ItemPlan {
    pub source: ItemSource,
    pub data_tab: Option<String>,
    /// The title of that table.
    pub table_title: String,
    pub scale: Scale,
    pub title: String,
    /// What the author knows the card by.
    pub label: String,
}

/// What the author chose.
#[derive(Clone, Debug)]
pub struct Plan {
    pub title: String,
    /// The pages of the file.
    pub pages: Vec<DashPage>,
    /// By page and filter (`key`): the filters the reader can use. Another filter stays as it is set now.
    pub filters: BTreeSet<String>,
    /// By page and item (`key`): the item, or why the page itself can't show it.
    pub items: BTreeMap<String, std::result::Result<ItemPlan, String>>,
    pub dashboard: Dashboard,
    pub exports: bool,
    pub shown: Shown,
    pub temp_dir: PathBuf,
}

/// The contents, ready to be locked, and what the author is told before that.
#[derive(Clone, Debug)]
pub struct Built {
    pub bytes: Arc<Vec<u8>>,
    /// Names or single rows the reader would see.
    pub warnings: Vec<String>,
    /// Items not in the file, and items with fewer choices, each with why.
    pub limits: Vec<String>,
}

/// One item to make: what it reads and what can reach it.
struct Work<'a> {
    key: String,
    plan: &'a ItemPlan,
    /// The filters of the file and the clicks that reach the item.
    axes: Vec<Axis>,
    /// Filters left out of the file, with their pick.
    settled: Picks,
    /// The page as it is now.
    now: Picks,
}

fn parts(s: &ItemSource) -> Option<(&TabSource, &[TransformStep])> {
    match s {
        ItemSource::Chart { base, steps, .. } | ItemSource::Pivot { base, steps, .. } | ItemSource::Kpi { base, steps, .. } | ItemSource::Extended { base, steps, .. } => Some((base, steps)),
        ItemSource::Text(_) | ItemSource::Image(_) | ItemSource::Slicer { .. } | ItemSource::Protected(_) => None,
    }
}

/// The fields a click on this item can pick.
fn click_fields(p: &ItemPlan) -> Vec<PageFilter> {
    let Some(tab) = p.data_tab.clone() else { return Vec::new() };
    let field = |name: &str, model: Option<crate::model::ModelFieldRef>| PageFilter { id: "cross".into(), label: name.to_string(), tab: tab.clone(), field: name.to_string(), model, ..Default::default() };
    match &p.source {
        ItemSource::Chart { spec, .. } if spec.drill.is_empty() => if spec.category_part.is_none() && !spec.category.is_empty() { vec![field(&spec.category, spec.category_model.clone())] } else { Vec::new() },
        ItemSource::Chart { spec, .. } => spec.drill.iter().skip(spec.depth()).filter(|l| l.part.is_none()).map(|l| field(&l.name, l.model.clone())).collect(),
        ItemSource::Pivot { spec, .. } => spec.rows.iter().filter(|r| !spec.date_fields.iter().any(|d| d.name == **r)).map(|r| field(r, spec.model_fields.iter().find(|m| m.name == *r).cloned())).collect(),
        _ => Vec::new(),
    }
}

/// The author's own settings of the item with the settled picks in them, where the item has a place for them.
fn with_settled(source: &ItemSource, settled: &Picks) -> ItemSource {
    let mut s = source.clone();
    match &mut s {
        ItemSource::Chart { spec, .. } => *spec = dashboard::chart_spec_with(spec, settled),
        // (a range is no list of values: `by_totals` settles it)
        ItemSource::Pivot { spec, .. } => *spec = dashboard::pivot_spec_with(spec, &settled.iter().filter(|(f, _)| !f.kind.is_range()).cloned().collect::<Picks>()),
        _ => {}
    }
    s
}

/// The rows an item is worked out from here, read once.
struct Source {
    rows: DataFrame,
    treat: BTreeMap<String, TreatAs>,
}

fn treat_of(schema: &Schema, roles: &Roles) -> BTreeMap<String, TreatAs> {
    schema.iter_names().filter_map(|c| roles.chosen(c).map(|t| (c.to_string(), t))).collect()
}

/// The item's numbers as the author's own page works them out.
fn author(work: &Work, src: &Source, picks: &Picks, drill: &[String]) -> Result<ItemData> {
    let look = Look::of(&work.plan.source).ok_or_else(|| anyhow!("This item has no numbers."))?;
    let req = ItemRequest { item_id: String::new(), source: look.over(ROWS, &src.treat), picks: picks.iter().chain(&work.settled).cloned().collect(), drill: drill.to_vec(), temp_dir: std::env::temp_dir() };
    tables::with(Arc::new(BTreeMap::from([(ROWS.to_string(), src.rows.clone())])), || compute_item(&req))
}

/// What a file was going to hold for an item, and the tables of it.
struct Made {
    item: SavedItem,
    tables: BTreeMap<String, DataFrame>,
}

fn held(m: &Made) -> HeldItem {
    HeldItem { mark: String::new(), saved: m.item.clone(), tables: Arc::new(m.tables.clone()) }
}

fn held_model(t: &Table, needs: &Needs, merged: &Merged, name: &str, tables: &mut BTreeMap<String, DataFrame>) -> Result<Option<HeldModel>> {
    let Some(ctx) = crate::model::scope() else { return Ok(None) };
    let title = |tab: &str| ctx.links.iter().filter(|l| l.link.lookup_tab == tab).find_map(|l| l.lookup.as_ref()).map(|x| x.title.clone()).unwrap_or_default();
    let mut out = HeldModel { kinds: ctx.kinds.iter().filter(|k| k.tab == t.data_tab && merged.table.schema().get(&k.column).is_some()).cloned().collect(), measures: needs.measures.clone(), ..Default::default() };
    for (i, l) in merged.lookups.iter().enumerate() {
        let table = format!("{name}#{i}");
        tables.insert(table.clone(), l.table.clone());
        out.links.push(HeldLink { link: l.link.clone(), title: title(&l.link.lookup_tab), table });
    }
    if let Some(c) = ctx.calendar.as_ref().filter(|_| needs.calendar || !needs.clock.is_empty()) {
        if let Some((l, lookup)) = ctx.links.iter().find(|l| l.link.data_tab == t.data_tab && l.link.lookup_tab == c.tab).and_then(|l| l.lookup.as_ref().map(|k| (l, k))) {
            if !tables.contains_key(CALENDAR) {
                let days = crate::engine::compile_tab_lazy(&lookup.source, &lookup.steps, &ctx.temp_dir)?.collect().context("The Calendar could not be read")?;
                tables.insert(CALENDAR.to_string(), days);
            }
            out.links.push(HeldLink { link: l.link.clone(), title: lookup.title.clone(), table: CALENDAR.to_string() });
        }
        out.calendar = Some(HeldCalendar { settings: c.settings, tab: c.tab.clone(), date_links: c.date_links.iter().filter(|l| l.data_tab == t.data_tab).cloned().collect(), as_of: c.as_of.map(crate::dates::days_from_date) });
    }
    Ok(Some(out))
}

/// The item with a merged table, checked state by state. `Err` says why it can't be.
fn by_totals(work: &Work, src: &Source, t: &Table, source: &ItemSource, axes: &[Axis], ctx: &JobCtx) -> Result<Made> {
    if crate::model::scope().is_some_and(|c| c.what_if.is_some()) {
        bail!("a what-if is on");
    }
    let mut own = source.clone();
    let picks: Vec<PageFilter> = axes.iter().map(|a| a.filter.clone()).collect();
    let dates = work.settled.iter().map(|(f, _)| f).filter(|f| f.kind == SlicerKind::DateRange);
    let mut needs = Needs::of(t, &mut own, &picks.iter().chain(dates).cloned().collect::<Vec<_>>());
    let mut always: Picks = Vec::new();
    let pivot = matches!(own, ItemSource::Pivot { .. });
    if pivot || matches!(own, ItemSource::Kpi { .. } | ItemSource::Extended { .. }) {
        for (f, v) in work.settled.iter().filter(|(f, _)| !pivot || f.kind.is_range()) {
            if !needs.settle(t, &own, f, v) {
                always.push((f.clone(), v.clone()));
            }
        }
    }
    if let Some(why) = &needs.why_not {
        bail!("{why}");
    }
    let merged = merge::build(&src.rows, t, &needs)?;
    ctx.check()?;
    if merged.table.height() > MOST_LINES {
        bail!("it has too many groups");
    }
    let mut tables: BTreeMap<String, DataFrame> = BTreeMap::new();
    let model = held_model(t, &needs, &merged, &work.key, &mut tables)?;
    always.extend(merged.always.iter().map(|f| (f.clone(), vec!["1".to_string()])));
    let mut look = Look::of(&own).ok_or_else(|| anyhow!("it has no numbers"))?;
    look.scrub();
    let treat = src.treat.iter().filter(|(c, _)| merged.table.schema().get(c).is_some()).map(|(c, x)| (c.clone(), *x)).collect();
    tables.insert(work.key.clone(), merged.table);
    let totals = Totals { look: look.clone(), table: work.key.clone(), treat, model, formulas: needs.formulas.clone(), titles: vec![(t.data_tab.to_string(), work.plan.table_title.clone())], always, fields: picks.iter().map(|f| f.field.clone()).collect() };
    let made = Made { item: SavedItem { title: work.plan.title.clone(), data_tab: work.plan.data_tab.clone(), scale: work.plan.scale.clone(), look, way: Way::Totals(Box::new(totals)) }, tables };

    // what is checked is what the reader's app will read, after it was written and read back
    let text = serde_json::to_vec(&made.item)?;
    let back = Made { item: serde_json::from_slice(&text)?, tables: made.tables };
    let file = held(&back);
    let compute = |p: &Picks, d: &[String]| author(work, src, p, d);
    for (p, d) in states::sample(axes, room(CHECKED, src.rows.height()), &compute)? {
        ctx.check()?;
        match (compute(&p, &d), file.compute(&p, &d)) {
            (Ok(a), Ok(b)) => same(&a, &b).map_err(|e| anyhow!("its totals differ from yours: {} {e}", states_text(&p, &d)))?,
            (Err(_), Err(_)) => {}
            (a, b) => bail!("its totals differ from yours: {} {}", states_text(&p, &d), a.err().or(b.err()).map(|e| format!("{e:#}")).unwrap_or_default()),
        }
    }
    Ok(back)
}

fn states_text(p: &Picks, d: &[String]) -> String {
    p.iter().map(|(f, v)| crate::slicers::filter_line(f, v)).chain(d.iter().cloned()).collect::<Vec<_>>().join(" \u{203a} ")
}

fn by_answers(work: &Work, src: &Source, ctx: &JobCtx) -> Result<Made> {
    let compute = |p: &Picks, d: &[String]| {
        ctx.check()?;
        author(work, src, p, d)
    };
    let answers = states::answers(&work.axes, &work.now, room(ANSWERED, src.rows.height()), &compute, scrub_answer)?;
    ctx.check()?;
    let mut look = Look::of(&with_settled(&work.plan.source, &Vec::new())).ok_or_else(|| anyhow!("it has no numbers"))?;
    look.scrub();
    clear_filters(&mut look);
    let item = SavedItem { title: work.plan.title.clone(), data_tab: work.plan.data_tab.clone(), scale: work.plan.scale.clone(), look, way: Way::Answers(answers) };
    let text = serde_json::to_vec(&item)?;
    Ok(Made { item: serde_json::from_slice(&text).context("its numbers can't be written to the file")?, tables: BTreeMap::new() })
}

/// The author's own filters may name what the reader is not to see, and ready answers do not need them.
fn clear_filters(look: &mut Look) {
    match look {
        Look::Chart { spec, .. } => spec.filters.clear(),
        Look::Pivot(spec) => spec.filters.clear(),
        Look::Kpi { .. } | Look::Extended(_) => {}
    }
}

/// Words in a column's name that say its values are single customers or accounts.
const PERSON_WORDS: [&str; 18] = ["customer", "customers", "client", "clients", "account", "accounts", "acct", "acc", "cif", "borrower", "borrowers", "depositor", "depositors", "holder", "nid", "phone", "mobile", "email"];

/// The fields among `names` whose values look like single customers or accounts.
fn people(names: &BTreeSet<String>, table: &DataFrame, treat: &BTreeMap<String, TreatAs>, rows: usize) -> Vec<String> {
    let says = |c: &str| {
        let words = crate::models::column_name_tokens(c);
        // "Account Type" is a kind of account, not an account
        words.iter().any(|w| PERSON_WORDS.contains(&w.as_str())) && !words.iter().any(|w| matches!(w.as_str(), "type" | "class" | "category" | "group" | "segment" | "status" | "kind" | "sector"))
    };
    names
        .iter()
        .filter(|c| {
            let own = c.rsplit(" \u{b7} ").next().unwrap_or(c);
            let many = || table.column(own).ok().and_then(|s| s.n_unique().ok()).is_some_and(|n| rows >= 40 && n * 2 > rows);
            says(own) || matches!(treat.get(own), Some(TreatAs::Id)) || many()
        })
        .cloned()
        .collect()
}

/// What the author is told about an item that goes in.
fn warn(work: &Work, src: &Source, needs: &Needs, made: &Made, out: &mut Vec<String>) {
    let title = &work.plan.label;
    let shown: BTreeSet<String> = needs.dims.iter().cloned().chain(needs.lookups.iter().map(|m| m.name.clone())).collect();
    let names = people(&shown, &src.rows, &src.treat, src.rows.height());
    if !names.is_empty() {
        out.push(format!("'{title}' puts single customers or accounts in the file: {}.", names.join(", ")));
    }
    match &made.item.way {
        Way::Totals(t) => {
            let Some(rows) = made.tables.get(&t.table).and_then(|d| d.column(crate::merged_rows::ROWS).ok()).and_then(|c| c.i64().ok()) else { return };
            let single = rows.into_iter().flatten().filter(|n| *n == 1).count();
            if names.is_empty() && rows.len() > 1 && single * 2 > rows.len() {
                out.push(format!("Most totals of '{title}' come from one row of your data each, so they show the amounts of single rows. Use fewer levels or filters to avoid it."));
            }
        }
        Way::Answers(a) => {
            let rows = a.list.iter().any(|(_, d)| matches!(d, ItemData::Chart(c) if !c.points.is_empty() || !c.boxes.is_empty())) || matches!(&work.plan.source, ItemSource::Extended { chart, .. } if needs.why_not.is_some() && chart.design.is_none());
            if rows {
                out.push(format!("'{title}' draws the rows of your data themselves, not totals."));
            }
        }
    }
}

/// The rows of a table with the columns its items use.
fn read(base: &TabSource, steps: &[TransformStep], columns: &BTreeSet<String>, whole: bool, temp_dir: &Path) -> Result<DataFrame> {
    let mut lf = crate::engine::compile_tab_lazy(base, steps, temp_dir)?;
    let schema = lf.collect_schema().context("The columns of a table could not be read")?;
    let pick: Vec<Expr> = schema.iter_names().filter(|c| whole || columns.contains(c.as_str())).map(|c| col(c.clone())).collect();
    lf.select(pick).collect().context("The rows of a table could not be read")
}

/// The page as the file shows it: the filters left out are gone, and nothing is clicked or gone down.
fn page_for_reader(page: &DashPage, filters: &BTreeSet<String>) -> DashPage {
    let mut p = page.clone();
    for i in (0..p.filters.len()).rev() {
        if !filters.contains(&key(&p.id, &p.filters[i].id)) {
            p.remove_filter(i);
        }
    }
    p.state.cross = None;
    p.state.drill.clear();
    let ids: BTreeSet<String> = p.filters.iter().map(|f| f.id.clone()).collect();
    for v in &mut p.views {
        v.picks.retain(|x| ids.contains(&x.0));
        v.latest.retain(|x| ids.contains(x));
        v.cross = None;
    }
    for i in &mut p.items {
        match &mut i.kind {
            DashItemKind::Image(s) => s.file.clear(),
            DashItemKind::TableChart(t) => {
                super::held::scrub_chart(&mut t.chart);
                t.chart.filters.clear();
            }
            DashItemKind::Chart(_) | DashItemKind::Pivot(_) | DashItemKind::Kpi(_) | DashItemKind::Text(_) | DashItemKind::Extended(_) | DashItemKind::Slicer(_) => {}
        }
    }
    p
}

/// Whether a filter can be the reader's. A range of amounts can't: it would need every single amount in the file. It stays as it is set.
pub fn can_carry(f: &PageFilter) -> bool {
    f.kind != SlicerKind::NumberRange
}

fn carried(pages: &[DashPage], chosen: &BTreeSet<String>) -> BTreeSet<String> {
    pages.iter().flat_map(|p| p.filters.iter().filter(|f| can_carry(f)).map(|f| key(&p.id, &f.id))).filter(|k| chosen.contains(k)).collect()
}

/// The contents of the file. Runs on the worker, inside the project's model.
pub fn build(plan: &Plan, ctx: &JobCtx) -> Result<Built> {
    if plan.pages.is_empty() {
        bail!("Choose at least one page.");
    }
    let filters = carried(&plan.pages, &plan.filters);
    let mut values: BTreeMap<String, FilterValues> = BTreeMap::new();
    let mut items: BTreeMap<String, std::result::Result<SavedItem, String>> = BTreeMap::new();
    let (mut warnings, mut limits) = (Vec::new(), Vec::new());
    let mut works: Vec<Work> = Vec::new();
    for page in &plan.pages {
        let on_page: Vec<(&String, &ItemPlan)> = page.items.iter().filter_map(|i| plan.items.get(&key(&page.id, &i.id)).and_then(|p| p.as_ref().ok()).map(|p| (&i.id, p))).collect();
        for item in &page.items {
            let k = key(&page.id, &item.id);
            let p = match plan.items.get(&k) {
                Some(Ok(p)) if Look::of(&p.source).is_some() => p,
                Some(Err(e)) => {
                    items.insert(k, Err(e.clone()));
                    continue;
                }
                _ => continue,
            };
            let reached = |f: &PageFilter| dashboard::filter_applies(f, p.data_tab.as_deref());
            let carried = |f: &PageFilter| filters.contains(&key(&page.id, &f.id));
            let mut axes: Vec<Axis> = page.filters.iter().filter(|f| reached(f) && carried(f)).map(|f| Axis { filter: f.clone(), values: Vec::new(), is_click: false }).collect();
            if !item.immune {
                for f in on_page.iter().filter(|o| *o.0 != item.id).flat_map(|o| click_fields(o.1)).filter(|f| reached(f)) {
                    if !axes.iter().any(|a| a.is_click && a.filter.field == f.field) {
                        axes.push(Axis { filter: f, values: Vec::new(), is_click: true });
                    }
                }
            }
            let picks = |want: bool| -> Picks { page.active_picks().into_iter().filter(|(_, f, _)| reached(f) && carried(f) == want).map(|(_, f, v)| (f.clone(), v.clone())).collect() };
            works.push(Work { key: k, plan: p, axes, settled: picks(false), now: picks(true) });
        }
    }

    // items of the same table are made together, so that it is read once
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    for (i, w) in works.iter().enumerate() {
        let Some((base, steps)) = parts(&w.plan.source) else { continue };
        // a chart leaves the total rows of an earlier pivot step out, a pivot has them in its table
        let id = format!("{}|{base:?}|{steps:?}|{:?}", matches!(w.plan.source, ItemSource::Pivot { .. }), w.plan.data_tab);
        match groups.iter_mut().find(|g| g.0 == id) {
            Some(g) => g.1.push(i),
            None => groups.push((id, vec![i])),
        }
    }
    let mut all_tables: BTreeMap<String, DataFrame> = BTreeMap::new();
    let mut done = 0;
    for (_, members) in groups {
        let first = works[members[0]].plan;
        let Some((base, steps)) = parts(&first.source) else { continue };
        let (base, steps) = (base.clone(), steps.to_vec());
        let data_tab = first.data_tab.clone().unwrap_or_default();
        ctx.set_progress(format!("Reading '{}'\u{2026}", first.table_title), None);
        ctx.check()?;
        let mut lf = crate::engine::compile_tab_lazy(&base, &steps, &plan.temp_dir)?;
        let schema = (*lf.collect_schema().context("The columns of a table could not be read")?).clone();
        let roles = Roles::of_source(&base);
        let table = Table::new(&schema, &roles, &data_tab);
        let needs: Vec<Needs> = members
            .iter()
            .map(|i| {
                let w = &works[*i];
                let mut s = with_settled(&w.plan.source, &w.settled);
                let mut picks: Vec<PageFilter> = w.axes.iter().map(|a| a.filter.clone()).collect();
                picks.extend(w.settled.iter().map(|p| p.0.clone()));
                Needs::of(&table, &mut s, &picks)
            })
            .collect();
        let columns: BTreeSet<String> = needs.iter().flat_map(|n| n.columns(&table)).collect();
        let mut rows = read(&base, &steps, &columns, needs.iter().any(|n| n.whole), &plan.temp_dir)?;
        if !matches!(first.source, ItemSource::Pivot { .. }) {
            rows = crate::pivot_table::without_total_rows(rows.lazy(), &steps).collect()?;
        }
        let src = Source { treat: treat_of(&rows.schema(), &roles), rows };
        let schema = src.rows.schema();
        let table = Table::new(&schema, &roles, &data_tab);
        for (n, i) in members.iter().enumerate() {
            ctx.set_progress(format!("Adding up '{}'\u{2026}", works[*i].plan.label), Some(done as f32 / works.len().max(1) as f32));
            ctx.check()?;
            done += 1;
            let mut axes = std::mem::take(&mut works[*i].axes);
            for a in &mut axes {
                let list = field_values(&src, &a.filter)?;
                let page = works[*i].key.split('/').next().unwrap_or_default().to_string();
                if !a.is_click {
                    values.entry(key(&page, &a.filter.id)).or_insert(FilterValues { values: list.0.clone(), truncated: list.1 });
                }
                a.values = list.0;
            }
            works[*i].axes = axes;
            let w = &works[*i];
            let own = with_settled(&w.plan.source, &w.settled);
            let no_clicks: Vec<Axis> = w.axes.iter().filter(|a| !a.is_click).cloned().collect();
            let mut made = by_totals(w, &src, &table, &own, &w.axes, ctx);
            if made.is_err() && no_clicks.len() < w.axes.len() {
                ctx.check()?;
                made = by_totals(w, &src, &table, &own, &no_clicks, ctx);
                if made.is_ok() {
                    limits.push(format!("'{}': a click on another card doesn't filter it.", w.plan.label));
                }
            }
            let made = match made {
                Ok(m) => Ok(m),
                Err(why) => {
                    ctx.check()?;
                    log_why(&w.plan.label, &why);
                    by_answers(w, &src, ctx).map_err(|e| (why, e))
                }
            };
            ctx.check()?;
            match made {
                Ok(m) => {
                    warn(w, &src, &needs[n], &m, &mut warnings);
                    if let Way::Answers(a) = &m.item.way {
                        if w.axes.iter().any(|a| a.filter.kind.is_range()) {
                            limits.push(format!("'{}': works with the dates as they are set now, or with no dates set, not with other dates.", w.plan.label));
                        }
                        if a.one_pick {
                            limits.push(format!("'{}': only one filter value or click at a time.", w.plan.label));
                        } else if w.axes.iter().any(|a| a.filter.multi) {
                            limits.push(format!("'{}': one value of each filter at a time, not several ticks.", w.plan.label));
                        }
                    }
                    all_tables.extend(m.tables);
                    items.insert(w.key.clone(), Ok(m.item));
                }
                Err((_, e)) => {
                    let why = format!("{e:#}");
                    let why = why.trim_end_matches('.');
                    limits.push(format!("'{}' is not in the file: {why}.", w.plan.label));
                    items.insert(w.key.clone(), Err(format!("This card is not in the file. {}.", first_capital(why))));
                }
            }
        }
    }
    let pages: Vec<DashPage> = plan.pages.iter().map(|p| page_for_reader(p, &filters)).collect();
    let used: BTreeSet<&str> = pages.iter().filter_map(|p| p.background.as_ref()).map(|b| b.blake3.as_str()).collect();
    let dashboard = Dashboard { templates: plan.dashboard.templates.iter().filter(|t| used.contains(t.blake3.as_str())).cloned().collect(), template_library: plan.dashboard.template_library.iter().filter(|t| used.contains(t.blake3.as_str())).cloned().collect(), pages, ..plan.dashboard.clone() };
    let manifest = Manifest { format: FORMAT, app: format!("{} {}", crate::edition::APP_NAME, crate::edition::APP_VERSION), title: plan.title.clone(), saved_at: chrono::Local::now().format("%-d %b %Y %H:%M").to_string(), exports: plan.exports, shown: plan.shown.clone(), dashboard, items, filters: values, tables: Vec::new() };
    ctx.set_progress("Packing the totals\u{2026}", None);
    let bytes = Pack { manifest, tables: all_tables }.to_bytes()?;
    warnings.sort();
    warnings.dedup();
    Ok(Built { bytes: Arc::new(bytes), warnings, limits })
}

fn field_values(src: &Source, f: &PageFilter) -> Result<(Vec<String>, bool)> {
    tables::with(Arc::new(BTreeMap::from([(ROWS.to_string(), src.rows.clone())])), || dashboard::field_values(&tables::source(ROWS, &src.treat), &[], f, &std::env::temp_dir()))
}

fn first_capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Why an item could not be kept as totals: for the tests and the log, as the item is still right.
fn log_why(title: &str, why: &anyhow::Error) {
    if std::env::var_os("MP_VIEWER_FILE_LOG").is_some() {
        eprintln!("viewer file: '{title}' keeps ready answers: {why:#}");
    }
}
