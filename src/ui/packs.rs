//! Report packs (Phase 6 P2): Banking ▸ "Report packs". Build a pack from open tabs (input slots,
//! items, output), save it in `portable_data/packs`, and run it on this month's files.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::packs::*;
use crate::ui::runs::tab_file;
use micro_parquet::tool_runs::{RunEnv, ToolRun};
use std::collections::BTreeMap;

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug, Default)]
pub struct PacksRects {
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    pub rows: Vec<(String, egui::Rect)>,
    pub message: Option<egui::Rect>,
}

#[derive(Default)]
pub struct PacksState {
    /// The pack being built.
    pub pack: ReportPack,
    /// The name of the saved pack this was opened from ("" for a new one).
    pub opened_from: String,
    pub saved: Vec<String>,
    /// The file typed for each slot of the run.
    pub files: BTreeMap<String, String>,
    pub cutoff: String,
    /// Where the workbook goes ("" = next to the first slot's file).
    pub out_path: String,
    /// (is an error, text)
    pub message: Option<(bool, String)>,
    /// Saving over another pack: asked once.
    pub confirm_replace: bool,
    pub rects: PacksRects,
}

/// A sheet name for an item: the title without what Excel refuses, at most 28 characters, not used yet.
pub fn sheet_for(title: &str, taken: &[String]) -> String {
    let base: String = title.chars().map(|c| if matches!(c, '[' | ']' | ':' | '*' | '?' | '/' | '\\') { '_' } else { c }).take(28).collect::<String>().trim().to_string();
    let base = if base.is_empty() { "Sheet".to_string() } else { base };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) || name.eq_ignore_ascii_case(COVER_SHEET) {
        let suffix = format!(" {}", n);
        name = format!("{}{}", base.chars().take(28 - suffix.chars().count().min(27)).collect::<String>().trim_end(), suffix);
        n += 1;
    }
    name
}

impl MicroParquetApp {
    pub(crate) fn open_packs(&mut self) {
        self.packs.saved = list_packs(&packs_dir());
        if self.packs.cutoff.trim().is_empty() {
            self.packs.cutoff = {
                use chrono::Datelike;
                let today = chrono::Local::now().date_naive();
                let first = today.with_day(1).unwrap_or(today);
                (first - chrono::Duration::days(1)).format("%Y-%m-%d").to_string()
            };
        }
        self.packs.message = None;
        self.sync_pack_files();
        self.active_tool = ActiveToolModal::Packs;
    }

    /// One file box for each slot (kept when the slot keeps its name).
    fn sync_pack_files(&mut self) {
        let slots: Vec<String> = self.packs.pack.inputs.iter().map(|i| i.slot.clone()).collect();
        self.packs.files.retain(|k, _| slots.contains(k));
        for s in slots {
            self.packs.files.entry(s).or_default();
        }
    }

    fn pack_message(&mut self, error: bool, text: impl Into<String>) {
        self.packs.message = Some((error, text.into()));
    }

    /// "Add input slot from open tab": the tab's file, schema and steps.
    pub(crate) fn pack_add_slot_from_tab(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return self.pack_message(true, "Open the tab the slot is made from first.");
        };
        let TabSource::SingleFile { path, config, .. } = &tab.source else {
            return self.pack_message(true, "A slot is made from a tab opened from a file. This tab is a result: add it as an item instead.");
        };
        let mut required: Vec<String> = config.columns.iter().map(|c| c.name.clone()).collect();
        if required.is_empty() {
            match detect_file_schema(path) {
                Ok(d) => required = d.columns.into_iter().map(|c| c.name).collect(),
                Err(e) => return self.pack_message(true, format!("The file could not be read: {:#}", e)),
            }
        }
        let taken: Vec<String> = self.packs.pack.inputs.iter().map(|i| i.slot.clone()).collect();
        let mut slot = tab.title.clone();
        let mut n = 2;
        while taken.iter().any(|t| t.eq_ignore_ascii_case(&slot)) {
            slot = format!("{} {}", tab.title, n);
            n += 1;
        }
        let exec = tab.exec_steps.min(tab.steps.len());
        let input = PackInput { slot: slot.clone(), schema_template: None, schema: Some(config.clone()), steps: tab.steps[..exec].to_vec(), required_columns: required, captured_from: tab.title.clone(), captured_path: tab_file(tab).map(|p| p.display().to_string()).unwrap_or_default(), captured_hash: tab_file(tab).and_then(|p| micro_parquet::packs::file_hash(&p).ok()).unwrap_or_default() };
        self.packs.pack.inputs.push(input);
        self.sync_pack_files();
        self.pack_message(false, format!("Added the slot '{}': {} column(s) and {} step(s) of the tab.", slot, self.packs.pack.inputs.last().map(|i| i.required_columns.len()).unwrap_or(0), exec));
    }

    /// "Add item from result tab": the active tab's tool run (or pivot), its source tabs turned into slots.
    pub(crate) fn pack_add_item_from_tab(&mut self) {
        let idx = self.active_tab;
        let run = match self.tab_run(idx) {
            Ok(r) => r,
            Err(e) => return self.pack_message(true, format!("This tab cannot be an item: {}", e)),
        };
        // each source tab is found by its file first (two tabs may share a title), then by its title
        let env = self.run_env();
        let paths: std::collections::HashMap<String, String> = run.source_names().into_iter().filter_map(|n| env.source_id(&n).map(|id| (n, id.path))).collect();
        let slots: Vec<(String, String, String)> = self.packs.pack.inputs.iter().map(|i| (i.slot.clone(), i.captured_from.clone(), i.captured_path.clone())).collect();
        let mut run = run;
        let mut missing: Vec<String> = Vec::new();
        run.each_source_name(&mut |n| {
            let by_path = paths.get(n.as_str()).filter(|p| !p.is_empty()).and_then(|p| slots.iter().find(|(_, _, sp)| sp == p));
            match by_path.or_else(|| slots.iter().find(|(s, c, sp)| s == n || (c == n && sp.is_empty()))) {
                Some((s, _, _)) => *n = s.clone(),
                None => missing.push(n.clone()),
            }
        });
        if !missing.is_empty() {
            missing.dedup();
            return self.pack_message(true, format!("Add the input slot from the open tab '{}' first: the item reads it.", missing.join("', '")));
        }
        let (title, col_formats) = self.tabs.get(idx).map(|t| (t.title.clone(), t.col_formats.clone())).unwrap_or_default();
        let source = match run {
            ToolRun::PivotTab(p) => PackItemKind::Pivot { slot: p.source, pivot: p.pivot },
            other => PackItemKind::Run { run: other },
        };
        let taken: Vec<String> = self.packs.pack.items.iter().map(|i| i.sheet.clone()).collect();
        let sheet = sheet_for(&title, &taken);
        self.packs.pack.items.push(PackItem { title: title.clone(), sheet, source, col_formats, chart: None });
        self.pack_message(false, format!("Added the item '{}'.", title));
    }

    fn pack_add_slot_table(&mut self, slot: &str) {
        let taken: Vec<String> = self.packs.pack.items.iter().map(|i| i.sheet.clone()).collect();
        let sheet = sheet_for(slot, &taken);
        self.packs.pack.items.push(PackItem { title: format!("{} table", slot), sheet, source: PackItemKind::Steps { slot: slot.to_string() }, col_formats: Default::default(), chart: None });
    }

    fn pack_remove_slot(&mut self, i: usize) {
        let Some(slot) = self.packs.pack.inputs.get(i).map(|s| s.slot.clone()) else {
            return;
        };
        if let Some(item) = self.packs.pack.items.iter().find(|it| item_slots(it).iter().any(|s| s.eq_ignore_ascii_case(&slot))) {
            let t = item.title.clone();
            return self.pack_message(true, format!("The slot '{}' is read by the item '{}'. Remove the item first.", slot, t));
        }
        self.packs.pack.inputs.remove(i);
        self.sync_pack_files();
    }

    fn pack_save(&mut self) {
        let name = self.packs.pack.name.trim().to_string();
        if let Err(e) = validate_pack(&self.packs.pack) {
            return self.pack_message(true, format!("{:#}", e));
        }
        let exists = pack_path(&packs_dir(), &name).map(|p| p.exists()).unwrap_or(false);
        if exists && name != self.packs.opened_from && !self.packs.confirm_replace {
            self.packs.confirm_replace = true;
            return self.pack_message(true, format!("A pack called '{}' exists. Choose Replace to overwrite it, or type another name.", name));
        }
        match save_pack(&packs_dir(), &self.packs.pack) {
            Ok(p) => {
                self.packs.opened_from = name.clone();
                self.packs.confirm_replace = false;
                self.packs.saved = list_packs(&packs_dir());
                self.pack_message(false, format!("Saved the pack as {}.", p.display()));
                self.status_message = format!("Saved the pack '{}'.", name);
            }
            Err(e) => self.pack_message(true, format!("{:#}", e)),
        }
    }

    #[cfg(all(test, feature = "banking"))]
    pub(crate) fn pack_open_for_test(&mut self, name: &str) {
        self.pack_open(name);
    }

    fn pack_open(&mut self, name: &str) {
        match load_pack(&packs_dir(), name) {
            Ok(p) => {
                self.packs.opened_from = p.name.clone();
                self.packs.pack = p;
                self.packs.confirm_replace = false;
                self.sync_pack_files();
                self.pack_message(false, format!("Opened the pack '{}'.", name));
            }
            Err(e) => self.pack_message(true, format!("{:#}", e)),
        }
    }

    /// Runs the pack on the typed files on the worker; the workbook is written only when every item worked.
    pub(crate) fn pack_run(&mut self) {
        let pack = self.packs.pack.clone();
        if let Err(e) = validate_pack(&pack) {
            return self.pack_message(true, format!("{:#}", e));
        }
        let mut files = BTreeMap::new();
        for (slot, f) in &self.packs.files {
            if !f.trim().is_empty() {
                files.insert(slot.clone(), PathBuf::from(f.trim()));
            }
        }
        let cutoff = self.packs.cutoff.trim().to_string();
        let out = if self.packs.out_path.trim().is_empty() {
            let dir = files.values().next().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_else(|| self.paths.root_dir.clone());
            dir.join(format!("{}_{}.xlsx", micro_parquet::paths::sanitize_file_name(&pack.name), cutoff))
        } else {
            PathBuf::from(self.packs.out_path.trim())
        };
        let pdf = if pack.output.pdf { Some(out.with_extension("pdf")) } else { None };
        let html = if pack.output.html_charts { Some(micro_parquet::packs::html_path_for(&out, &pack.name)) } else { None };
        let spec = PackRunSpec { files, cutoff };
        let paths = self.paths.clone();
        let label = format!("Running pack '{}'", pack.name);
        self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
            let r = run_pack(&pack, &spec, &paths, &run_time_now(), ctx)?;
            let message = micro_parquet::packs::write_pack_with_charts(&r, &out, pdf.as_deref(), html.as_deref(), ctx)?;
            Ok(JobOutput::Exported(micro_parquet::tab_jobs::ExportOutcome { message, path_used: None, written: Some(out) }))
        });
        self.pack_message(false, "The pack is running; the status bar shows its progress. The workbook is written when every item has worked.");
        self.status_message = "Running the pack\u{2026}".to_string();
    }

    pub(crate) fn render_packs_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut rects = PacksRects::default();
        let (mut open, mut close) = (true, false);
        let title = format!("{}  Report packs", theme::ph::TABLE);
        #[derive(Clone)]
        enum Act {
            AddSlot,
            AddItem,
            SlotTable(String),
            RemoveSlot(usize),
            RemoveItem(usize),
            Up(usize),
            Down(usize),
            Save,
            Open(String),
            New,
            Run,
            Choose(String),
            ChooseOut,
        }
        let mut act: Option<Act> = None;
        let saved_charts: Vec<String> = micro_parquet::charts::library::list_charts(&self.charts_dir()).into_iter().map(|(n, _)| n).collect();
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            // both halves and the footer ask for things
            let act = std::cell::RefCell::new(&mut act);
            let rects = std::cell::RefCell::new(&mut rects);
            let ask = |a: Act| **act.borrow_mut() = Some(a);
            let field = |name: String, r: &egui::Response| rects.borrow_mut().fields.push((name, r.rect));
            let button = |name: String, r: egui::Response, a: Act| {
                rects.borrow_mut().buttons.push((name, r.rect));
                if r.clicked() {
                    ask(a);
                }
            };
            let p = &mut self.packs;
            let n = p.pack.items.len();
            let files = std::cell::RefCell::new(&mut p.files);
            let (pack, confirm, saved, opened) = (std::cell::RefCell::new(&mut p.pack), &mut p.confirm_replace, &p.saved, &p.opened_from);
            let (cutoff, out_path, message) = (&mut p.cutoff, &mut p.out_path, &p.message);
            let save_label = if *confirm { "Replace" } else { "Save pack" };
            d.split(
                None,
                true,
                |ui| {
                    let mut pack = pack.borrow_mut();
                    kit::side_by_side(ui, 2, |cols| {
                        let r = kit::text_box(&mut cols[0], "Pack", &mut pack.name);
                        field("Pack name".to_string(), &r);
                        if r.changed() {
                            *confirm = false;
                        }
                        let ui = &mut cols[1];
                        kit::label(ui, "Saved packs");
                        let w = ui.available_width();
                        let r = crate::ui::kit::controls::combo::from_id_salt("packs_open").width(w).selected_text("Open a saved pack").show_ui(ui, |ui| {
                            for n in saved {
                                if ui.selectable_label(n == opened, n).clicked() {
                                    ask(Act::Open(n.clone()));
                                }
                            }
                        });
                        rects.borrow_mut().buttons.push(("Open a saved pack".to_string(), r.response.rect));
                    });
                    // ---- the input slots
                    kit::gap(ui);
                    kit::label(ui, "Files it is given each month");
                    if pack.inputs.is_empty() {
                        kit::note(ui, "No slot yet. A slot is a file the pack is given each month (Loans, Deposits). Open the file in a tab, then add it.");
                    }
                    for (i, inp) in pack.inputs.iter_mut().enumerate() {
                        let row = ui.horizontal(|ui| {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                button(format!("Remove slot {}", i + 1), ui.button("Remove"), Act::RemoveSlot(i));
                                button(format!("Add table of slot {}", i + 1), ui.button("Add as sheet"), Act::SlotTable(inp.slot.clone()));
                                let w = ui.available_width();
                                field(format!("Slot {}", i + 1), &ui.add(egui::TextEdit::singleline(&mut inp.slot).desired_width(w)));
                            });
                        });
                        let schema = match (&inp.schema_template, &inp.schema) {
                            (Some(t), _) => format!("schema '{}'", t),
                            (None, Some(_)) => "schema of the tab".to_string(),
                            _ => "detected schema".to_string(),
                        };
                        kit::note(ui, format!("{} \u{b7} {} step(s) \u{b7} {} column(s) required", schema, inp.steps.len(), inp.required_columns.len()));
                        rects.borrow_mut().rows.push((format!("Slot {}", i + 1), row.response.rect));
                    }
                    button("Add input slot from open tab".to_string(), ui.button("Add input slot from open tab"), Act::AddSlot);
                    // ---- the items
                    kit::gap(ui);
                    kit::label(ui, "Sheets, after the Cover");
                    if n == 0 {
                        kit::note(ui, "No sheet yet. Open the result tab of a tool (or a pivot) and add it.");
                    }
                    for (i, it) in pack.items.iter_mut().enumerate() {
                        let row = ui.horizontal(|ui| {
                            button(format!("Up {}", i + 1), kit::small_button(ui, theme::ph::ARROW_UP, i > 0, "Already first"), Act::Up(i));
                            button(format!("Down {}", i + 1), kit::small_button(ui, theme::ph::ARROW_DOWN, i + 1 < n, "Already last"), Act::Down(i));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                button(format!("Remove item {}", i + 1), ui.button("Remove"), Act::RemoveItem(i));
                                field(format!("Sheet {}", i + 1), &ui.add(egui::TextEdit::singleline(&mut it.sheet).desired_width(theme::PACK_SHEET_W)).on_hover_text("The sheet's name"));
                                let w = ui.available_width();
                                field(format!("Item title {}", i + 1), &ui.add(egui::TextEdit::singleline(&mut it.title).desired_width(w)).on_hover_text("The heading on the sheet"));
                            });
                        });
                        rects.borrow_mut().rows.push((format!("Item {}", i + 1), row.response.rect));
                        // the sheet's chart: none, a saved chart, or a banking template (a native Excel chart on its own sheet)
                        ui.horizontal(|ui| {
                            kit::note(ui, "Chart");
                            let shown = it.chart.as_ref().map(|c| c.label()).unwrap_or_else(|| "none".to_string());
                            let r = crate::ui::kit::controls::combo::from_id_salt(("pack_item_chart", i)).selected_text(shown).width(theme::PACK_SHEET_W * 2.0).show_ui(ui, |ui| {
                                if ui.selectable_label(it.chart.is_none(), "No chart").clicked() {
                                    it.chart = None;
                                }
                                for name in &saved_charts {
                                    let pick = micro_parquet::charts::pack::PackChart::Saved { name: name.clone() };
                                    if ui.selectable_label(it.chart.as_ref() == Some(&pick), format!("Saved chart: {}", name)).clicked() {
                                        it.chart = Some(pick);
                                    }
                                }
                                #[cfg(feature = "banking")]
                                for t in micro_parquet::charts::templates::Template::all().iter().filter(|t| **t != micro_parquet::charts::templates::Template::YieldCurves) {
                                    let pick = micro_parquet::charts::pack::PackChart::Template { template: t.id().to_string() };
                                    if ui.selectable_label(it.chart.as_ref() == Some(&pick), format!("Template: {}", t.name())).clicked() {
                                        it.chart = Some(pick);
                                    }
                                }
                            });
                            field(format!("Chart {}", i + 1), &r.response);
                        });
                        ui.add_space(theme::SPACE_XS);
                    }
                    button("Add item from result tab".to_string(), ui.button("Add item from result tab"), Act::AddItem);
                    // ---- the output
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        let units: Vec<(NumberDisplayFormat, String)> = NumberDisplayFormat::all().iter().map(|f| (*f, f.label().to_string())).collect();
                        field("Scale".to_string(), &kit::choice_box(&mut cols[0], "pack_scale", "Money in", &mut pack.output.scale, &units));
                        let places: Vec<_> = (0..=theme::MAX_DECIMALS).map(|dp| (dp, dp.to_string())).collect();
                        field("Decimals".to_string(), &kit::choice_box(&mut cols[1], "pack_decimals", "Decimal places", &mut pack.output.decimals, &places));
                    });
                    field("PDF".to_string(), &crate::ui::kit::controls::checkbox(ui, &mut pack.output.pdf, "Also write a PDF"));
                    field("HTML chart book".to_string(), &crate::ui::kit::controls::checkbox(ui, &mut pack.output.html_charts, "Also write an HTML chart book"));
                },
                |ui| {
                    let pack = pack.borrow();
                    kit::label(ui, "WHAT IT WRITES");
                    let rows: Vec<Vec<kit::Cell>> = std::iter::once(vec![kit::Cell::number("1"), kit::Cell::mono("Cover"), kit::Cell::text("Pack, files, checks"), kit::Cell::muted("")])
                        .chain(pack.items.iter().enumerate().map(|(i, it)| {
                            let from = match &it.source {
                                PackItemKind::Steps { slot } => format!("table of {}", slot),
                                PackItemKind::Pivot { slot, .. } => format!("pivot on {}", slot),
                                PackItemKind::Run { run } => format!("{} on {}", run.tool_name(), run.source_names().join(", ")),
                            };
                            vec![kit::Cell::number((i + 2).to_string()), kit::Cell::mono(&it.sheet), kit::Cell::text(from), kit::Cell::muted(it.chart.as_ref().map(|c| c.label()).unwrap_or_default())]
                        }))
                        .collect();
                    kit::grid(ui, &["", "Sheet", "From", "Chart"], &rows, None);
                    // ---- the run
                    kit::gap(ui);
                    kit::label(ui, "This month's files");
                    if pack.inputs.is_empty() {
                        kit::note(ui, "Add an input slot first.");
                    }
                    let mut files = files.borrow_mut();
                    for inp in &pack.inputs {
                        let slot = &inp.slot;
                        kit::note(ui, slot.clone());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(false), |ui| {
                            ui.set_max_height(theme::CONTROL_H);
                            button(format!("Choose {}", slot), ui.button("Choose\u{2026}"), Act::Choose(slot.clone()));
                            let w = ui.available_width();
                            field(format!("File of {}", slot), &ui.add(egui::TextEdit::singleline(files.entry(slot.clone()).or_default()).desired_width(w).hint_text("this month's file")));
                        });
                    }
                    kit::gap(ui);
                    field("Cutoff".to_string(), &kit::mono_box(ui, "Cutoff date (YYYY-MM-DD)", cutoff));
                    kit::gap(ui);
                    kit::label(ui, "Workbook");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(false), |ui| {
                        ui.set_max_height(theme::CONTROL_H);
                        button("Choose workbook".to_string(), ui.button("Choose\u{2026}"), Act::ChooseOut);
                        let w = ui.available_width();
                        field("Workbook".to_string(), &ui.add(egui::TextEdit::singleline(out_path).desired_width(w).hint_text("next to the first file")));
                    });
                    if let Some((is_err, text)) = message {
                        kit::gap(ui);
                        let r = ui.scope(|ui| kit::strip(ui, if *is_err { kit::Tone::Stopped } else { kit::Tone::Good }, text));
                        rects.borrow_mut().message = Some(r.response.rect);
                    }
                },
            );
            d.footer_note("Writes an Excel workbook. No open table changes.", |ui| {
                button("Run pack".to_string(), theme::primary_button(ui, "Run pack"), Act::Run);
                button(save_label.to_string(), ui.button(save_label), Act::Save);
                button("New pack".to_string(), ui.button("New pack"), Act::New);
                let c = ui.button("Close");
                rects.borrow_mut().buttons.push(("Close".to_string(), c.rect));
                close = c.clicked();
            });
        });
        close |= !open;
        match act {
            Some(Act::AddSlot) => self.pack_add_slot_from_tab(),
            Some(Act::AddItem) => self.pack_add_item_from_tab(),
            Some(Act::SlotTable(s)) => self.pack_add_slot_table(&s),
            Some(Act::RemoveSlot(i)) => self.pack_remove_slot(i),
            Some(Act::RemoveItem(i)) => {
                if i < self.packs.pack.items.len() {
                    self.packs.pack.items.remove(i);
                }
            }
            Some(Act::Up(i)) => {
                if i > 0 && i < self.packs.pack.items.len() {
                    self.packs.pack.items.swap(i, i - 1);
                }
            }
            Some(Act::Down(i)) => {
                if i + 1 < self.packs.pack.items.len() {
                    self.packs.pack.items.swap(i, i + 1);
                }
            }
            Some(Act::Save) => self.pack_save(),
            Some(Act::Open(n)) => self.pack_open(&n),
            Some(Act::New) => {
                self.packs.pack = ReportPack::default();
                self.packs.opened_from.clear();
                self.packs.files.clear();
                self.packs.confirm_replace = false;
                self.packs.message = None;
            }
            Some(Act::Run) => self.pack_run(),
            Some(Act::Choose(slot)) => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Data Files (CSV, Parquet)", &["csv", "parquet"]).pick_file() {
                    self.packs.files.insert(slot, p.display().to_string());
                }
                #[cfg(test)]
                let _ = slot;
            }
            Some(Act::ChooseOut) => {
                #[cfg(not(test))]
                if let Some(p) = crate::ui::save_dialog::choose_save_path(&crate::ui::save_dialog::SaveSpec::new("Excel workbook (*.xlsx)", "xlsx", format!("{}.xlsx", micro_parquet::paths::sanitize_file_name(&self.packs.pack.name)))) {
                    self.packs.out_path = p.display().to_string();
                }
            }
            None => {}
        }
        self.packs.rects = rects;
        ModalOutcome { close, step: None }
    }
}
