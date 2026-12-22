//! v6 G3b: the Pivots, Visuals and KPIs pages in the step log editor. Each page is its items written as `Add` commands (a pivot
//! or visual is a tab, a card is a KPI item of the dashboard); Check reads them back and checks what the pages check; Apply
//! makes the page match: items that are gone are deleted, ones that differ are changed, new ones are made. A pivot or visual that
//! is renamed (G3e) keeps its tab, so its undo history stays; the pivots' and visuals' order is applied to their tabs once every new
//! tab is open. The cards' order is not applied (a card goes where the dashboard puts a new card).
//!
//! Changes keep Undo where the page does: a pivot's edit is one undoable change of its tab, the visuals' charts and the dashboard
//! (cards) one undoable change each; a pivot or visual made or deleted is only written to the step log, as on the page itself.

use crate::ui::change::Change;
use crate::ui::prelude::*;
use micro_parquet::dashboard::{DashItemKind, DashPage};
use micro_parquet::kpi::KpiSource;
use micro_parquet::models::{PivotAgg, TransformStep};
use micro_parquet::shell6::Panel6;
use micro_parquet::steps_lang::pages::{pending_id, pending_key};
use micro_parquet::steps_lang::record_page::{Entry, ListState};
use micro_parquet::steps_lang::{kpi_cmds, pivot_cmds, visual_cmds};

/// The names, in order, of the items that differ between `now` and `want`: gone, changed (same name), new. An item is the same
/// when its name, group and settings are.
fn compare<'a>(now: &'a ListState, want: &'a ListState) -> (Vec<&'a Entry>, Vec<(&'a Entry, &'a Entry)>, Vec<&'a Entry>) {
    let gone = now.items.iter().filter(|e| !want.items.iter().any(|w| w.name == e.name)).collect();
    let changed = want.items.iter().filter_map(|w| now.items.iter().find(|e| e.name == w.name && *e != w).map(|e| (e, w))).collect();
    let added = want.items.iter().filter(|w| !now.items.iter().any(|e| e.name == w.name)).collect();
    (gone, changed, added)
}

/// True when the two lists hold the same items, whatever their order.
pub(crate) fn same_items(a: &ListState, b: &ListState) -> bool {
    a.items.len() == b.items.len() && a.items.iter().all(|e| b.items.iter().any(|w| w == e))
}

impl MicroParquetApp {
    /// The project key of tab `id`, or the stand-in a table without one is written with.
    fn key_or_pending(&self, id: u64) -> String {
        self.project.keys.get(&id).cloned().unwrap_or_else(|| pending_key(id))
    }

    /// The index of the open table tab named by project key (or stand-in) `key`.
    pub(crate) fn tab_index_of_key(&self, key: &str) -> Option<usize> {
        let id = pending_id(key).or_else(|| self.model_tab_id(key))?;
        self.tabs.iter().position(|t| t.id == id)
    }

    // ------------------------------------------------------------------------------------------------ states

    /// The pivots as the page keeps them: every pivot tab but the ones kept in Visuals only.
    pub(crate) fn pivots_page_state(&self) -> anyhow::Result<ListState> {
        let mut items = Vec::new();
        for (i, t) in self.tabs.iter().enumerate() {
            if !self.tab_is_pivot(i) || self.project.visual_only_ids.contains(&t.id) {
                continue;
            }
            let Some(spec) = t.steps.iter().rev().find_map(|s| s.as_pivot_spec()) else { continue };
            items.push(pivot_cmds::entry(&t.title, &spec)?);
        }
        Ok(ListState { items })
    }

    /// The visuals (chart tabs) as the page keeps them.
    pub(crate) fn visuals_page_state(&self) -> anyhow::Result<ListState> {
        let mut items = Vec::new();
        for t in &self.tabs {
            let Some(info) = self.chart_tabs.get(&t.id) else { continue };
            let Some(spec) = self.visual_spec(t.id) else { continue };
            let key = info.source_tab.map(|id| self.key_or_pending(id)).unwrap_or_default();
            items.push(visual_cmds::entry(&t.title, &key, &spec)?);
        }
        Ok(ListState { items })
    }

    /// The KPI cards of the dashboard as the page keeps them (a card's name is the title it shows).
    pub(crate) fn kpis_page_state(&self) -> anyhow::Result<ListState> {
        let mut items = Vec::new();
        let Some(d) = &self.project.dashboard else { return Ok(ListState { items }) };
        for p in &d.pages {
            for it in &p.items {
                let DashItemKind::Kpi(spec) = &it.kind else { continue };
                if d.pages.iter().filter(|q| q.title == p.title).count() > 1 {
                    anyhow::bail!("Two dashboard pages are called \"{}\". Rename one, so the written lines can say which page a card is on.", p.title);
                }
                let title = it.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| spec.title.clone());
                let mut spec = spec.clone();
                if let KpiSource::Value { tab, .. } = &mut spec.source {
                    if tab.is_empty() {
                        anyhow::bail!("The card \"{title}\" has no table. Pick its column again on the KPIs page.");
                    }
                }
                items.push(kpi_cmds::entry(&title, &p.title, &spec)?);
            }
        }
        Ok(ListState { items })
    }

    // ------------------------------------------------------------------------------------------------ checks

    /// Why the pivots (as written) cannot be made, or `None`: the table is open, the settings are the pivot's, and every field is a
    /// column of the table, a date part, a lookup field or a measure.
    pub(crate) fn check_pivots(&self, s: &ListState) -> Result<(), String> {
        let measures = self.kpi_measure_names();
        for e in &s.items {
            let spec = pivot_cmds::spec(e).map_err(|er| format!("{er:#}"))?;
            if spec.values.is_empty() || (spec.rows.is_empty() && spec.columns.is_empty()) {
                return Err(format!("The pivot \"{}\" needs at least one value and a field in rows or columns.", e.name));
            }
            let Some(t) = self.tab_index_of_key(&e.group).and_then(|i| self.tabs.get(i)) else {
                return Err(format!("The pivot \"{}\": its table is not open.", e.name));
            };
            let cols = t.available_columns();
            let known = |f: &str| cols.iter().any(|c| c == f) || spec.date_fields.iter().any(|d| d.name == f) || spec.model_fields.iter().any(|m| m.name == f);
            for f in spec.rows.iter().chain(&spec.columns).chain(spec.filters.iter().map(|f| &f.field)) {
                if !known(f) {
                    return Err(format!("The pivot \"{}\": \"{f}\" is not a column of \"{}\".", e.name, t.title));
                }
            }
            for v in &spec.values {
                let ok = if v.agg == PivotAgg::Formula { measures.contains(&v.field) } else { known(&v.field) };
                if !ok {
                    return Err(format!("The pivot \"{}\": \"{}\" is not a column of \"{}\"{}.", e.name, v.field, t.title, if v.agg == PivotAgg::Formula { " or a measure" } else { "" }));
                }
            }
        }
        Ok(())
    }

    /// Why the visuals (as written) cannot be made, or `None`.
    pub(crate) fn check_visuals(&self, s: &ListState) -> Result<(), String> {
        for e in &s.items {
            let spec = visual_cmds::spec(e).map_err(|er| format!("{er:#}"))?;
            let Some(t) = self.tab_index_of_key(&e.group).and_then(|i| self.tabs.get(i)) else {
                return Err(format!("The visual \"{}\": its table is not open.", e.name));
            };
            if spec.category.trim().is_empty() {
                return Err(format!("The visual \"{}\" needs a category (the column on the X axis).", e.name));
            }
            let cols = t.available_columns();
            let known = |f: &str| {
                cols.iter().any(|c| c == f)
                    || [&spec.category_part, &spec.series_part, &spec.facet_part].iter().any(|p| p.as_ref().is_some_and(|d| d.name == f))
                    || [&spec.category_model, &spec.series_model, &spec.facet_model].iter().any(|m| m.as_ref().is_some_and(|d| d.name == f))
            };
            for f in std::iter::once(&spec.category).chain(spec.series.iter()).chain(spec.value.iter()).chain(spec.weight.iter()) {
                if !known(f) {
                    return Err(format!("The visual \"{}\": \"{f}\" is not a column of \"{}\".", e.name, t.title));
                }
            }
        }
        Ok(())
    }

    /// Why the cards (as written) cannot be made, or `None`: the page is on the dashboard (or the dashboard has no pages yet),
    /// the measure is in the model, the table of a column card is open.
    pub(crate) fn check_kpis(&self, s: &ListState, pages: &[String]) -> Result<(), String> {
        let measures = self.kpi_measure_names();
        for e in &s.items {
            let spec = kpi_cmds::spec(e).map_err(|er| format!("{er:#}"))?;
            if !pages.is_empty() && !pages.contains(&e.group) {
                return Err(format!("The card \"{}\": the dashboard has no page called \"{}\". Its pages are {}.", e.name, e.group, pages.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join(", ")));
            }
            match &spec.source {
                KpiSource::Measure(m) if !measures.contains(m) => return Err(format!("The card \"{}\": the model has no measure [{m}].", e.name)),
                KpiSource::Value { tab, .. } if self.tab_index_of_key(tab).is_none() => return Err(format!("The card \"{}\": its table is not open.", e.name)),
                _ => {}
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------------------------------------------ apply

    pub(crate) fn real_key(&mut self, key: &str) -> String {
        match pending_id(key) {
            Some(id) => self.model_ensure_key(id),
            None => key.to_string(),
        }
    }

    /// Makes the pivots match `want`. Returns whether anything changed.
    pub(crate) fn apply_pivots(&mut self, want: &ListState, renames: &[(String, String)]) -> bool {
        for (old, new) in renames {
            if let Some(id) = self.tabs.iter().enumerate().find(|(i, t)| t.title == *old && self.tab_is_pivot(*i) && !self.project.visual_only_ids.contains(&t.id)).map(|(_, t)| t.id) {
                self.rename_tab(id, new);
            }
        }
        let Ok(now) = self.pivots_page_state() else { return false };
        if !renames.is_empty() && same_items(&now, want) {
            self.project.dirty = true;
            return true;
        }
        if same_items(&now, want) {
            return false;
        }
        let (gone, changed, added) = compare(&now, want);
        let (gone, changed, added): (Vec<Entry>, Vec<(Entry, Entry)>, Vec<Entry>) = (gone.into_iter().cloned().collect(), changed.into_iter().map(|(a, b)| (a.clone(), b.clone())).collect(), added.into_iter().cloned().collect());
        for e in gone {
            self.delete_tab_named(&e.name, Panel6::Pivots, "pivot");
        }
        for (old, new) in changed {
            let Some(idx) = self.tabs.iter().position(|t| t.title == old.name && self.tab_is_pivot_title(&t.title)) else { continue };
            if old.group != new.group {
                self.delete_tab_named(&old.name, Panel6::Pivots, "pivot");
                self.add_pivot(new);
                continue;
            }
            let key = self.real_key(&new.group);
            let Ok(mut spec) = pivot_cmds::spec(&new) else { continue };
            spec.data_tab = key;
            let Some(si) = self.tabs[idx].steps.iter().rposition(|s| s.as_pivot_spec().is_some()) else { continue };
            self.replace_step_in_tab(idx, si, TransformStep::from_pivot_spec(spec), &format!("Changed pivot '{}'.", new.name), Panel6::Pivots);
        }
        for e in added {
            self.add_pivot(e);
        }
        self.project.dirty = true;
        true
    }

    fn tab_is_pivot_title(&self, title: &str) -> bool {
        self.tabs.iter().enumerate().any(|(i, t)| t.title == title && self.tab_is_pivot(i))
    }

    /// Deletes the tab titled `name`; written to the step log (a closed tab is not undone).
    fn delete_tab_named(&mut self, name: &str, page: Panel6, noun: &str) {
        if let Some(i) = self.tabs.iter().position(|t| t.title == name) {
            self.close_tab(i);
            self.apply(Change::no_undo(page, format!("Delete {noun} '{name}'")));
        }
    }

    fn add_pivot(&mut self, e: Entry) {
        let (Some(di), Ok(mut spec)) = (self.tab_index_of_key(&e.group), pivot_cmds::spec(&e)) else { return };
        let Some(data) = self.tabs.get(di).cloned() else { return };
        spec.data_tab = self.model_ensure_key(data.id);
        let step = TransformStep::from_pivot_spec(spec);
        let mut formats = data.col_formats.clone();
        for (c, f) in self.pivot_formats_for(&step) {
            formats.insert(c, f);
        }
        let exec = data.exec_steps.min(data.steps.len());
        let mut steps = data.steps[..exec].to_vec();
        steps.push(step);
        self.create_tab_from_source_with(e.name.clone(), data.source, steps, formats, None);
        self.apply(Change::no_undo(Panel6::Pivots, format!("New pivot '{}'", e.name)));
    }

    /// Makes the visuals match `want`. Returns whether anything changed.
    pub(crate) fn apply_visuals(&mut self, want: &ListState, renames: &[(String, String)]) -> bool {
        for (old, new) in renames {
            if let Some(id) = self.tabs.iter().find(|t| t.title == *old && self.chart_tabs.contains_key(&t.id)).map(|t| t.id) {
                self.rename_tab(id, new);
            }
        }
        let Ok(now) = self.visuals_page_state() else { return false };
        if !renames.is_empty() && same_items(&now, want) {
            self.project.dirty = true;
            return true;
        }
        if same_items(&now, want) {
            return false;
        }
        let (gone, changed, added) = compare(&now, want);
        let (gone, changed, added): (Vec<Entry>, Vec<(Entry, Entry)>, Vec<Entry>) = (gone.into_iter().cloned().collect(), changed.into_iter().map(|(a, b)| (a.clone(), b.clone())).collect(), added.into_iter().cloned().collect());
        for e in gone {
            self.delete_tab_named(&e.name, Panel6::Visuals, "visual");
        }
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.visuals = Some(self.visual_specs());
        let mut edited = 0;
        for (old, new) in changed {
            let Some(id) = self.tabs.iter().find(|t| t.title == old.name && self.chart_tabs.contains_key(&t.id)).map(|t| t.id) else { continue };
            if old.group != new.group {
                self.delete_tab_named(&old.name, Panel6::Visuals, "visual");
                self.add_visual(new);
                continue;
            }
            if let Ok(spec) = visual_cmds::spec(&new) {
                self.visual_put_spec(id, spec);
                edited += 1;
            }
        }
        if edited > 0 {
            self.apply(Change::pages(Panel6::Visuals, "Change the visuals in the step log editor", snap));
        }
        for e in added {
            self.add_visual(e);
        }
        self.project.dirty = true;
        true
    }

    fn add_visual(&mut self, e: Entry) {
        let (Some(si), Ok(spec)) = (self.tab_index_of_key(&e.group), visual_cmds::spec(&e)) else { return };
        match self.visual_create(si, e.name.clone(), spec) {
            Ok(_) => self.apply(Change::no_undo(Panel6::Visuals, format!("New visual '{}'", e.name))),
            Err(err) => self.status_message = err,
        }
    }

    /// v6 G3e: puts the pivot tabs, then the visual tabs, in the order of the names (each page keeps the places its tabs have in the
    /// tab strip; a tab the list does not name stays after the named ones). Returns whether each order changed. Written to the step
    /// log; Undo does not move tabs back (tab order is not part of an undoable change).
    pub(crate) fn apply_tab_order(&mut self, pivots: Option<&[String]>, visuals: Option<&[String]>) -> (bool, bool) {
        let pivot_slots: Vec<usize> = (0..self.tabs.len()).filter(|i| self.tab_is_pivot(*i) && self.tabs.get(*i).is_some_and(|t| !self.project.visual_only_ids.contains(&t.id))).collect();
        let p = pivots.is_some_and(|names| self.order_tabs(&pivot_slots, names, Panel6::Pivots, "pivots"));
        let visual_slots: Vec<usize> = (0..self.tabs.len()).filter(|i| self.tabs.get(*i).is_some_and(|t| self.chart_tabs.contains_key(&t.id))).collect();
        let v = visuals.is_some_and(|names| self.order_tabs(&visual_slots, names, Panel6::Visuals, "visuals"));
        (p, v)
    }

    /// Puts the tabs at `slots` (ascending places in the tab strip) in the order of `names`, in those same places.
    fn order_tabs(&mut self, slots: &[usize], names: &[String], page: Panel6, noun: &str) -> bool {
        let rank = |title: &str| names.iter().position(|n| n == title).unwrap_or(names.len());
        let mut sorted: Vec<usize> = slots.to_vec();
        sorted.sort_by_key(|i| self.tabs.get(*i).map_or(names.len(), |t| rank(&t.title)));
        if sorted == slots {
            return false;
        }
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
        let mut moved: Vec<Option<TabState>> = self.tabs.drain(..).map(Some).collect();
        let picked: Vec<TabState> = sorted.iter().filter_map(|i| moved.get_mut(*i).and_then(Option::take)).collect();
        for (slot, tab) in slots.iter().zip(picked) {
            if let Some(m) = moved.get_mut(*slot) {
                *m = Some(tab);
            }
        }
        self.tabs = moved.into_iter().flatten().collect();
        // every stored tab place follows its tab
        let place = |old: usize, tabs: &[TabState]| ids.get(old).and_then(|id| tabs.iter().position(|t| t.id == *id)).unwrap_or(old);
        for sel in [&mut self.active_tab, &mut self.join.left_tab, &mut self.join.right_tab] {
            *sel = place(*sel, &self.tabs);
        }
        #[cfg(feature = "banking")]
        for sel in [&mut self.recon.prev_tab, &mut self.recon.curr_tab] {
            *sel = place(*sel, &self.tabs);
        }
        let order: Vec<String> = slots.iter().filter_map(|i| self.tabs.get(*i).map(|t| format!("'{}'", t.title))).collect();
        self.apply(Change::no_undo(page, format!("Order the {noun}: {}", order.join(", "))));
        self.project.dirty = true;
        true
    }

    /// Makes the KPI cards match `want`. Returns whether anything changed.
    pub(crate) fn apply_kpis(&mut self, want: &ListState) -> bool {
        let Ok(now) = self.kpis_page_state() else { return false };
        if same_items(&now, want) {
            return false;
        }
        self.project.active = true;
        let before = self.project.dashboard.clone().unwrap_or_default();
        let mut dash = before.clone();
        if dash.id.is_empty() {
            dash.id = "d1".into();
            dash.title = "Dashboard".into();
        }
        if dash.pages.is_empty() {
            dash.pages.push(DashPage { id: "p1".into(), title: want.items.first().map_or("Page 1".to_string(), |e| e.group.clone()), layout: micro_parquet::dashboard::PageLayout::Columns, ..Default::default() });
        }
        let (gone, changed, added) = compare(&now, want);
        let title_of = |it: &micro_parquet::dashboard::DashItem, spec: &micro_parquet::kpi::KpiSpec| it.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| spec.title.clone());
        for e in gone {
            for p in dash.pages.iter_mut() {
                p.items.retain(|it| !matches!(&it.kind, DashItemKind::Kpi(k) if title_of(it, k) == e.name));
            }
        }
        for (old, new) in changed {
            let Ok(spec) = kpi_cmds::spec(new) else { continue };
            let found = dash.pages.iter().enumerate().find_map(|(pi, p)| p.items.iter().position(|it| matches!(&it.kind, DashItemKind::Kpi(k) if title_of(it, k) == old.name)).map(|i| (pi, i)));
            let Some((pi, i)) = found else { continue };
            let mut it = if old.group == new.group { dash.pages[pi].items[i].clone() } else { dash.pages[pi].items.remove(i) };
            if it.title_override.is_some() {
                it.title_override = Some(spec.title.clone());
            }
            it.kind = DashItemKind::Kpi(spec);
            if old.group == new.group {
                dash.pages[pi].items[i] = it;
            } else if let Some(t) = dash.pages.iter().position(|q| q.title == new.group) {
                dash.pages[t].items.push(it);
            }
        }
        for e in added {
            let Ok(spec) = kpi_cmds::spec(e) else { continue };
            let pi = dash.pages.iter().position(|p| p.title == e.group).unwrap_or(0);
            self.dash_add_item(&mut dash, pi, DashItemKind::Kpi(spec));
        }
        let kept = self.settle_dashboard_edit(before, dash, false);
        self.project.dirty = true;
        kept
    }
}

/// The word for a state's check, when every line reads back.
pub(crate) fn count_text(label: &str, s: &ListState) -> String {
    format!("{label}: {} item(s)", s.items.len())
}
