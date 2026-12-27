//! Banking ▸ Loans & credit ▸ "CL-1 summary" (Phase 5 R5): the loans of a tab by loan category and
//! grade group, laid out by the template `portable_data/report_templates/cl1.json`, and the
//! Excel export of the result.

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, guess_column, notes, sample_strip, DialogRects, Pressed};
use crate::ui::window_kit as kit;
use micro_parquet::cl1::{load_template, Cl1Spec, Cl1Template, MEASURE_IDS};

pub const CL1_TITLE: &str = "CL-1 summary";

pub struct Cl1State {
    pub category_by_col: bool,
    pub category_col: String,
    pub fixed_category: String,
    pub grade_col: String,
    /// (measure id, column) in the order of `MEASURE_IDS`.
    pub measure_cols: Vec<(String, String)>,
    /// The template as read when the dialog opened.
    pub template: Option<Result<Cl1Template, String>>,
    pub rects: DialogRects,
}

impl Default for Cl1State {
    fn default() -> Self {
        Self {
            category_by_col: false,
            category_col: String::new(),
            fixed_category: String::new(),
            grade_col: String::new(),
            measure_cols: MEASURE_IDS.iter().map(|id| (id.to_string(), String::new())).collect(),
            template: None,
            rects: DialogRects::default(),
        }
    }
}

impl MicroParquetApp {
    pub(crate) fn open_cl1_summary(&mut self) {
        let cols = self.tabs.get(self.active_tab).map(|t| t.available_columns()).unwrap_or_default();
        let s = &mut self.cl1;
        s.category_col = guess_column(&cols, &["category", "loan_type", "facility", "loantype"]);
        s.category_by_col = !s.category_col.is_empty();
        s.grade_col = if cols.iter().any(|c| c == "CL_Final") { "CL_Final".to_string() } else { guess_column(&cols, &["cl_grade", "cl_status", "classification"]) };
        let find = |id: &str| -> String {
            match id {
                "outstanding" => guess_column(&cols, &["balance", "outstanding"]),
                "base" => guess_column(&cols, &["base_for_provision", "bfp"]),
                _ => guess_column(&cols, &["required_provision", "provision_required"]),
            }
        };
        s.measure_cols = MEASURE_IDS.iter().map(|id| (id.to_string(), find(id))).collect();
        s.template = Some(load_template().map_err(|e| format!("{:#}", e)));
        if let Some(Ok(t)) = &s.template {
            if s.fixed_category.trim().is_empty() || !t.categories.contains(&s.fixed_category) {
                s.fixed_category = t.categories.first().cloned().unwrap_or_default();
            }
        }
        self.active_tool = ActiveToolModal::Cl1Summary;
    }

    /// What the dialog would build (the title and the tab source), or the first thing that is missing.
    pub(crate) fn cl1_source(&self) -> Result<(String, TabSource), String> {
        let s = &self.cl1;
        let template = match &s.template {
            Some(Ok(t)) => t.clone(),
            Some(Err(e)) => return Err(e.clone()),
            None => return Err("The template has not been read yet.".to_string()),
        };
        let tab = self.tabs.get(self.active_tab).ok_or_else(|| "Open the tab with the loans first.".to_string())?;
        let cols = tab.available_columns();
        let has = |c: &str| !c.trim().is_empty() && cols.iter().any(|x| x == c);
        if s.category_by_col && !has(&s.category_col) {
            return Err("Choose the loan category column, or choose the same category for every row.".to_string());
        }
        if !s.category_by_col && s.fixed_category.trim().is_empty() {
            return Err("Choose the loan category of the rows.".to_string());
        }
        if !has(&s.grade_col) {
            return Err("Choose the grade column (CL_Final from Classify by overdue).".to_string());
        }
        let mut measure_cols = Vec::new();
        for m in &template.measures {
            let c = s.measure_cols.iter().find(|(id, _)| *id == m.id).map(|(_, c)| c.clone()).unwrap_or_default();
            if !has(&c) {
                return Err(format!("Choose the column of '{}'.", m.label));
            }
            measure_cols.push((m.id.clone(), c));
        }
        let spec = Cl1Spec {
            category_col: if s.category_by_col { Some(s.category_col.clone()) } else { None },
            fixed_category: if s.category_by_col { String::new() } else { s.fixed_category.clone() },
            grade_col: s.grade_col.clone(),
            measure_cols,
        };
        Ok((CL1_TITLE.to_string(), TabSource::Cl1Summary { source: Box::new(tab.source.clone()), steps: tab.steps.clone(), spec, template: Box::new(template) }))
    }

    pub(crate) fn render_cl1_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut rects = DialogRects::default();
        let made = self.cl1_source();
        let problem = made.as_ref().err().cloned();
        let (sample, layout, categories, measures): (bool, String, Vec<(String, String)>, Vec<(String, String)>) = match &self.cl1.template {
            Some(Ok(t)) => (t.sample, format!("Layout: report_templates/cl1.json. {}", t.source), t.categories.iter().map(|c| (c.clone(), c.clone())).collect(), t.measures.iter().map(|m| (m.id.clone(), m.label.clone())).collect()),
            _ => (false, String::new(), Vec::new(), Vec::new()),
        };
        let view = self.live_result(ctx, made.as_ref().map(|(_, s)| (s.clone(), HashMap::new())).map_err(String::clone));
        let title = format!("{}  {}", theme::ph::TABLE, CL1_TITLE);
        theme::modal(&title).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.cl1;
            d.split(
                None,
                true,
                |ui| {
                    if sample {
                        rects.banner = sample_strip(ui, "The CL-1 layout in use is a sample. Compare it with the current CL-1 form before the figures go into a return.");
                    }
                    let mut put = |name: &str, r: egui::Rect| rects.controls.push((name.to_string(), r));
                    let at = choices(ui, "Loan category", &mut s.category_by_col, &[(false, "The same for every row"), (true, "From a column")]);
                    for (name, r) in ["Same category", "Category from column"].iter().zip(at) {
                        put(name, r);
                    }
                    if s.category_by_col {
                        put("Category column", kit::column_box(ui, "cl1_cat", "Column of the category", &mut s.category_col, &cols, None).rect);
                    } else {
                        put("Fixed category", kit::choice_box(ui, "cl1_fixed", "Category", &mut s.fixed_category, &categories).rect);
                    }
                    kit::gap(ui);
                    put("Grade column", kit::column_box(ui, "cl1_grade", "Grade (CL_Final from Classify by overdue)", &mut s.grade_col, &cols, None).rect);
                    for (id, label) in &measures {
                        if let Some(slot) = s.measure_cols.iter_mut().find(|(i, _)| i == id) {
                            kit::gap(ui);
                            put(label, kit::column_box(ui, &format!("cl1_m_{id}"), label, &mut slot.1, &cols, None).rect);
                        }
                    }
                    kit::gap(ui);
                    rects.notes = notes(ui, &[
                        &layout,
                        "One row for each loan category, one group of columns for each grade (STD is STD-0, STD-1 and STD-2), then the total. Base for provision and required provision come from the Loan provision step.",
                        "To write the form: Data \u{25b8} Share \u{25b8} Export table \u{25b8} CL-1 workbook (Excel)",
                    ]);
                },
                |ui| view.show_with(ui, |r| format!("{} rows", kit::number(r.rows_after))),
            );
            pressed = footer(d, kit::words::NEW_TAB, "Build CL-1 summary", problem.as_deref(), None);
        });
        rects.buttons = pressed.rects;
        self.cl1.rects = rects;
        if pressed.main {
            if let Ok((title, source)) = made {
                self.create_tab_from_source_with(title, source, Vec::new(), HashMap::new(), None);
            }
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: None }
    }

    /// Export ▸ "Export the CL-1 summary to Excel…": asks for the file, then writes the active tab.
    pub(crate) fn export_cl1_excel(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.status_message = "Open a CL-1 summary tab first.".to_string();
            return;
        };
        if !matches!(tab.source, TabSource::Cl1Summary { .. }) {
            self.status_message = "The active tab is not a CL-1 summary. Build one first (Data \u{25b8} Analyse \u{25b8} Loans & credit \u{25b8} CL-1 summary), then export it.".to_string();
            return;
        }
        let Some(out_path) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("Excel workbook (*.xlsx)", "xlsx", micro_parquet::paths::default_export_file_name(&tab.title, "xlsx"))) else {
            return;
        };
        self.export_cl1_excel_to(out_path);
    }

    /// Writes the active CL-1 tab to `out_path` in a job (the file dialog is not part of this, so tests can call it).
    pub(crate) fn export_cl1_excel_to(&mut self, out_path: std::path::PathBuf) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let source = tab.source.clone();
        let (temp, fmt, dec) = (self.paths.temp_dir.clone(), self.num_format, self.global_decimals);
        let label = format!("CL-1 Excel export {}", out_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
        self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
            micro_parquet::tab_jobs::export_cl1_xlsx(&source, &temp, &out_path, fmt, dec, ctx).map(JobOutput::Exported)
        });
        self.status_message = "Export started\u{2026}".to_string();
    }
}
