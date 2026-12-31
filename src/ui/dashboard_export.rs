//! The dashboard's export dialog (Phase 10): HTML report, PowerPoint and PDF, from the pages as they are on the screen.

use crate::ui::window_kit as kit;
use super::dashboard::*;
use super::*;
use micro_parquet::dash_export::*;
use micro_parquet::slicers;
use micro_parquet::dashboard::*;
use micro_parquet::jobs::{JobKey, JobKind};
use micro_parquet::report_html::{gate, unit_scale};
use micro_parquet::tab_jobs::{ExportOutcome, JobOutput};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ExportFormat {
    #[default]
    Html,
    Pptx,
    Pdf,
    Excel,
    Json,
}

impl ExportFormat {
    fn label(self) -> &'static str {
        match self {
            ExportFormat::Html => "HTML report",
            ExportFormat::Pptx => "PowerPoint",
            ExportFormat::Pdf => "PDF",
            ExportFormat::Excel => "Excel",
            ExportFormat::Json => "JSON blueprint",
        }
    }
    fn extension(self) -> &'static str {
        match self {
            ExportFormat::Html => "html",
            ExportFormat::Pptx => "pptx",
            ExportFormat::Pdf => "pdf",
            ExportFormat::Excel => "xlsx",
            ExportFormat::Json => "json",
        }
    }
}

#[derive(Default)]
pub struct ExportDlg {
    pub format: ExportFormat,
    /// "Will you email this file?": `None` until it is answered.
    pub email: Option<bool>,
    pub use_design: bool,
    /// The HTML file once it has been calculated: its size is shown before anything is written.
    pub prepared: Option<HtmlPrepared>,
    pub busy: bool,
    pub message: String,
    /// Where to write, set by a test; the app asks with a save dialog.
    pub path: Option<std::path::PathBuf>,
}

impl MicroParquetApp {
    /// The pages of the dashboard as they are on the screen, ready for a worker: sources, filters in force, places, designs.
    pub(crate) fn dash_export_src(&self) -> Result<ExportSrc, String> {
        let dash = self.project.dashboard.clone().ok_or_else(|| NO_PROJECT.to_string())?;
        self.dash_export_src_of(dash)
    }

    /// Share ▸ "Chart or pivot to PowerPoint…": the active chart or pivot tab as one slide of its own, with no dashboard needed.
    pub(crate) fn export_tab_pptx(&mut self) {
        let Some((id, title)) = self.tabs.get(self.active_tab).map(|t| (t.id, t.title.clone())) else { return };
        let kind_of = |s: &Self, key: String| if s.chart_tabs.contains_key(&id) { DashItemKind::Chart(key) } else { DashItemKind::Pivot(key) };
        let key = self.model_ensure_key(id);
        let kind = kind_of(self, key);
        let mut page = DashPage { id: "p1".into(), title: title.clone(), layout: PageLayout::Grid { per_row: 1 }, ..Default::default() };
        page.items.push(DashItem { id: "i1".into(), kind, ..Default::default() });
        let base = self.project.dashboard.clone().unwrap_or_default();
        let dash = Dashboard { pages: vec![page], title: title.clone(), ..base };
        let src = match self.dash_export_src_of(dash) {
            Ok(s) => s,
            Err(e) => {
                self.status_message = e;
                return;
            }
        };
        let name = format!("{}.pptx", micro_parquet::charts::echarts::file_stem(&title));
        let picked = self.dashboard_ui.export_tab_path.take().or_else(|| rfd::FileDialog::new().add_filter("PowerPoint", &["pptx"]).set_file_name(&name).set_title("Save the slide as a PowerPoint file").save_file());
        let Some(path) = picked else { return };
        self.jobs.submit(JobKey::unique(JobKind::Export), "Writing the PowerPoint file", true, move |ctx| {
            ctx.check()?;
            let message = export_pptx(&src, false, &path)?;
            Ok(JobOutput::Exported(ExportOutcome { message, path_used: None, written: Some(path) }))
        });
    }

    /// One page of its own as a file: a design of the Visuals page.
    pub(crate) fn export_one_page(&mut self, page: DashPage, format: ExportFormat) -> Result<(), String> {
        let title = page.title.clone();
        let base = self.project.dashboard.clone().unwrap_or_default();
        let src = self.dash_export_src_of(Dashboard { pages: vec![page], title: title.clone(), ..base })?;
        let name = format!("{}.{}", micro_parquet::charts::echarts::file_stem(&title), format.extension());
        let picked = self.dashboard_ui.export_tab_path.take().or_else(|| rfd::FileDialog::new().add_filter(format.label(), &[format.extension()]).set_file_name(&name).set_title("Export the design").save_file());
        let Some(path) = picked else { return Ok(()) };
        self.jobs.submit(JobKey::unique(JobKind::Export), format!("Writing the {}", format.label()), true, move |ctx| {
            ctx.check()?;
            let message = match format {
                ExportFormat::Html => write_html(&path, &prepare_html(&src)?)?,
                ExportFormat::Pptx => export_pptx(&src, false, &path)?,
                ExportFormat::Pdf => export_pdf(&src, &path)?.0,
                ExportFormat::Excel => micro_parquet::dash_excel::export_excel(&src, &path)?,
                ExportFormat::Json => anyhow::bail!("A design has no JSON file."),
            };
            Ok(JobOutput::Exported(ExportOutcome { message, path_used: None, written: Some(path) }))
        });
        Ok(())
    }

    fn dash_export_src_of(&self, dash: Dashboard) -> Result<ExportSrc, String> {
        let mut pages = Vec::new();
        for page in &dash.pages {
            let rects = item_rects(page).map_err(|e| format!("{:#}", e))?;
            let mut items = Vec::new();
            for (item, rect) in page.items.iter().zip(rects) {
                // a card its author could not put in a viewer file is exported as the words it shows
                let left_out = |e: String| if self.shell6.viewer_file.is_some() { Ok(Resolved { source: ItemSource::Text(TextSpec { text: e, ..Default::default() }), data_tab: None, scale: None, title: String::new() }) } else { Err(e) };
                let res = self.dash_resolve(item).or_else(left_out).map_err(|e| format!("The item '{}' on the page '{}' can't be exported: {}", item.title_override.clone().unwrap_or_else(|| if let DashItemKind::Extended(c) = &item.kind { c.title.clone() } else { "Item".into() }), page.title, e))?;
                let (picks, _) = self.dash_picks_for(page, res.data_tab.as_deref(), &item.id);
                let (scale, kpi) = match &item.kind {
                    _ if matches!(res.source, ItemSource::Text(_)) => (unit_scale(ItemUnit::default()), None),
                    DashItemKind::Chart(_) | DashItemKind::TableChart(_) => (res.scale.clone().unwrap_or_else(|| unit_scale(ItemUnit::default())), None),
                    // an extended form shows its numbers as they are
                    DashItemKind::Extended(_) => ((1.0, 2, String::new()), None),
                    DashItemKind::Pivot(_) => (unit_scale(item.unit.unwrap_or_default()), None),
                    DashItemKind::Kpi(spec) => (unit_scale(ItemUnit::default()), Some((spec.clone(), dash.default_kpi_unit))),
                    DashItemKind::Text(_) | DashItemKind::Image(_) | DashItemKind::Slicer(_) => (unit_scale(ItemUnit::default()), None),
                };
                let title = item.title_override.clone().unwrap_or_else(|| res.title.clone());
                let source = match res.source {
                    // a slicer in a file that can't be clicked: its name and what is picked
                    ItemSource::Slicer { filter, .. } => {
                        let picked = page.active_picks().into_iter().find(|(_, f, _)| f.id == filter).map(|(_, f, v)| slicers::pick_words(f.kind, v));
                        ItemSource::Slicer { filter, words: TextSpec { text: format!("{}\n{}", title, picked.unwrap_or_else(|| crate::ui::v6::dashboard::words::ALL.to_string())), size: TextSize::Small, ..Default::default() } }
                    }
                    s => s,
                };
                items.push(ExportItemSrc {
                    id: item.id.clone(),
                    title,
                    source,
                    data_tab: res.data_tab,
                    scale,
                    kpi,
                    rect,
                    picks,
                    drill: page.state.drill_of(&item.id).to_vec(),
                });
            }
            let mut values = Vec::new();
            for f in &page.filters {
                let v = self.dashboard_ui.values.get(&f.id).filter(|v| !v.sig.is_empty()).ok_or_else(|| format!("The values of the filter '{}' are not read yet. Wait a moment and try again.", f.label))?;
                values.push(v.values.clone());
            }
            let mut filter_text: Vec<String> = page.active_picks().iter().map(|(_, f, v)| slicers::filter_line(f, v)).collect();
            if let Some(c) = &page.state.cross {
                filter_text.push(c.chip());
            }
            // a web page works out its answers for lists of values; a range stays as it is set
            let fixed = page.active_picks().into_iter().filter(|(_, f, _)| f.kind.is_range()).map(|(_, f, v)| (f.clone(), v.clone())).collect();
            let background = match &page.background {
                Some(bg) => {
                    let copy = dash.templates.iter().find(|t| t.name == bg.name);
                    Some(micro_parquet::templates::resolve(&micro_parquet::paths::data_dir(), &bg.name, copy).map_err(|e| format!("{:#}", e))?.png)
                }
                None => None,
            };
            pages.push(ExportPageSrc { id: page.id.clone(), title: page.title.clone(), page_h: page.height(), items, filters: page.filters.clone(), values, filter_text, fixed, background });
        }
        Ok(ExportSrc { title: dash.title.clone(), pages, kpi_unit: dash.default_kpi_unit, temp_dir: self.paths.temp_dir.clone() })
    }

    pub(crate) fn dash_export_check(&mut self) {
        let src = match self.dash_export_src() {
            Ok(s) => s,
            Err(e) => {
                if let Some(d) = self.dashboard_ui.export.as_mut() {
                    d.message = e;
                }
                return;
            }
        };
        if let Some(d) = self.dashboard_ui.export.as_mut() {
            d.busy = true;
            d.prepared = None;
            d.message = "Calculating the file\u{2026}".into();
        }
        self.jobs.submit(JobKey::unique(JobKind::DashPrepare), "Preparing the HTML report", false, move |ctx| {
            ctx.set_progress("Calculating every answer of the HTML report\u{2026}", None);
            ctx.check()?;
            Ok(JobOutput::DashHtml(Box::new(prepare_html(&src)?)))
        });
    }

    pub(crate) fn apply_dash_prepared(&mut self, p: HtmlPrepared) {
        if let Some(d) = self.dashboard_ui.export.as_mut() {
            d.busy = false;
            d.message.clear();
            d.prepared = Some(p);
        }
    }

    pub(crate) fn dash_prepare_failed(&mut self, msg: &str) {
        if let Some(d) = self.dashboard_ui.export.as_mut() {
            d.busy = false;
            d.prepared = None;
            d.message = msg.to_string();
        }
    }

    fn dash_export_write(&mut self) {
        let Some(d) = self.dashboard_ui.export.as_ref() else { return };
        let (format, use_design, prepared, test_path) = (d.format, d.use_design, d.prepared.clone(), d.path.clone());
        let name = format!("{}.{}", self.project.dashboard.as_ref().map(|x| x.title.clone()).unwrap_or_else(|| "Dashboard".into()), format.extension());
        let path = match test_path {
            Some(p) => p,
            None => {
                let dlg = rfd::FileDialog::new().add_filter(format.label(), &[format.extension()]).set_file_name(&name).set_title("Export the dashboard");
                match dlg.save_file() {
                    Some(p) => p,
                    None => return,
                }
            }
        };
        let src = match format {
            ExportFormat::Html | ExportFormat::Json => None,
            _ => match self.dash_export_src() {
                Ok(s) => Some(s),
                Err(e) => {
                    if let Some(d) = self.dashboard_ui.export.as_mut() {
                        d.message = e;
                    }
                    return;
                }
            },
        };
        let blueprint = self.project.dashboard.clone();
        let tab_names = self.blueprint_tab_names();
        let label = format!("Writing the {}", format.label());
        self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
            ctx.check()?;
            let message = match (format, src, prepared) {
                (ExportFormat::Html, _, Some(p)) => write_html(&path, &p)?,
                (ExportFormat::Html, _, None) => anyhow::bail!("Check the size first."),
                (ExportFormat::Pptx, Some(s), _) => export_pptx(&s, use_design, &path)?,
                (ExportFormat::Pdf, Some(s), _) => export_pdf(&s, &path)?.0,
                (ExportFormat::Excel, Some(s), _) => micro_parquet::dash_excel::export_excel(&s, &path)?,
                (ExportFormat::Json, _, _) => micro_parquet::blueprint::export(&blueprint.ok_or_else(|| anyhow::anyhow!("The project has no dashboard."))?, &tab_names, &path)?,
                _ => anyhow::bail!("Nothing to export."),
            };
            Ok(JobOutput::Exported(ExportOutcome { message, path_used: None, written: Some(path) }))
        });
        if let Some(d) = self.dashboard_ui.export.as_mut() {
            d.message = "Writing the file\u{2026} the result is in the status bar.".into();
        }
    }

    /// The Export dialog, over the dashboard.
    pub(crate) fn render_export_dialog(&mut self, ctx: &egui::Context, rects: &mut Vec<(String, egui::Rect)>) {
        if !self.exports_allowed() {
            self.dashboard_ui.export = None;
        }
        if self.dashboard_ui.export.is_none() {
            return;
        }
        let in_viewer_file = self.shell6.viewer_file.is_some();
        let any_design = self.project.dashboard.as_ref().is_some_and(|d| d.pages.iter().any(|p| p.background.is_some()));
        let (mut open, mut close, mut check, mut write) = (true, false, false, false);
        let mut dlg = self.dashboard_ui.export.take().unwrap_or_default();
        let about = |f: ExportFormat| match f {
            ExportFormat::Html => "One file that works offline: pages as tabs, filters, clicks, drill.",
            ExportFormat::Pptx => "One slide per item, with editable charts and tables.",
            ExportFormat::Pdf => "One A4 landscape page per dashboard page, items where they are on the page.",
            ExportFormat::Excel => "One sheet per tile, after a Contents sheet. Numbers as they are stored.",
            ExportFormat::Json => "The layout of the pages and tiles, no numbers.",
        };
        theme::modal("Export the dashboard").medium().open(&mut open).show(ctx, |d| {
            // a web page says its size before it may be written
            let sized = dlg.email.and_then(|email| dlg.prepared.as_ref().map(|p| gate(email, &p.parts, p.has_drill, p.pages)));
            let problem = if dlg.busy {
                Some("Working\u{2026}")
            } else if dlg.format != ExportFormat::Html {
                None
            } else if dlg.email.is_none() {
                Some("Say first whether you will email it.")
            } else {
                match &sized {
                    None => Some("Check the size first."),
                    Some(g) if !g.allowed => Some("The file is too large to email."),
                    Some(_) => None,
                }
            };
            d.body(|ui| {
                kit::label(ui, "File type");
                let mut formats = vec![(ExportFormat::Html, ExportFormat::Html.label()), (ExportFormat::Pptx, ExportFormat::Pptx.label()), (ExportFormat::Pdf, ExportFormat::Pdf.label()), (ExportFormat::Excel, ExportFormat::Excel.label()), (ExportFormat::Json, ExportFormat::Json.label())];
                if in_viewer_file {
                    formats.retain(|f| !matches!(f.0, ExportFormat::Html | ExportFormat::Json));
                }
                let before = dlg.format;
                for ((_, name), rect) in formats.iter().zip(crate::ui::kit::buttons::segments(ui, &mut dlg.format, &formats)) {
                    rects.push((format!("Export format {name}"), rect));
                }
                if dlg.format != before {
                    dlg.message.clear();
                }
                kit::note(ui, about(dlg.format));
                if dlg.format == ExportFormat::Pptx && any_design {
                    kit::gap(ui);
                    let r = crate::ui::kit::controls::checkbox(ui, &mut dlg.use_design, "Use design as slide background");
                    rects.push(("Export use design".into(), r.rect));
                }
                if dlg.format == ExportFormat::Html {
                    kit::gap(ui);
                    kit::label(ui, "Will you email this file?");
                    let answers = [(Some(true), "Yes"), (Some(false), "No")];
                    for ((_, name), rect) in answers.iter().zip(crate::ui::kit::buttons::segments(ui, &mut dlg.email, &answers)) {
                        rects.push((format!("Export email {name}"), rect));
                    }
                    kit::gap(ui);
                    match (&sized, &dlg.prepared) {
                        (Some(g), Some(p)) => {
                            kit::strip(ui, if g.allowed { kit::Tone::Good } else { kit::Tone::Stopped }, &g.message);
                            for s in &g.suggestions {
                                kit::note(ui, format!("\u{2022} {s}"));
                            }
                            if !p.not_linked.is_empty() {
                                kit::gap(ui);
                                kit::label(ui, "Not linked to clicks (they still follow the filters)");
                                for n in &p.not_linked {
                                    kit::note(ui, n.clone());
                                }
                            }
                        }
                        _ => kit::note(ui, if dlg.email.is_none() { "Answer first: over 5 MB an email may not take the file." } else { "Check the size to see what the file will hold." }),
                    }
                }
                if !dlg.message.is_empty() {
                    kit::gap(ui);
                    kit::note(ui, dlg.message.clone());
                }
            });
            d.footer_note("Next, you choose where to save it.", |ui| {
                let r = ui.add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, "Export\u{2026}")).inner.on_disabled_hover_text(problem.unwrap_or_default());
                rects.push(("Export write".into(), r.rect));
                write = r.clicked();
                if dlg.format == ExportFormat::Html {
                    let r = ui.add_enabled(dlg.email.is_some() && !dlg.busy, egui::Button::new("Check size")).on_disabled_hover_text("Say first whether you will email it.");
                    rects.push(("Export check size".into(), r.rect));
                    check = r.clicked();
                }
                let r = ui.button("Close");
                rects.push(("Export close".into(), r.rect));
                close = r.clicked();
            });
        });
        self.dashboard_ui.export = if close || !open { None } else { Some(dlg) };
        if check {
            self.dash_export_check();
        }
        if write {
            self.dash_export_write();
        }
    }
}
