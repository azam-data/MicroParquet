//! Screen module `columns` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct ColumnsState {
    pub list: Vec<(String, bool, ColumnFormatSpec)>,
    pub rename_old: String,
    pub rename_new: String,
    /// Formats chosen with "Apply": applied together with the column step it adds.
    pub apply_formats: Option<Vec<(String, ColumnFormatSpec)>>,
    /// v6 D2: the "Find a column" text and the "Rename to" the owner typed, by the column's name in the file.
    pub query: String,
    pub renames: HashMap<String, String>,
}

impl Default for ColumnsState {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            rename_old: String::new(),
            rename_new: String::new(),
            apply_formats: None,
            query: String::new(),
            renames: HashMap::new(),
        }
    }
}

impl MicroParquetApp {
    /// The Manage columns dialog (v6 D2: drawn in `ui::v6::manage_columns`). Apply adds the selection as one step and each typed
    /// rename as its own step after it; editing a rename step changes just that rename.
    pub(crate) fn render_columns_modal(&mut self, ctx: &egui::Context, _avail_cols: Vec<String>) -> ModalOutcome {
        let rename_edit = self.editing.as_ref().is_some_and(|e| {
            self.tabs.iter().find(|t| t.id == e.tab_id).and_then(|t| t.steps.get(e.index)).is_some_and(|s| matches!(s, TransformStep::RenameColumn { .. }))
        });
        let can_rename = self.editing.is_none() || rename_edit;
        let reply = self.draw_manage_columns(ctx, can_rename);
        if reply.close {
            return ModalOutcome { close: true, step: None };
        }
        if !reply.apply {
            return ModalOutcome { close: false, step: None };
        }
        if rename_edit {
            let old = self.columns.rename_old.clone();
            let new = self.columns.renames.get(&old).cloned().unwrap_or_default();
            self.columns.rename_new = new;
            return ModalOutcome { close: true, step: self.rename_step().map(|s| (s, false)) };
        }
        let renames = crate::ui::v6::manage_columns::typed_renames(&self.columns.list, &self.columns.renames);
        // formats are kept under the name the column has afterwards
        let shown = |c: &str| renames.iter().find(|(o, _)| o == c).map(|(_, n)| n.clone()).unwrap_or_else(|| c.to_string());
        self.columns.apply_formats = Some(self.columns.list.iter().map(|(c, _, spec)| (shown(c), *spec)).collect());
        let select = self.tool_step(&ActiveToolModal::ManageColumns).map(|s| (s, false));
        if self.editing.is_some() || renames.is_empty() {
            return ModalOutcome { close: true, step: select };
        }
        // the selection first, then each rename, all through the one path that adds a step to the tab
        if let Some((step, new_tab)) = select {
            self.push_step_to_active_tab(step, new_tab);
        }
        for (old_name, new_name) in renames {
            self.push_step_to_active_tab(TransformStep::RenameColumn { old_name, new_name }, false);
        }
        ModalOutcome { close: true, step: None }
    }
}
