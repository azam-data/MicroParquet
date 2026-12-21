//! v6 G3a: the Model page's commands: links, the as-of date and the calendar's fiscal year and week start (the state the
//! Model page changes and Undo keeps). See `pages.rs` for the shape every page follows.

use super::guide_pages::{self as gp, page_command};
use super::pages::{self, list_diff, ListOp, Names};
use super::syntax::Call;
use crate::dates::{CalendarSettings, Weekday, MONTHS_LONG};
use crate::measures::{ColumnKind, ColumnTag};
use crate::model::{AsOf, KeyPair, Link, PlanLink};
use serde_json::{json, Map, Value};

/// The Model page's state: its links, the as-of date, and the calendar's settings (`None`: the project has no calendar).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ModelState {
    pub links: Vec<Link>,
    pub as_of: AsOf,
    pub calendar: Option<CalendarSettings>,
    /// v6 G3b: the budget and target tables linked to a data table.
    pub plans: Vec<PlanLink>,
    /// v6 G3b: the columns tagged Balance, Flow or YTD balance, sorted by table and column.
    pub column_kinds: Vec<ColumnKind>,
}

/// The column tags in the order the state keeps them (by table key, then column).
pub fn sorted_kinds(mut k: Vec<ColumnKind>) -> Vec<ColumnKind> {
    k.sort_by(|a, b| (&a.tab, &a.column).cmp(&(&b.tab, &b.column)));
    k
}

fn tag_word(t: ColumnTag) -> &'static str {
    match t {
        ColumnTag::Balance => "Balance",
        ColumnTag::Flow => "Flow",
        ColumnTag::YtdBalance => "YtdBalance",
    }
}

/// The word for the latest date in `Model.AsOf`.
pub const LATEST: &str = "latest";

fn guide(name: &str) -> anyhow::Result<&'static super::guide::CommandGuide> {
    page_command(name).ok_or_else(|| anyhow::anyhow!("The guide has no command {name}."))
}

fn link_fields(l: &Link, names: &Names) -> anyhow::Result<Map<String, Value>> {
    let mut m = Map::new();
    m.insert("data_tab".into(), Value::String(names.name(&l.data_tab)?));
    m.insert("lookup_tab".into(), Value::String(names.name(&l.lookup_tab)?));
    m.insert("keys".into(), Value::Array(l.keys.iter().map(|k| json!({"data": k.data, "lookup": k.lookup})).collect()));
    m.insert("unmatched_value".into(), l.unmatched_value.clone().map_or(Value::Null, Value::String));
    Ok(m)
}

fn write_link(cmd: &str, l: &Link, names: &Names, at: Option<usize>) -> anyhow::Result<String> {
    let mut m = link_fields(l, names)?;
    if cmd == gp::MODEL_REMOVE_LINK {
        m.retain(|k, _| k == "data_tab" || k == "lookup_tab");
    }
    if cmd == gp::MODEL_LINK {
        m.insert("at".into(), at.map_or(Value::Null, |i| json!(i + 1)));
    }
    Ok(pages::write_call(guide(cmd)?, &m))
}

fn write_plan(cmd: &str, p: &PlanLink, names: &Names, at: Option<usize>) -> anyhow::Result<String> {
    let mut m = Map::new();
    m.insert("data_tab".into(), Value::String(names.name(&p.data_tab)?));
    m.insert("plan_tab".into(), Value::String(names.name(&p.plan_tab)?));
    if cmd != gp::MODEL_REMOVE_PLAN {
        m.insert("month_column".into(), Value::String(p.month_column.clone()));
        m.insert("keys".into(), Value::Array(p.keys.iter().map(|k| json!({"data": k.data, "lookup": k.lookup})).collect()));
    }
    if cmd == gp::MODEL_PLAN {
        m.insert("at".into(), at.map_or(Value::Null, |i| json!(i + 1)));
    }
    Ok(pages::write_call(guide(cmd)?, &m))
}

fn write_kind(k: &ColumnKind, tag: Option<ColumnTag>, names: &Names) -> anyhow::Result<String> {
    let mut m = Map::new();
    m.insert("table".into(), Value::String(names.name(&k.tab)?));
    m.insert("column".into(), Value::String(k.column.clone()));
    m.insert("kind".into(), tag.map_or(Value::Null, |t| Value::String(tag_word(t).to_string())));
    Ok(pages::write_call(guide(gp::MODEL_COLUMN_KIND)?, &m))
}

fn write_as_of(a: &AsOf) -> anyhow::Result<String> {
    let date = match a {
        AsOf::Latest => LATEST.to_string(),
        AsOf::Date(t) => crate::model_calendar::parse_date(t)?.format("%d/%m/%Y").to_string(),
    };
    let mut m = Map::new();
    m.insert("date".into(), Value::String(date));
    Ok(pages::write_call(guide(gp::MODEL_AS_OF)?, &m))
}

fn write_calendar(s: &CalendarSettings) -> anyhow::Result<String> {
    let mut m = Map::new();
    m.insert("year_starts".into(), Value::String(MONTHS_LONG.get(s.fy_start_month as usize - 1).copied().unwrap_or("").to_string()));
    m.insert("week_starts".into(), Value::String(s.week_start.long().to_string()));
    Ok(pages::write_call(guide(gp::MODEL_CALENDAR)?, &m))
}

/// The whole state as commands, one per line: every link, the as-of date, and the calendar when there is one.
pub fn write_state(s: &ModelState, names: &Names) -> anyhow::Result<String> {
    let mut lines = Vec::new();
    for l in &s.links {
        lines.push(write_link(gp::MODEL_LINK, l, names, None)?);
    }
    for p in &s.plans {
        lines.push(write_plan(gp::MODEL_PLAN, p, names, None)?);
    }
    lines.push(write_as_of(&s.as_of)?);
    if let Some(c) = &s.calendar {
        lines.push(write_calendar(c)?);
    }
    for k in &s.column_kinds {
        lines.push(write_kind(k, Some(k.kind), names)?);
    }
    Ok(lines.iter().map(|l| format!("{l}\n")).collect())
}

/// The commands that turn `before` into `after`. Turning the calendar on or off is not a command (it builds a table).
pub fn diff(before: &ModelState, after: &ModelState, names: &Names) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    for op in list_diff(&before.links, &after.links, |l| (l.data_tab.clone(), l.lookup_tab.clone())) {
        match op {
            ListOp::Remove(l) => out.push(write_link(gp::MODEL_REMOVE_LINK, l, names, None)?),
            ListOp::Edit { old, new } if (&old.data_tab, &old.lookup_tab) == (&new.data_tab, &new.lookup_tab) => out.push(write_link(gp::MODEL_EDIT_LINK, new, names, None)?),
            ListOp::Edit { old, new } => {
                // a link moved to other tables in its place: removed, and added at the same place
                let at = after.links.iter().position(|l| std::ptr::eq(l, new));
                out.push(write_link(gp::MODEL_REMOVE_LINK, old, names, None)?);
                out.push(write_link(gp::MODEL_LINK, new, names, at.filter(|i| *i + 1 < after.links.len()))?);
            }
            ListOp::Add { item, at } => out.push(write_link(gp::MODEL_LINK, item, names, at)?),
        }
    }
    for op in list_diff(&before.plans, &after.plans, |p| (p.data_tab.clone(), p.plan_tab.clone())) {
        match op {
            ListOp::Remove(p) => out.push(write_plan(gp::MODEL_REMOVE_PLAN, p, names, None)?),
            ListOp::Edit { old, new } if (&old.data_tab, &old.plan_tab) == (&new.data_tab, &new.plan_tab) => out.push(write_plan(gp::MODEL_EDIT_PLAN, new, names, None)?),
            ListOp::Edit { old, new } => {
                let at = after.plans.iter().position(|p| std::ptr::eq(p, new));
                out.push(write_plan(gp::MODEL_REMOVE_PLAN, old, names, None)?);
                out.push(write_plan(gp::MODEL_PLAN, new, names, at.filter(|i| *i + 1 < after.plans.len()))?);
            }
            ListOp::Add { item, at } => out.push(write_plan(gp::MODEL_PLAN, item, names, at)?),
        }
    }
    let keys: std::collections::BTreeSet<(&String, &String)> = before.column_kinds.iter().chain(&after.column_kinds).map(|k| (&k.tab, &k.column)).collect();
    for (tab, column) in keys {
        let find = |s: &'_ ModelState| s.column_kinds.iter().find(|o| (&o.tab, &o.column) == (tab, column)).cloned();
        let (b, a) = (find(before), find(after));
        if b != a {
            let k = a.clone().or(b).unwrap_or_default();
            out.push(write_kind(&k, a.map(|x| x.kind), names)?);
        }
    }
    if before.as_of != after.as_of {
        out.push(write_as_of(&after.as_of)?);
    }
    match (&before.calendar, &after.calendar) {
        (Some(b), Some(a)) if b != a => out.push(write_calendar(a)?),
        (None, Some(_)) | (Some(_), None) => anyhow::bail!("The calendar was turned on or off: that is done in Model \u{25b8} Set up \u{25b8} Calendar, not by a command."),
        _ => {}
    }
    Ok(out)
}

fn read_keys(call: &Call, v: Option<&Value>) -> anyhow::Result<Vec<KeyPair>> {
    let bad = || anyhow::anyhow!("Line {}: {}: keys must be a list of records like [{{data = \"Branch\", lookup = \"Branch_Code\"}}].", call.line, call.command);
    let Some(Value::Array(items)) = v else { return Err(bad()) };
    items
        .iter()
        .map(|k| match (k.get("data"), k.get("lookup"), k.as_object().map(|o| o.len())) {
            (Some(Value::String(d)), Some(Value::String(l)), Some(2)) => Ok(KeyPair { data: d.clone(), lookup: l.clone() }),
            _ => Err(bad()),
        })
        .collect()
}

fn find_link(s: &ModelState, data: &str, lookup: &str) -> Option<usize> {
    s.links.iter().position(|l| l.data_tab == data && l.lookup_tab == lookup)
}

/// Runs one Model command on `s`. Table names become project keys through `names`.
pub fn apply(s: &mut ModelState, call: &Call, names: &Names) -> anyhow::Result<()> {
    let g = guide(&call.command).map_err(|_| anyhow::anyhow!("Line {}: there is no command {}. The guide lists every command.", call.line, call.command))?;
    let f = pages::read_args(call, g)?;
    let line = call.line;
    let tables = |f: &Map<String, Value>| -> anyhow::Result<(String, String, String, String)> {
        let (d, l) = (pages::text(call, f, "data_tab")?, pages::text(call, f, "lookup_tab")?);
        Ok((names.key(&d, line)?, names.key(&l, line)?, d, l))
    };
    match g.name {
        gp::MODEL_LINK | gp::MODEL_EDIT_LINK => {
            let (dk, lk, d, l) = tables(&f)?;
            let link = Link { data_tab: dk.clone(), lookup_tab: lk.clone(), keys: read_keys(call, f.get("keys"))?, unmatched_value: pages::opt_text(call, &f, "unmatched_value")? };
            match (g.name, find_link(s, &dk, &lk)) {
                (gp::MODEL_LINK, Some(_)) => anyhow::bail!("Line {line}: \"{d}\" is already linked to \"{l}\". Use {} to change that link.", gp::MODEL_EDIT_LINK),
                (gp::MODEL_LINK, None) => {
                    let at = pages::at_index(call, &f, s.links.len())?;
                    s.links.insert(at, link);
                }
                (_, Some(i)) => s.links[i] = link,
                (_, None) => anyhow::bail!("Line {line}: \"{d}\" is not linked to \"{l}\". Use {} to add the link.", gp::MODEL_LINK),
            }
        }
        gp::MODEL_PLAN | gp::MODEL_EDIT_PLAN => {
            let (dk, pk, d, p) = (names.key(&pages::text(call, &f, "data_tab")?, line)?, names.key(&pages::text(call, &f, "plan_tab")?, line)?, pages::text(call, &f, "data_tab")?, pages::text(call, &f, "plan_tab")?);
            let plan = PlanLink { data_tab: dk.clone(), plan_tab: pk.clone(), month_column: pages::text(call, &f, "month_column")?, keys: read_keys(call, f.get("keys"))? };
            let found = s.plans.iter().position(|x| x.data_tab == dk && x.plan_tab == pk);
            match (g.name, found) {
                (gp::MODEL_PLAN, Some(_)) => anyhow::bail!("Line {line}: \"{p}\" is already the plan of \"{d}\". Use {} to change it.", gp::MODEL_EDIT_PLAN),
                (gp::MODEL_PLAN, None) => {
                    let at = pages::at_index(call, &f, s.plans.len())?;
                    s.plans.insert(at, plan);
                }
                (_, Some(i)) => s.plans[i] = plan,
                (_, None) => anyhow::bail!("Line {line}: \"{p}\" is not the plan of \"{d}\". Use {} to add it.", gp::MODEL_PLAN),
            }
        }
        gp::MODEL_REMOVE_PLAN => {
            let (dk, pk) = (names.key(&pages::text(call, &f, "data_tab")?, line)?, names.key(&pages::text(call, &f, "plan_tab")?, line)?);
            let Some(i) = s.plans.iter().position(|x| x.data_tab == dk && x.plan_tab == pk) else {
                anyhow::bail!("Line {line}: \"{}\" is not the plan of \"{}\", so there is no plan to remove.", pages::text(call, &f, "plan_tab")?, pages::text(call, &f, "data_tab")?);
            };
            s.plans.remove(i);
        }
        gp::MODEL_COLUMN_KIND => {
            let tab = names.key(&pages::text(call, &f, "table")?, line)?;
            let column = pages::text(call, &f, "column")?;
            let tag = match pages::opt_text(call, &f, "kind")?.as_deref() {
                None => None,
                Some(w) => Some(*ColumnTag::all().iter().find(|t| tag_word(**t).eq_ignore_ascii_case(w.trim())).ok_or_else(|| anyhow::anyhow!("Line {line}: \"{w}\" is not a column kind. Write \"Balance\", \"Flow\", \"YtdBalance\" or none."))?),
            };
            s.column_kinds.retain(|k| !(k.tab == tab && k.column == column));
            if let Some(kind) = tag {
                s.column_kinds.push(ColumnKind { tab, column, kind });
            }
            s.column_kinds = sorted_kinds(std::mem::take(&mut s.column_kinds));
        }
        gp::MODEL_REMOVE_LINK => {
            let (dk, lk, d, l) = tables(&f)?;
            let Some(i) = find_link(s, &dk, &lk) else {
                anyhow::bail!("Line {line}: \"{d}\" is not linked to \"{l}\", so there is no link to remove.");
            };
            s.links.remove(i);
        }
        gp::MODEL_AS_OF => {
            let t = pages::text(call, &f, "date")?;
            s.as_of = if t.trim().eq_ignore_ascii_case(LATEST) {
                AsOf::Latest
            } else {
                let d = crate::model_calendar::parse_date(&t).map_err(|e| anyhow::anyhow!("Line {line}: {}: {e:#}", call.command))?;
                AsOf::Date(d.format("%Y-%m-%d").to_string())
            };
        }
        gp::MODEL_CALENDAR => {
            let Some(c) = s.calendar.as_mut() else {
                anyhow::bail!("Line {line}: the project has no calendar yet. Turn it on in Model \u{25b8} Set up \u{25b8} Calendar, then set its fiscal year.");
            };
            if let Some(m) = pages::opt_text(call, &f, "year_starts")? {
                let Some(i) = MONTHS_LONG.iter().position(|n| n.eq_ignore_ascii_case(m.trim())) else {
                    anyhow::bail!("Line {line}: \"{m}\" is not a month. Write it in full, e.g. \"July\".");
                };
                c.fy_start_month = i as u32 + 1;
            }
            if let Some(w) = pages::opt_text(call, &f, "week_starts")? {
                let Some(d) = Weekday::ALL.iter().find(|d| d.long().eq_ignore_ascii_case(w.trim())) else {
                    anyhow::bail!("Line {line}: \"{w}\" is not a day. Write it in full, e.g. \"Saturday\".");
                };
                c.week_start = *d;
            }
        }
        other => anyhow::bail!("Line {line}: {other} is not a Model command."),
    }
    Ok(())
}

/// Reads the Model page's state from its commands, starting from no links, the latest date and `calendar` (the calendar
/// is not made by a command, so the project's own is the start).
pub fn read_state(calls: &[Call], calendar: Option<CalendarSettings>, names: &Names) -> anyhow::Result<ModelState> {
    let mut s = ModelState { links: Vec::new(), as_of: AsOf::Latest, calendar, plans: Vec::new(), column_kinds: Vec::new() };
    for c in calls {
        apply(&mut s, c, names)?;
    }
    Ok(s)
}
