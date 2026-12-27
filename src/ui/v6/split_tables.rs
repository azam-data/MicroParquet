//! Data ▸ Home ▸ "Split into masters…": the person picks, for each master table, its ID column and the columns that belong to it.
//! The window shows what each master would hold and which IDs have two names. "Split table" opens the main table, the masters and the
//! Split check one after the other, then links the masters on the Model page. Every row and count comes from `split_tables`.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::model::{self, KeyPair, Link};
use micro_parquet::split_tables::{self as sp, MasterSpec, SplitPart, SplitSpec};
use micro_parquet::window_preview::Outcome;
use std::collections::HashMap;

pub mod words {
    pub const TITLE: &str = "Split into master tables";
    pub const LEAD: &str = "Names and addresses that repeat on every row move to small tables with one row per ID. The amounts stay in the main table, and the tables are linked by the ID.";
    pub const MASTERS: &str = "Master tables";
    pub const ADD: &str = "Add a master table";
    pub const REMOVE: &str = "Remove";
    pub const NAME: &str = "Name";
    pub const ID: &str = "ID column";
    pub const ID_MORE: &str = "And also (only when one ID is not enough)";
    pub const COLUMNS: &str = "Columns that belong to it";
    pub const NO_MASTER: &str = "No ID column with a name column was recognised. Add a master table and choose its columns.";
    pub const FIRST_LOOK: &str = "The first preview reads the whole file. After that it is quick.";
    pub const NEED_PROJECT: &str = "The links are kept in a project. Save this one as a project first.";
    pub const SAVE_PROJECT: &str = "Save project as\u{2026}";
    pub const SPLIT: &str = "Split table";
    pub const NOTE: &str = "The full table stays open and is not changed.";
    pub const BUSY: &str = "The last split is still opening its tables.";
}

/// What the split check asks for, after a split and after next month's update.
pub(super) fn check_says(lines: usize) -> String {
    format!("{} has {}: IDs with two names, blank IDs or look-alikes.", sp::CHECK_TITLE, if lines == 1 { "1 line to look at".to_string() } else { format!("{} lines to look at", kit::number(lines)) })
}

/// The tables of a split that are still opening, one after the other.
struct Pending {
    base: TabSource,
    steps: Vec<TransformStep>,
    spec: SplitSpec,
    formats: HashMap<String, ColumnFormatSpec>,
    /// The tables to open, and the tab of each that is asked for.
    parts: Vec<(String, SplitPart)>,
    ids: Vec<u64>,
}

#[derive(Default)]
pub struct SplitState {
    pub spec: SplitSpec,
    pub at: usize,
    /// The tab the masters were guessed for.
    guessed_for: Option<u64>,
    columns: Vec<String>,
    pending: Option<Pending>,
}

impl MicroParquetApp {
    pub(crate) fn open_split_tables(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.status_message = "Open a table first.".to_string();
            return;
        };
        let columns: Vec<(String, polars::prelude::DataType)> = tab.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
        let names: Vec<String> = columns.iter().map(|c| c.0.clone()).collect();
        // the same table keeps what the person chose
        if self.split.guessed_for != Some(tab.id) || self.split.columns != names {
            self.split.spec = SplitSpec { masters: sp::suggest(&columns) };
            self.split.at = 0;
            self.split.guessed_for = Some(tab.id);
            self.split.columns = names;
        }
        self.active_tool = ActiveToolModal::SplitTables;
    }

    /// The open table as the split reads it, or why it cannot be split.
    fn split_base(&self) -> Result<(TabSource, Vec<TransformStep>), String> {
        let t = self.tabs.get(self.active_tab).ok_or_else(|| "Open a table first.".to_string())?;
        if self.chart_tabs.contains_key(&t.id) {
            return Err("This tab draws a chart. Open its table to split it.".to_string());
        }
        let steps = t.steps[..t.exec_steps.min(t.steps.len())].to_vec();
        match sp::refusal(&t.source, &steps, &self.paths.temp_dir) {
            Some(why) => Err(why),
            None => Ok((t.source.clone(), steps)),
        }
    }

    pub(crate) fn render_split_tables_modal(&mut self, ctx: &egui::Context) -> ModalOutcome {
        let base = self.split_base();
        let mut spec = std::mem::take(&mut self.split.spec);
        let mut at = self.split.at.min(spec.masters.len().saturating_sub(1));
        let columns = self.split.columns.clone();
        let made = match (&base, spec.masters.get(at)) {
            (Err(why), _) => Err(why.clone()),
            (Ok(_), None) => Err(words::NO_MASTER.to_string()),
            (Ok((source, steps)), Some(m)) => SplitSpec { masters: vec![m.clone()] }.check().map(|_| Outcome::Master(Box::new((source.clone(), steps.clone(), spec.clone(), at)))).map_err(|e| format!("{e:#}")),
        };
        let view = self.live(ctx, made);
        let no_project = !self.project.active;
        let problem = base
            .as_ref()
            .err()
            .cloned()
            .or_else(|| spec.check().err().map(|e| format!("{e:#}")))
            .or_else(|| no_project.then(|| words::NEED_PROJECT.to_string()))
            .or_else(|| self.split.pending.is_some().then(|| words::BUSY.to_string()));
        let (mut open, mut close, mut split, mut save) = (true, false, false, false);
        let title = format!("{}  {}", theme::ph::TREE_STRUCTURE, words::TITLE);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    kit::note(ui, words::LEAD);
                    kit::gap(ui);
                    kit::label(ui, words::MASTERS);
                    for (i, m) in spec.masters.iter().enumerate() {
                        let bad = m.keys.iter().all(|k| k.is_empty()) || m.columns.is_empty();
                        let under = if bad { "Not finished".to_string() } else { format!("{}: {}", m.keys.join(" + "), m.columns.join(", ")) };
                        if kit::nav_item(ui, if m.name.is_empty() { "(no name)" } else { &m.name }, &under, Some(if bad { kit::Tone::Look } else { kit::Tone::Good }), i == at).clicked() {
                            at = i;
                        }
                    }
                    ui.horizontal(|ui| {
                        if theme::xs_button(ui, words::ADD).clicked() {
                            spec.masters.push(MasterSpec { name: String::new(), keys: vec![String::new()], columns: Vec::new() });
                            at = spec.masters.len() - 1;
                        }
                        if !spec.masters.is_empty() && theme::xs_button(ui, words::REMOVE).clicked() {
                            spec.masters.remove(at);
                            at = at.min(spec.masters.len().saturating_sub(1));
                        }
                    });
                    let elsewhere: Vec<String> = spec.masters.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(_, m)| m.keys.iter().chain(&m.columns).cloned()).collect();
                    let moved_elsewhere: Vec<String> = spec.masters.iter().enumerate().filter(|(i, _)| *i != at).flat_map(|(_, m)| m.columns.clone()).collect();
                    let Some(m) = spec.masters.get_mut(at) else { return };
                    kit::gap(ui);
                    kit::text_box(ui, words::NAME, &mut m.name);
                    kit::gap(ui);
                    // one box for each ID column, and an empty one for the next
                    let guess = sp::name_for(&m.keys);
                    m.keys.retain(|k| !k.is_empty());
                    let boxes = (m.keys.len() + 1).min(sp::MAX_KEYS);
                    m.keys.resize(boxes, String::new());
                    for i in 0..boxes {
                        let free: Vec<String> = columns.iter().filter(|c| m.keys[i] == **c || (!m.keys.contains(c) && !moved_elsewhere.contains(c))).cloned().collect();
                        kit::column_box(ui, &format!("split_id_{at}_{i}"), if i == 0 { words::ID } else { words::ID_MORE }, &mut m.keys[i], &free, (i > 0).then_some(kit::words::NONE));
                        kit::gap(ui);
                    }
                    m.keys.retain(|k| !k.is_empty());
                    if m.name.is_empty() || (m.name == guess && !guess.is_empty()) {
                        m.name = sp::name_for(&m.keys);
                    }
                    m.columns.retain(|c| !m.keys.contains(c));
                    kit::label(ui, words::COLUMNS);
                    let can: Vec<String> = columns.iter().filter(|c| !m.keys.contains(c) && !elsewhere.contains(c)).cloned().collect();
                    kit::tick_list(ui, &format!("split_columns_{at}"), &can, &mut m.columns);
                },
                |ui| {
                    if no_project && base.is_ok() {
                        kit::strip(ui, kit::Tone::Look, words::NEED_PROJECT);
                    }
                    view.show_with(ui, |r| format!("{} rows become {} with one row per ID", kit::number(r.rows_before), kit::number(r.rows_after)));
                    kit::note(ui, words::FIRST_LOOK);
                },
            );
            d.footer_note(words::NOTE, |ui| {
                split = kit::main_button(ui, words::SPLIT, problem.as_deref());
                if no_project {
                    save = ui.button(words::SAVE_PROJECT).clicked();
                }
                close = ui.button(kit::words::CANCEL).clicked();
            });
        });
        self.split.spec = spec;
        self.split.at = at;
        close |= !open;
        if save {
            self.project_save_as(None);
        } else if split {
            if let Ok((source, steps)) = base {
                self.split_start(source, steps);
                close = true;
            }
        }
        ModalOutcome { close, step: None }
    }

    fn split_start(&mut self, base: TabSource, steps: Vec<TransformStep>) {
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let spec = self.split.spec.clone();
        let mut parts = vec![(format!("{} {}", tab.title, sp::MAIN_SUFFIX), SplitPart::Main)];
        parts.extend(spec.masters.iter().enumerate().map(|(i, m)| (m.name.trim().to_string(), SplitPart::Master(i))));
        parts.push((sp::CHECK_TITLE.to_string(), SplitPart::Check));
        self.split.pending = Some(Pending { base, steps, spec, formats: tab.col_formats.clone(), parts, ids: Vec::new() });
        self.split_open_next();
    }

    /// Opens the next table of the split, or links them when all are open.
    fn split_open_next(&mut self) {
        let Some(p) = &self.split.pending else { return };
        let Some((title, part)) = p.parts.get(p.ids.len()).cloned() else {
            self.split_link();
            return;
        };
        let source = TabSource::SplitTable { base: Box::new(p.base.clone()), steps: p.steps.clone(), spec: p.spec.clone(), part };
        let (formats, at, all) = (p.formats.clone(), p.ids.len() + 1, p.parts.len());
        let id = self.create_tab_from_source_with(title.clone(), source, Vec::new(), formats, None);
        self.status_message = format!("Splitting: table {at} of {all}, {title}\u{2026}");
        if let Some(p) = self.split.pending.as_mut() {
            p.ids.push(id);
        }
    }

    pub(crate) fn split_table_ready(&mut self, tab: u64) {
        if self.split.pending.as_ref().is_some_and(|p| p.ids.last() == Some(&tab)) {
            self.split_open_next();
        }
    }

    pub(crate) fn split_table_failed(&mut self, tab: Option<u64>, why: &str) {
        if let Some(p) = self.split.pending.take_if(|p| tab.is_some() && p.ids.last().copied() == tab) {
            let title = p.parts.get(p.ids.len() - 1).map(|t| t.0.clone()).unwrap_or_default();
            self.status_message = format!("The split stopped at '{title}': {why}. The tables are not linked. Close the ones that opened and split again.");
        }
    }

    /// Links every master to the main table (one change, one Undo).
    fn split_link(&mut self) {
        let Some(p) = self.split.pending.take() else { return };
        let Some(&main) = p.ids.first() else { return };
        let before = self.model_undo_state();
        let main_key = self.model_ensure_key(main);
        let mut problems = Vec::new();
        for (m, id) in p.spec.masters.iter().zip(p.ids.iter().skip(1)) {
            let link = Link { data_tab: main_key.clone(), lookup_tab: self.model_ensure_key(*id), keys: m.keys.iter().map(|k| KeyPair { data: k.clone(), lookup: k.clone() }).collect(), unmatched_value: None };
            let ok = match (self.model_tab_info(main), self.model_tab_info(*id)) {
                (Some(d), Some(l)) => model::validate_link(&self.project.model, &link, None, &d, &l).map_err(|e| format!("{e:#}")),
                _ => Err("the table was closed".to_string()),
            };
            match ok {
                Ok(()) => self.project.model.links.push(link),
                Err(e) => problems.push(format!("{}: {e}", m.name)),
            }
        }
        let title = self.tabs.iter().find(|t| t.id == main).map(|t| t.title.clone()).unwrap_or_default();
        self.apply_model_change(format!("Link the master tables of {title}"), before);
        if let Some(i) = self.tabs.iter().position(|t| t.id == main) {
            self.active_tab = i;
        }
        let n = p.spec.masters.len();
        let mut said = if problems.is_empty() { format!("Split into {title} and {n} linked master {}.", if n == 1 { "table" } else { "tables" }) } else { format!("Some master tables could not be linked: {}.", problems.join("; ")) };
        let lines = p.ids.last().and_then(|id| self.tabs.iter().find(|t| t.id == *id)).map(|t| t.total_rows).unwrap_or(0);
        if lines > 0 {
            said.push(' ');
            said.push_str(&check_says(lines));
        }
        self.status_message = said;
    }

    /// The lines of the project's split checks; `None` when there is no split.
    pub(super) fn split_check_lines(&self) -> Option<usize> {
        let checks: Vec<usize> = self.tabs.iter().filter(|t| matches!(t.source, TabSource::SplitTable { part: SplitPart::Check, .. })).map(|t| t.total_rows).collect();
        (!checks.is_empty()).then(|| checks.iter().sum())
    }
}
