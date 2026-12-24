//! Screen module `join` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;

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

    #[allow(unused_variables)]
    pub(crate) fn render_join_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close_modal = false;
        let step_to_apply: Option<(TransformStep, bool)> = None;
        theme::modal("\u{E2E2} Merge (Join)")
            .collapsible(false)
            .show(ctx, |dlg| {
                dlg.body(|ui| {
                    if self.tabs.len() < 2 {
                        ui.label("Open at least two tables to merge them.");
                    } else {
                        let left_title = self
                            .tabs
                            .get(self.join.left_tab)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        let right_title = self
                            .tabs
                            .get(self.join.right_tab)
                            .map(|t| t.title.clone())
                            .unwrap_or_default();
                        let tab_titles: Vec<(usize, String)> = self
                            .tabs
                            .iter()
                            .enumerate()
                            .map(|(i, t)| (i, t.title.clone()))
                            .collect();

                        ui.horizontal(|ui| {
                            ui.label("Left table:");
                            crate::ui::kit::controls::combo::from_id_salt("jn_l")
                                .selected_text(&left_title)
                                .show_ui(ui, |ui| {
                                    for (i, title) in &tab_titles {
                                        ui.selectable_value(&mut self.join.left_tab, *i, title);
                                    }
                                });
                            ui.label("Right table:");
                            crate::ui::kit::controls::combo::from_id_salt("jn_r")
                                .selected_text(&right_title)
                                .show_ui(ui, |ui| {
                                    for (i, title) in &tab_titles {
                                        ui.selectable_value(
                                            &mut self.join.right_tab,
                                            *i,
                                            title,
                                        );
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Join type:");
                            crate::ui::kit::controls::combo::from_id_salt("jn_kind")
                                .selected_text(self.join.kind.label())
                                .show_ui(ui, |ui| {
                                    for k in [
                                        SqlJoinKind::Left,
                                        SqlJoinKind::Inner,
                                        SqlJoinKind::Full,
                                        SqlJoinKind::Anti,
                                        SqlJoinKind::Semi,
                                    ] {
                                        ui.selectable_value(&mut self.join.kind, k, k.label());
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.label("Key column(s), a comma between:");
                            ui.text_edit_singleline(&mut self.join.keys_input);
                        });
                        crate::ui::kit::controls::checkbox(ui, &mut self.join.keep_first, "Keep first row per key")
                            .on_hover_text("Off: a key repeated in the right table is an error. On: the first right row per key is used and the status bar shows how many were dropped.");
                    }
                });
                dlg.footer(|ui| {
                    ui.horizontal_wrapped(|ui| {
                        if self.tabs.len() >= 2 {
                            if ui.add_enabled_ui(!self.join.keys_input.trim().is_empty() && self.join.left_tab != self.join.right_tab, |ui| theme::primary_button(ui, "\u{E3FE} Merge into a new table")).inner.on_disabled_hover_text("Pick two different tables and type the column they share").clicked() {
                                let (Some(l_tab), Some(r_tab)) = (
                                    self.tabs.get(self.join.left_tab).cloned(),
                                    self.tabs.get(self.join.right_tab).cloned(),
                                ) else {
                                    self.status_message =
                                        "Join: the selected left or right tab no longer exists. Pick both tabs again.".to_string();
                                    return;
                                };
                                let keys: Vec<String> = self
                                    .join.keys_input
                                    .split(',')
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                self.create_tab_from_source(
                                    format!("Join({}+{})", l_tab.title, r_tab.title),
                                    TabSource::JoinedTabs {
                                        left_source: Box::new(l_tab.source),
                                        left_steps: l_tab.steps,
                                        right_source: Box::new(r_tab.source),
                                        right_steps: r_tab.steps,
                                        join_kind: self.join.kind,
                                        join_keys: keys,
                                        right_cols_to_keep: Vec::new(),
                                        keep_first_duplicate_right: self.join.keep_first,
                                    },
                                    Vec::new(),
                                    l_tab.col_formats,
                                );
                                close_modal = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            close_modal = true;
                        }
                    });
                });
            });
        ModalOutcome { close: close_modal, step: step_to_apply }
    }
}
