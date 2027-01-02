//! Tables made from other tables (joined, appended, compared, summarised by a tool) follow the steps of the tables they were made
//! from (the owner's ask, 2 Jan 2027). Such a tab holds a copy of its tables' sources and steps. While the copy still matches the open
//! tables, the app remembers which they are; when one changes, Refresh makes the table again from them, with the same settings. The
//! tab's own steps stay. As with a pivot, nothing changes before Refresh is pressed.

use crate::ui::change::Change;
use crate::ui::prelude::*;
use std::collections::HashSet;
use micro_parquet::shell6::Panel6;
use micro_parquet::tool_runs::{RunEnv, RunTab, ToolRun};

/// The open tabs as the sources of a run, named by their id. `only`: no other tab is looked at.
struct ById<'a> {
    app: &'a MicroParquetApp,
    only: Option<Vec<String>>,
}

impl RunEnv for ById<'_> {
    fn tab(&self, name: &str) -> anyhow::Result<RunTab> {
        let t = self.app.tabs.iter().find(|t| t.id.to_string() == name).ok_or_else(|| anyhow::anyhow!("a table it is made from is closed"))?;
        Ok(RunTab { source: t.source.clone(), steps: t.steps.clone() })
    }

    fn name_of(&self, source: &TabSource, steps: &[TransformStep]) -> anyhow::Result<String> {
        let key = |s: &TabSource, st: &[TransformStep]| format!("{s:?}|{st:?}");
        let want = key(source, steps);
        let looked_at = |t: &&TabState| self.only.as_ref().is_none_or(|o| o.contains(&t.id.to_string()));
        self.app
            .tabs
            .iter()
            .filter(looked_at)
            .find(|t| key(&t.source, &t.steps) == want || key(&t.source, &t.steps[..t.exec_steps.min(t.steps.len())]) == want)
            .map(|t| t.id.to_string())
            .ok_or_else(|| anyhow::anyhow!("no open table matches"))
    }

    fn paths(&self) -> &PortablePaths {
        &self.app.paths
    }
}

impl MicroParquetApp {
    /// Remembers what each table made from other tables was made from, for those where it is not known yet.
    pub(super) fn derived_remember(&mut self) {
        let open: HashSet<u64> = self.tabs.iter().map(|t| t.id).collect();
        self.shell6.refresh.derived.retain(|id, _| open.contains(id));
        let mut found: Vec<(u64, ToolRun)> = Vec::new();
        for t in self.tabs.iter().filter(|t| !self.shell6.refresh.derived.contains_key(&t.id) && !self.chart_tabs.contains_key(&t.id)) {
            if matches!(t.source, TabSource::SingleFile { .. } | TabSource::VerticalStack { .. } | TabSource::Unavailable { .. }) {
                continue;
            }
            match ToolRun::from_source(&t.source, &[], &ById { app: self, only: None }) {
                Ok(run) if !run.source_names().is_empty() => found.push((t.id, run)),
                Ok(_) => {}
                // a pivot made while its table was behind: as that table
                Err(_) => {
                    let table = self.shell6.refresh.made_from.get(&t.id).and_then(|id| Some((self.tabs.iter().find(|x| x.id == *id)?, self.shell6.refresh.derived.get(id)?)));
                    if let Some((_, run)) = table.filter(|(x, _)| format!("{:?}", x.source) == format!("{:?}", t.source)) {
                        found.push((t.id, run.clone()));
                    }
                }
            }
        }
        self.shell6.refresh.derived.extend(found);
    }

    /// The open tables that table `id` was made from. Empty: it is made from files, or one of its tables is closed.
    fn derived_from(&self, id: u64) -> Vec<u64> {
        let names = self.shell6.refresh.derived.get(&id).map(|r| r.source_names()).unwrap_or_default();
        let ids: Vec<u64> = names.iter().filter_map(|n| n.parse().ok()).filter(|t| self.tab_position(*t).is_some()).collect();
        if ids.len() == names.len() { ids } else { Vec::new() }
    }

    /// Whether table `id` (not a pivot: those follow their own table) shows an older state of the tables it was made from.
    pub(super) fn derived_is_behind(&self, id: u64) -> bool {
        let from = self.derived_from(id);
        if from.is_empty() || self.tab_position(id).is_none_or(|i| self.tab_is_pivot(i)) {
            return false;
        }
        let only = Some(from.iter().map(|t| t.to_string()).collect());
        self.tabs.iter().find(|t| t.id == id).is_some_and(|t| ToolRun::from_source(&t.source, &[], &ById { app: self, only }).is_err())
    }

    pub(super) fn derived_ids(&self) -> Vec<u64> {
        self.tabs.iter().map(|t| t.id).filter(|id| self.shell6.refresh.derived.contains_key(id)).collect()
    }

    /// Table `id` and every table it is made from, however far back.
    pub(super) fn derived_chain(&self, id: u64) -> Vec<u64> {
        let mut chain = vec![id];
        let mut at = 0;
        while let Some(t) = chain.get(at).copied() {
            for from in self.derived_from(t) {
                if !chain.contains(&from) {
                    chain.push(from);
                }
            }
            at += 1;
        }
        chain
    }

    /// Makes table `id` again from its tables as they are now. `Err`: why it stays as it was.
    fn derived_take(&mut self, id: u64) -> Result<(), String> {
        let (Some(at), Some(run)) = (self.tab_position(id), self.shell6.refresh.derived.get(&id).cloned()) else { return Err("the table is closed.".to_string()) };
        let name = self.tabs.get(at).map(|t| t.title.clone()).unwrap_or_default();
        for t in self.derived_from(id).iter().filter_map(|t| self.tabs.iter().find(|x| x.id == *t)) {
            if let Some(bad) = t.issues.first() {
                return Err(format!("'{name}': step {} of '{}', which it is made from, can't run ({}). Put that step right, then press Refresh.", bad.index + 1, t.title, bad.reason.trim_end_matches('.')));
            }
        }
        let source = run
            .to_sources(&ById { app: self, only: None })
            .and_then(|v| v.into_iter().next().map(|(_, s)| s).ok_or_else(|| anyhow::anyhow!("its settings make no table")))
            .and_then(|s| {
                compile_tab_lazy(&s, &[], &self.paths.temp_dir)?.collect_schema()?;
                Ok(s)
            })
            .map_err(|e| format!("'{name}' could not be made again from its tables as they are now ({}). Put back what it needs, or make it again.", format!("{e:#}").trim_end_matches('.')))?;
        if let Some(t) = self.tabs.get_mut(at) {
            t.source = source;
            t.exec_steps = t.steps.len();
            t.viewport_offset = 0;
        }
        // not an undo step: the change of the table it is made from is what is undone
        self.apply(Change::no_undo(Panel6::Data, format!("Refresh '{name}' from its tables")));
        Ok(())
    }

    /// Brings those of `ids` that are behind up to their tables, a table before what is made from it. Returns the tables that changed,
    /// and why others did not.
    pub(super) fn refresh_derived(&mut self, ids: &[u64]) -> (Vec<u64>, Vec<String>) {
        self.derived_remember();
        let (mut done, mut not): (Vec<u64>, Vec<(u64, String)>) = Default::default();
        // (each round makes at least one table, or is the last)
        loop {
            let waits = |app: &Self, id: u64| app.derived_chain(id).iter().skip(1).any(|t| ids.contains(t) && app.derived_is_behind(*t));
            let next = ids.iter().copied().find(|id| !done.contains(id) && !not.iter().any(|(n, _)| n == id) && self.derived_is_behind(*id) && !waits(self, *id));
            let Some(id) = next else { break };
            match self.derived_take(id) {
                Ok(()) => done.push(id),
                Err(why) => not.push((id, why)),
            }
        }
        // what is made from a table that could not be made again
        for id in ids.iter().filter(|id| !done.contains(id) && !not.iter().any(|(n, _)| n == *id) && self.derived_is_behind(**id)).copied().collect::<Vec<_>>() {
            let name = self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
            not.push((id, format!("'{name}' is made from a table that could not be refreshed.")));
        }
        (done, not.into_iter().map(|(_, why)| why).collect())
    }
}
