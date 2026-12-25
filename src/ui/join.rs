//! Screen module `join` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct JoinState {
    pub left_tab: usize,
    pub right_tab: usize,
    pub kind: SqlJoinKind,
    pub keys_input: String,
    pub keep_first: bool,
}

impl Default for JoinState {
    fn default() -> Self {
        Self {
            left_tab: 0,
            right_tab: 0,
            kind: SqlJoinKind::Left,
            keys_input: String::new(),
            keep_first: false,
        }
    }
}

impl JoinState {
    /// The key columns as typed.
    fn keys(&self) -> Vec<String> {
        self.keys_input.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
    }
}

impl MicroParquetApp {
    /// Merge (Join), set for the open table: the table it is linked to in the model and their key, else the first other table with
    /// a column of the same name.
    pub(crate) fn open_join(&mut self) {
        let left = self.active_tab;
        let names = |i: usize| -> Vec<String> { self.tabs.get(i).map(|t| t.cached_slice.get_column_names().iter().map(|n| n.to_string()).collect()).unwrap_or_default() };
        let mine = names(left);
        // the names both tables have; a number is an amount more often than a key
        let shared = |i: usize| -> Option<String> {
            let theirs = names(i);
            let text = |c: &str| self.tabs.get(left).and_then(|t| t.cached_slice.column(c).ok()).is_some_and(|s| !s.dtype().is_float());
            mine.iter().find(|c| theirs.contains(c) && text(c)).cloned()
        };
        let key = |i: usize| self.tabs.get(i).and_then(|t| self.project.keys.get(&t.id)).cloned();
        let linked = self.project.model.links.iter().filter(|l| Some(&l.data_tab) == key(left).as_ref()).find_map(|l| {
            let right = (0..self.tabs.len()).find(|i| key(*i).as_ref() == Some(&l.lookup_tab))?;
            l.keys.iter().all(|k| k.data == k.lookup).then(|| (right, l.keys.iter().map(|k| k.data.clone()).collect::<Vec<_>>().join(", ")))
        });
        let table = |i: &usize| *i != left && !self.chart_tabs.contains_key(&self.tabs[*i].id) && !self.tab_is_pivot(*i);
        let others: Vec<usize> = (0..self.tabs.len()).filter(table).collect();
        let found = linked.or_else(|| others.iter().find_map(|i| shared(*i).map(|k| (*i, k)))).or_else(|| others.first().map(|i| (*i, String::new())));
        let (right_tab, keys_input) = found.unwrap_or((left, String::new()));
        self.join = JoinState { left_tab: left, right_tab, keys_input, ..Default::default() };
        self.active_tool = ActiveToolModal::JoinTabs;
    }

    /// The merged table the window makes: its title, its source and its number formats.
    fn join_source(&self) -> Option<(String, TabSource, HashMap<String, ColumnFormatSpec>)> {
        let (l, r) = (self.tabs.get(self.join.left_tab)?, self.tabs.get(self.join.right_tab)?);
        let source = TabSource::JoinedTabs {
            left_source: Box::new(l.source.clone()),
            left_steps: l.steps.clone(),
            right_source: Box::new(r.source.clone()),
            right_steps: r.steps.clone(),
            join_kind: self.join.kind,
            join_keys: self.join.keys(),
            right_cols_to_keep: Vec::new(),
            keep_first_duplicate_right: self.join.keep_first,
        };
        Some((format!("Join({}+{})", l.title, r.title), source, l.col_formats.clone()))
    }

    pub(crate) fn render_join_modal(&mut self, ctx: &egui::Context, _avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let mut merge = false;
        const TWO_TABLES: &str = "Open at least two tables to merge them.";
        const PICK_TWO: &str = "Pick two different tables.";
        const PICK_KEY: &str = "Pick the column both tables share.";
        let mut open = true;
        let source = self.join_source();
        let made = if self.tabs.len() < 2 { Err(TWO_TABLES.to_string()) } else if self.join.left_tab == self.join.right_tab { Err(PICK_TWO.to_string()) } else if self.join.keys().is_empty() { Err(PICK_KEY.to_string()) } else { source.ok_or_else(|| PICK_TWO.to_string()) };
        let view = self.live(ctx, made.clone().map(|(_, s, _)| micro_parquet::window_preview::Outcome::Table(Box::new(s))));
        let titles: Vec<(usize, String)> = self.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone())).collect();
        let title_of = |i: usize| titles.get(i).map(|(_, t)| t.clone()).unwrap_or_default();
        let (left_name, right_name) = (title_of(self.join.left_tab), title_of(self.join.right_tab));
        let names = |i: usize| -> Vec<String> { self.tabs.get(i).map(|t| t.available_columns()).unwrap_or_default() };
        let theirs = names(self.join.right_tab);
        let shared: Vec<String> = names(self.join.left_tab).into_iter().filter(|c| theirs.contains(c)).collect();
        let kinds = [SqlJoinKind::Left, SqlJoinKind::Inner, SqlJoinKind::Full, SqlJoinKind::Anti, SqlJoinKind::Semi].map(|k| (k, k.label().to_string()));
        theme::modal("\u{E2E2} Merge (Join)").large().open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |cols| {
                        if let [a, b] = cols {
                            kit::choice_box(a, "jn_l", "Left table", &mut self.join.left_tab, &titles);
                            kit::choice_box(b, "jn_r", "Right table", &mut self.join.right_tab, &titles);
                        }
                    });
                    kit::gap(ui);
                    kit::choice_box(ui, "jn_kind", "Rows to keep", &mut self.join.kind, &kinds);
                    kit::gap(ui);
                    kit::mono_box(ui, "Key column(s), a comma between", &mut self.join.keys_input);
                    if !shared.is_empty() {
                        ui.add_space(theme::AC_LABEL_GAP);
                        kit::note(ui, "In both tables. Click to use as a key:");
                        let mut keys = self.join.keys();
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(theme::AC_CHIP_GAP, theme::AC_CHIP_GAP);
                            for c in &shared {
                                let on = keys.contains(c);
                                if ui.add(egui::Button::selectable(on, theme::mono(c).size(theme::AC_SMALL))).clicked() {
                                    if on {
                                        keys.retain(|k| k != c);
                                    } else {
                                        keys.push(c.clone());
                                    }
                                    self.join.keys_input = keys.join(", ");
                                }
                            }
                        });
                    }
                    kit::gap(ui);
                    crate::ui::kit::controls::checkbox(ui, &mut self.join.keep_first, "Keep first row per key")
                        .on_hover_text("Off: a key repeated in the right table is an error. On: the first right row per key is used and the status bar shows how many were dropped.");
                },
                |ui| view.show_with(ui, |r| format!("{} rows. {left_name} and {right_name} together.", kit::number(r.rows_after))),
            );
            d.footer_note(kit::words::NEW_TAB, |ui| {
                if kit::main_button(ui, "Merge into a new table", made.as_ref().err().map(String::as_str)) {
                    merge = true;
                    close_modal = true;
                }
                if ui.button(kit::words::CANCEL).clicked() {
                    close_modal = true;
                }
            });
        });
        if merge {
            if let Ok((title, source, formats)) = made {
                self.create_tab_from_source(title, source, Vec::new(), formats);
            }
        }
        ModalOutcome { close: close_modal || !open, step: None }
    }
}
