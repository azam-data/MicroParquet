//! v6 G3c: the Dashboard page's commands. The dashboard is written as four families of lines, in this order:
//!  - `Dashboard.Settings(title, default_kpi_unit)`: the dashboard itself (a line only when the project has a dashboard);
//!  - `Dashboard.AddTemplate/EditTemplate/DeleteTemplate`: the designs in its library (name and hash; the pictures stay in the project);
//!  - `Dashboard.AddPage/EditPage/DeletePage`: its pages (layout, filters, background, slots, saved views and the rest of the
//!    page's saved settings, each an argument under its saved name);
//!  - `Dashboard.AddCard/EditCard/DeleteCard`: the cards that are not KPI cards (chart, pivot, text, chart of a table, extended
//!    chart, picture) with their columns and height (`span`), place (`rect`), unit, slot and `immune`.
//! KPI cards are the KPIs page's (`Kpi.*`). A picture card (v6 G3f) is written by the location of its file; Apply reads the file
//! only when the card is new or its location changed, so an unchanged card keeps its picture. What a reader picked on a page
//! (`state`) is not a setting and is never written or changed.
//!
//! Like the other pages: `write_state`, `diff` and `apply` (`apply(before, diff(before, after)) == after`), and `build`, which
//! makes the saved `Dashboard` match a state (the app calls it; the tests call it too).

use super::guide::{ArgGuide, CommandGuide};
use super::pages::{self, Names};
use super::record_page::{self as rp, full, Entry, Kind, ListState};
use super::syntax::{self, Call};
use crate::dashboard::{DashItem, DashItemKind, DashPage, Dashboard, PageLayout, TemplateRef, NEW_ITEM_H, NEW_ITEM_W};
use serde_json::{json, Map, Value};

pub const SETTINGS: &str = "Dashboard.Settings";

fn defaults_of_page() -> Map<String, Value> {
    let mut m = match serde_json::to_value(DashPage::default()) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for (k, v) in [("background", Value::Null), ("page_h", Value::Null), ("slots", json!([])), ("allow_overlap", json!(false)), ("grid_per_row", Value::Null), ("grid_rows", Value::Null), ("views", json!([]))] {
        m.entry(k).or_insert(v);
    }
    for k in ["id", "title", "items", "state"] {
        m.remove(k);
    }
    m
}

fn defaults_of_template() -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("blake3".into(), Value::String(String::new()));
    m
}

fn defaults_of_card() -> Map<String, Value> {
    let mut m = Map::new();
    for (k, v) in [("kind", json!("Chart")), ("content", json!("")), ("span", Value::Null), ("immune", json!(false)), ("unit", Value::Null), ("slot", Value::Null), ("rect", Value::Null)] {
        m.insert(k.into(), v);
    }
    m
}

pub static TEMPLATE_KIND: Kind = Kind {
    page: "Dashboard",
    add: "Dashboard.AddTemplate",
    edit: "Dashboard.EditTemplate",
    delete: "Dashboard.DeleteTemplate",
    name_arg: "name",
    group_arg: "",
    group_about: "",
    group_is_table: false,
    skip: &["name"],
    key_paths: &[],
    defaults: defaults_of_template,
    upsert: false,
    noun: "a design in the dashboard's library",
    notes: &[("blake3", "text", "The fingerprint of the design's picture, as the project saves it.")],
    example_add: r#"Dashboard.AddTemplate("Board pack", blake3 = "9f2c")"#,
    example_edit: r#"Dashboard.EditTemplate("Board pack", blake3 = "9f2d")"#,
    example_delete: r#"Dashboard.DeleteTemplate("Board pack")"#,
    errors: &["There is already a design by that name (Add), or none (Edit, Delete)."],
};

pub static PAGE_KIND: Kind = Kind {
    page: "Dashboard",
    add: "Dashboard.AddPage",
    edit: "Dashboard.EditPage",
    delete: "Dashboard.DeletePage",
    name_arg: "title",
    group_arg: "",
    group_about: "",
    group_is_table: false,
    skip: &["id", "title", "items", "state"],
    key_paths: &[&["filters", "*", "tab"]],
    defaults: defaults_of_page,
    upsert: false,
    noun: "a dashboard page",
    notes: &[
        ("layout", "\"Columns\", \"Free\" or {Grid = {per_row = 2}}", "How the cards are laid out: the 12-column grid, free places, or a grid of 1 to 4 per row."),
        ("filters", "list of records {id, label, tab, field, model, multi, kind}", "The page's slicers (at most 8); tab is the table's tab name; kind is \"Values\", \"NumberRange\" or \"DateRange\"."),
        ("background", "record {name, blake3} or none", "The design behind the page (one of the dashboard's library)."),
        ("slots", "list of records {name, kind, rect}", "The empty places of the page's design."),
        ("views", "list of records", "The page's saved views (named filter picks)."),
    ],
    example_add: r#"Dashboard.AddPage("Page 1", layout = "Columns")"#,
    example_edit: r#"Dashboard.EditPage("Page 1", layout = "Free")"#,
    example_delete: r#"Dashboard.DeletePage("Page 1")"#,
    errors: &["There is already a page by that title (Add), or none (Edit, Delete).", "A page that still has KPI cards cannot be deleted: delete them first (Kpi.Delete).", "A filter's table is not open."],
};

pub static CARD_KIND: Kind = Kind {
    page: "Dashboard",
    add: "Dashboard.AddCard",
    edit: "Dashboard.EditCard",
    delete: "Dashboard.DeleteCard",
    name_arg: "title",
    group_arg: "page",
    group_about: "The dashboard page the card is on (its title).",
    group_is_table: false,
    skip: &[],
    key_paths: &[&["content"], &["content", "tab"]],
    defaults: defaults_of_card,
    upsert: false,
    noun: "a dashboard card (not a KPI card)",
    notes: &[
        ("kind", "\"Chart\", \"Pivot\", \"Text\", \"TableChart\", \"Extended\", \"Slicer\" or \"Picture\"", "Chart: a chart tab; Pivot: a pivot tab; Text: a text box; TableChart: a chart drawn from a table; Extended: an extended chart form; Slicer: one of the page's filters as a card; Picture: a PNG or JPEG file."),
        ("content", "tab name, file location, or a record", "Chart and Pivot: the tab's name. Picture: {file}, the file's location (a backslash written twice). Text: {text, size, bold, align}. TableChart: {tab, chart}. Extended: the saved chart, tab is a tab name. Slicer: {filter, look}, the id of one of the page's filters and \"List\", \"Dropdown\" or \"Buttons\"."),
        ("span", "record {cols, height} or none", "Columns (3 to 12) and height of the card on a 12-column page; none: the card kind's own size."),
        ("immune", "true or false", "A click on another card does not filter this one."),
        ("unit", "\"Crore\", \"Lakh\", \"Million\", \"Billion\", \"Thousand\", \"Absolute\" or none", "The unit a pivot card shows money in; none: the app's unit."),
        ("slot", "text or none", "The empty place of the page's design the card fills."),
        ("rect", "record {x, y, w, h} or none", "The card's place on a Free page, in page units."),
    ],
    example_add: r#"Dashboard.AddCard("Branch balances", "Page 1", kind = "Chart", content = "Balance by branch", span = {cols = 6, height = 250})"#,
    example_edit: r#"Dashboard.EditCard("Branch balances", "Page 1", kind = "Chart", content = "Balance by branch", immune = true)"#,
    example_delete: r#"Dashboard.DeleteCard("Branch balances")"#,
    errors: &["The dashboard has no page by that title.", "The tab is not open, or two tabs have its name.", "There is already a card by that title (Add), or none (Edit, Delete).", "A picture's file is missing, too big, or not a PNG or JPEG."],
};

/// The dashboard as the commands read and write it. `settings` is `None` when the project has no dashboard.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DashboardState {
    pub settings: Option<Map<String, Value>>,
    pub templates: ListState,
    pub pages: ListState,
    pub cards: ListState,
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn settings_defaults() -> Map<String, Value> {
    let mut m = match serde_json::to_value(Dashboard::default()) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    m.retain(|k, _| k == "title" || k == "default_kpi_unit");
    m
}

/// The guide entry of `Dashboard.Settings`, built from the saved defaults.
fn settings_guide() -> CommandGuide {
    let d = settings_defaults();
    let arg = |name: &'static str, kind: &'static str, about: &'static str| ArgGuide { name, kind, default: Some(leak(syntax::write_value(&d[name]))), about };
    let args = vec![
        arg("title", "text", "The dashboard's title."),
        arg("default_kpi_unit", "\"Auto\", \"Crore\", \"Lakh\", \"Million\", \"Absolute\", \"Percent\", \"Thousand\", \"Billion\", \"Pp\" or \"AsIs\"", "The unit a KPI card shows money in when the card says Auto."),
    ];
    CommandGuide {
        name: SETTINGS,
        kind: "Dashboard",
        fixed: &[],
        by_place: 1,
        args: Box::leak(args.into_boxed_slice()),
        about: "Sets the dashboard's own settings. The line stands for \"the project has a dashboard\"; the first page and KPI cards are made when there are none.",
        example: r#"Dashboard.Settings("Board dashboard", default_kpi_unit = "Crore")"#,
        errors: &["The unit is not one the app knows."],
    }
}

/// The Dashboard page's guide entries: Settings, then the templates', pages' and cards' Add, Edit and Delete.
pub fn guides() -> Vec<CommandGuide> {
    let mut v = vec![settings_guide()];
    for k in [&TEMPLATE_KIND, &PAGE_KIND, &CARD_KIND] {
        v.extend(rp::guides(k));
    }
    v
}

// ------------------------------------------------------------------------------------------------ cards <-> items

/// What a card of this kind is called when it has no title of its own: a chart or pivot card, its tab's name; the others, "Text 1",
/// "Chart 2" and so on, counted over the whole dashboard.
fn auto_names(d: &Dashboard, names: &Names, lenient: bool) -> anyhow::Result<Vec<Vec<Option<String>>>> {
    let tab = |k: &str| if lenient { Ok(names.name(k).unwrap_or_else(|_| k.to_string())) } else { names.name(k) };
    let (mut texts, mut charts, mut extended, mut pictures, mut slicers) = (0, 0, 0, 0, 0);
    let mut out = Vec::new();
    for p in &d.pages {
        let mut row = Vec::new();
        for it in &p.items {
            row.push(match &it.kind {
                DashItemKind::Chart(k) | DashItemKind::Pivot(k) => Some(tab(k)?),
                DashItemKind::Text(_) => {
                    texts += 1;
                    Some(format!("Text {texts}"))
                }
                DashItemKind::TableChart(_) => {
                    charts += 1;
                    Some(format!("Chart {charts}"))
                }
                DashItemKind::Extended(_) => {
                    extended += 1;
                    Some(format!("Extended chart {extended}"))
                }
                DashItemKind::Image(_) => {
                    pictures += 1;
                    Some(format!("Picture {pictures}"))
                }
                DashItemKind::Slicer(_) => {
                    slicers += 1;
                    Some(format!("Slicer {slicers}"))
                }
                DashItemKind::Kpi(_) => None,
            });
        }
        out.push(row);
    }
    Ok(out)
}

/// True for a card the Dashboard commands carry (every card but a KPI card).
pub fn is_card(k: &DashItemKind) -> bool {
    !matches!(k, DashItemKind::Kpi(_))
}

fn card_rec(it: &DashItem) -> anyhow::Result<Map<String, Value>> {
    let (kind, content) = match &it.kind {
        DashItemKind::Chart(k) => ("Chart", Value::String(k.clone())),
        DashItemKind::Pivot(k) => ("Pivot", Value::String(k.clone())),
        DashItemKind::Text(t) => ("Text", serde_json::to_value(t)?),
        DashItemKind::TableChart(t) => ("TableChart", serde_json::to_value(t)?),
        DashItemKind::Extended(c) => ("Extended", serde_json::to_value(c)?),
        DashItemKind::Slicer(s) => ("Slicer", serde_json::to_value(s)?),
        DashItemKind::Image(p) => ("Picture", json!({ "file": p.file })),
        DashItemKind::Kpi(_) => anyhow::bail!("A KPI card is not a Dashboard card."),
    };
    let mut m = defaults_of_card();
    m.insert("kind".into(), json!(kind));
    m.insert("content".into(), content);
    m.insert("span".into(), serde_json::to_value(it.span)?);
    m.insert("immune".into(), json!(it.immune));
    m.insert("unit".into(), serde_json::to_value(it.unit)?);
    m.insert("slot".into(), serde_json::to_value(&it.slot)?);
    m.insert("rect".into(), serde_json::to_value(it.rect)?);
    Ok(m)
}

/// The dashboard as a state. Two pages with one title cannot be written, and nor can two cards with one name.
pub fn state_of(d: Option<&Dashboard>, names: &Names) -> anyhow::Result<DashboardState> {
    let Some(d) = d else { return Ok(DashboardState::default()) };
    let mut s = DashboardState { settings: Some(settings_defaults()), ..Default::default() };
    if let Some(m) = s.settings.as_mut() {
        m.insert("title".into(), Value::String(d.title.clone()));
        m.insert("default_kpi_unit".into(), serde_json::to_value(d.default_kpi_unit)?);
    }
    for t in &d.template_library {
        s.templates.items.push(Entry { name: t.name.clone(), group: String::new(), rec: full(&TEMPLATE_KIND, serde_json::from_value(json!({"blake3": t.blake3}))?) });
    }
    for p in &d.pages {
        let Value::Object(m) = serde_json::to_value(p)? else { continue };
        s.pages.items.push(Entry { name: p.title.clone(), group: String::new(), rec: full(&PAGE_KIND, m) });
    }
    let autos = auto_names(d, names, false)?;
    for (pi, p) in d.pages.iter().enumerate() {
        for (i, it) in p.items.iter().enumerate() {
            let Some(auto) = &autos[pi][i] else { continue };
            let name = it.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| auto.clone());
            s.cards.items.push(Entry { name, group: p.title.clone(), rec: full(&CARD_KIND, card_rec(it)?) });
        }
    }
    rp::check_names(&PAGE_KIND, &s.pages)?;
    rp::check_names(&TEMPLATE_KIND, &s.templates)?;
    rp::check_names(&CARD_KIND, &s.cards)?;
    Ok(s)
}

/// The kind of item a card's settings stand for, or what is wrong with them. A picture comes back with only its file's location:
/// `build` reads the file (or keeps the picture it has).
pub fn card_item_kind(e: &Entry) -> anyhow::Result<DashItemKind> {
    let kind = e.rec.get("kind").and_then(Value::as_str).unwrap_or("");
    let content = e.rec.get("content").cloned().unwrap_or(Value::Null);
    let bad = |er: serde_json::Error| anyhow::anyhow!("The card \"{}\": its content is not a {kind} card's ({er}). The guide lists what each kind takes.", e.name);
    let key = |what: &str| match &content {
        Value::String(s) if !s.is_empty() => Ok(s.clone()),
        _ => Err(anyhow::anyhow!("The card \"{}\": a {what} card's content is the tab's name, in double quotes.", e.name)),
    };
    Ok(match kind {
        "Chart" => DashItemKind::Chart(key("Chart")?),
        "Pivot" => DashItemKind::Pivot(key("Pivot")?),
        "Text" => DashItemKind::Text(serde_json::from_value(content).map_err(bad)?),
        "TableChart" => DashItemKind::TableChart(serde_json::from_value(content).map_err(bad)?),
        "Extended" => DashItemKind::Extended(serde_json::from_value(content).map_err(bad)?),
        "Slicer" => DashItemKind::Slicer(serde_json::from_value(content).map_err(bad)?),
        "Picture" => {
            let file = content.get("file").and_then(Value::as_str).filter(|f| !f.trim().is_empty()).map(str::to_string);
            let file = file.ok_or_else(|| anyhow::anyhow!("The card \"{}\": a Picture card's content is {{file = \"location\"}}, the location of a PNG or JPEG file.", e.name))?;
            DashItemKind::Image(crate::dashboard::ImageSpec { file, ..Default::default() })
        }
        other => anyhow::bail!("The card \"{}\": kind \"{other}\" is not one the app knows. It takes \"Chart\", \"Pivot\", \"Text\", \"TableChart\", \"Extended\", \"Slicer\" or \"Picture\".", e.name),
    })
}

fn from_rec<T: serde::de::DeserializeOwned>(e: &Entry, field: &str) -> anyhow::Result<T> {
    serde_json::from_value(e.rec.get(field).cloned().unwrap_or(Value::Null)).map_err(|er| anyhow::anyhow!("The card \"{}\": {field} is not what the app reads ({er}). The guide lists each setting's values.", e.name))
}

/// The page a page entry stands for (its id, items and the reader's picks are the existing page's).
fn page_of_entry(e: &Entry, old: Option<&DashPage>, new_id: impl FnOnce() -> String) -> anyhow::Result<DashPage> {
    let mut m = e.rec.clone();
    m.insert("title".into(), Value::String(e.name.clone()));
    let mut p: DashPage = serde_json::from_value(Value::Object(m)).map_err(|er| anyhow::anyhow!("The page \"{}\": {er}. The guide lists each setting's values.", e.name))?;
    match old {
        Some(o) => {
            p.id = o.id.clone();
            p.items = o.items.clone();
            p.state = o.state.clone();
        }
        None => p.id = new_id(),
    }
    if let PageLayout::Grid { per_row } = p.layout {
        if !(1..=crate::dashboard::MAX_PER_ROW).contains(&per_row) {
            anyhow::bail!("The page \"{}\": a grid has 1 to {} cards per row.", e.name, crate::dashboard::MAX_PER_ROW);
        }
    }
    if p.filters.len() > crate::dashboard::MAX_PAGE_FILTERS {
        anyhow::bail!("The page \"{}\" has {} filters; a page has at most {}.", e.name, p.filters.len(), crate::dashboard::MAX_PAGE_FILTERS);
    }
    Ok(p)
}

/// Makes the saved dashboard match `want`; `old` is the dashboard now (`None`: none yet). `key` turns a table stand-in into the
/// project key (the app gives the table one); `new_id(prefix, taken)` is the app's own id maker. The first page is made when the
/// state has cards but no page, as the KPIs page does.
pub fn build(old: Option<&Dashboard>, want: &DashboardState, names: &Names, key: &mut dyn FnMut(&str) -> String, new_id: &mut dyn FnMut(&str, &[String]) -> String) -> anyhow::Result<Dashboard> {
    let mut d = old.cloned().unwrap_or_else(|| Dashboard { id: "d1".into(), title: "Dashboard".into(), ..Default::default() });
    if let Some(s) = &want.settings {
        d.title = s.get("title").and_then(Value::as_str).unwrap_or_default().to_string();
        d.default_kpi_unit = serde_json::from_value(s.get("default_kpi_unit").cloned().unwrap_or(Value::Null)).map_err(|e| anyhow::anyhow!("The dashboard's default_kpi_unit is not a unit the app knows ({e}). The guide lists them."))?;
    }
    d.template_library = want.templates.items.iter().map(|e| TemplateRef { name: e.name.clone(), blake3: e.rec.get("blake3").and_then(Value::as_str).unwrap_or_default().to_string() }).collect();
    // pages
    let before = std::mem::take(&mut d.pages);
    let mut taken: Vec<String> = before.iter().map(|p| p.id.clone()).collect();
    let mut pages = Vec::new();
    for e in &want.pages.items {
        let mut e = e.clone();
        let mut rec = Value::Object(std::mem::take(&mut e.rec));
        let mut f = |k: &str| -> anyhow::Result<String> { Ok(key(k)) };
        for p in PAGE_KIND.key_paths {
            rp::walk_path(&mut rec, p, &mut f)?;
        }
        if let Value::Object(m) = rec {
            e.rec = m;
        }
        let old_page = before.iter().find(|p| p.title == e.name);
        let page = page_of_entry(&e, old_page, || {
            let id = new_id("p", &taken);
            taken.push(id.clone());
            id
        })?;
        pages.push(page);
    }
    for p in &before {
        if !pages.iter().any(|q| q.title == p.title) {
            if p.items.iter().any(|i| !is_card(&i.kind)) {
                anyhow::bail!("The page \"{}\" has KPI cards on it, so it cannot be deleted here. Delete them first (Kpi.Delete).", p.title);
            }
        }
    }
    if pages.is_empty() && !want.cards.items.is_empty() {
        anyhow::bail!("The dashboard has no page for its cards. Add one with Dashboard.AddPage first.");
    }
    d.pages = pages;
    // cards: an existing card (found by its name) keeps its id; the cards of a page fill the places its old cards had, in order
    let old_items: Vec<(String, DashItem)> = {
        let autos = auto_names(&Dashboard { pages: before.clone(), ..Default::default() }, names, false)?;
        before.iter().enumerate().flat_map(|(pi, p)| { let autos = &autos; p.items.iter().enumerate().filter_map(move |(i, it)| autos[pi][i].clone().map(|a| (it.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or(a), it.clone()))) }).collect()
    };
    let mut ids: Vec<String> = d.pages.iter().chain(before.iter()).flat_map(|p| p.items.iter().map(|i| i.id.clone())).collect();
    for e in &want.cards.items {
        if !d.pages.iter().any(|p| p.title == e.group) {
            anyhow::bail!("The card \"{}\": the dashboard has no page called \"{}\". Its pages are {}.", e.name, e.group, d.pages.iter().map(|p| format!("\"{}\"", p.title)).collect::<Vec<_>>().join(", "));
        }
    }
    for pi in 0..d.pages.len() {
        let title = d.pages[pi].title.clone();
        let mut queue: std::collections::VecDeque<&Entry> = want.cards.items.iter().filter(|e| e.group == title).collect();
        let keep: Vec<DashItem> = std::mem::take(&mut d.pages[pi].items);
        let mut out = Vec::new();
        let mut build_item = |e: &Entry, d_page: &DashPage, ids: &mut Vec<String>| -> anyhow::Result<DashItem> {
            let mut rec = Value::Object(e.rec.clone());
            let mut f = |k: &str| -> anyhow::Result<String> { Ok(key(k)) };
            for p in CARD_KIND.key_paths {
                rp::walk_path(&mut rec, p, &mut f)?;
            }
            let Value::Object(m) = rec else { anyhow::bail!("unreachable") };
            let e2 = Entry { name: e.name.clone(), group: e.group.clone(), rec: m };
            let old_it = old_items.iter().find(|(n, _)| *n == e.name).map(|(_, i)| i.clone());
            let kind = match card_item_kind(&e2)? {
                DashItemKind::Image(want) => DashItemKind::Image(picture(&e.name, &want.file, old_it.as_ref())?),
                k => k,
            };
            let id = match &old_it {
                Some(i) => i.id.clone(),
                None => {
                    let id = new_id("i", ids);
                    ids.push(id.clone());
                    id
                }
            };
            let mut rect: Option<crate::dashboard::DashRect> = from_rec(&e2, "rect")?;
            if rect.is_none() && d_page.layout == PageLayout::Free {
                rect = old_it.as_ref().and_then(|i| i.rect).or_else(|| d_page.first_free_spot(NEW_ITEM_W, NEW_ITEM_H).ok());
            }
            Ok(DashItem { id, kind, rect, title_override: Some(e.name.clone()), slot: from_rec(&e2, "slot")?, unit: from_rec(&e2, "unit")?, span: from_rec(&e2, "span")?, immune: from_rec(&e2, "immune")? })
        };
        let page_copy = d.pages[pi].clone();
        for it in keep {
            if !is_card(&it.kind) {
                out.push(it);
            } else if let Some(e) = queue.pop_front() {
                out.push(build_item(e, &page_copy, &mut ids)?);
            }
        }
        for e in queue {
            out.push(build_item(e, &page_copy, &mut ids)?);
        }
        d.pages[pi].items = out;
    }
    tidy_overrides(&mut d, names, key)?;
    Ok(d)
}

/// The picture of a Picture card: the one it has while its file's location is unchanged, else read from the file.
fn picture(card: &str, file: &str, old: Option<&DashItem>) -> anyhow::Result<crate::dashboard::ImageSpec> {
    if let Some(DashItem { kind: DashItemKind::Image(p), .. }) = old {
        if p.file == file {
            return Ok(p.clone());
        }
    }
    crate::dashboard::ImageSpec::from_file(std::path::Path::new(file)).map_err(|e| anyhow::anyhow!("The card \"{card}\": {e:#}"))
}

/// A card whose title is what it would show anyway has no title of its own saved.
fn tidy_overrides(d: &mut Dashboard, names: &Names, _key: &mut dyn FnMut(&str) -> String) -> anyhow::Result<()> {
    let autos = auto_names(d, names, true)?;
    for (pi, p) in d.pages.iter_mut().enumerate() {
        for (i, it) in p.items.iter_mut().enumerate() {
            if let Some(Some(a)) = autos[pi].get(i) {
                if it.title_override.as_deref() == Some(a.as_str()) {
                    it.title_override = None;
                }
            }
        }
    }
    Ok(())
}

// ------------------------------------------------------------------------------------------------ write, diff, apply

fn find(name: &str) -> anyhow::Result<&'static CommandGuide> {
    super::guide_pages::page_command(name).ok_or_else(|| anyhow::anyhow!("The guide has no command {name}."))
}

fn settings_line(s: &Map<String, Value>) -> anyhow::Result<String> {
    Ok(pages::write_call(find(SETTINGS)?, s))
}

/// The whole state as commands, one per line.
pub fn write_state(s: &DashboardState, names: &Names) -> anyhow::Result<String> {
    let mut out = String::new();
    if let Some(m) = &s.settings {
        out.push_str(&settings_line(m)?);
        out.push('\n');
    }
    for (k, l) in [(&TEMPLATE_KIND, &s.templates), (&PAGE_KIND, &s.pages), (&CARD_KIND, &s.cards)] {
        out.push_str(&rp::write_state(k, l, names)?);
    }
    Ok(out)
}

/// The commands that turn `before` into `after`.
pub fn diff(before: &DashboardState, after: &DashboardState, names: &Names) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    if before.settings != after.settings {
        if let Some(m) = &after.settings {
            out.push(settings_line(m)?);
        }
    }
    for (k, b, a) in [(&TEMPLATE_KIND, &before.templates, &after.templates), (&PAGE_KIND, &before.pages, &after.pages), (&CARD_KIND, &before.cards, &after.cards)] {
        out.extend(rp::diff(k, b, a, names)?);
    }
    Ok(out)
}

/// Runs one Dashboard command on `s`.
pub fn apply(s: &mut DashboardState, call: &Call, names: &Names) -> anyhow::Result<()> {
    if call.command == SETTINGS {
        let f = pages::read_args(call, find(SETTINGS)?)?;
        s.settings = Some(f);
        return Ok(());
    }
    for (k, l) in [(&TEMPLATE_KIND, &mut s.templates), (&PAGE_KIND, &mut s.pages), (&CARD_KIND, &mut s.cards)] {
        if [k.add, k.edit, k.delete].contains(&call.command.as_str()) {
            return rp::apply(k, l, call, names);
        }
    }
    anyhow::bail!("Line {}: there is no command {}. The guide lists every command.", call.line, call.command)
}

/// Reads the page's state from its commands, starting from none.
pub fn read_state(calls: &[Call], names: &Names) -> anyhow::Result<DashboardState> {
    let mut s = DashboardState::default();
    for c in calls {
        apply(&mut s, c, names)?;
    }
    Ok(s)
}
