//! "Bangladesh Bank reports": the window that fetches the bank's published reports into tables. It only asks and tells; the fetch is
//! `micro_parquet::bb_data::run`.

use super::small_window;
use super::words::bb_fetch as w;
use crate::ui::kit::controls::checkbox;
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::bb_data::net::{Site, Source};
use micro_parquet::bb_data::run::{fetch_and_renew, first_month, Ask, Done, Fetched, Report, CHANGES_FILE};
use micro_parquet::jobs::JobKey;
use micro_parquet::project::SourceStatus;
use micro_parquet::shell6::Panel6;
use crate::ui::project::AfterPrompt;

/// How far back a fetch goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Back {
    #[default]
    Newest,
    Months(u32),
    Everything,
}

impl Back {
    const ALL: [(Back, &'static str); 5] = [(Back::Newest, w::NEWEST), (Back::Months(3), w::MONTHS_3), (Back::Months(12), w::MONTHS_12), (Back::Months(36), w::YEARS_3), (Back::Everything, w::EVERYTHING)];

    fn since(self, today: chrono::NaiveDate) -> Option<chrono::NaiveDate> {
        match self {
            Back::Newest => None,
            Back::Everything => first_month(),
            Back::Months(n) => today.checked_sub_months(chrono::Months::new(n)),
        }
    }
}

#[derive(Debug, Default)]
pub struct BbFetchDlg {
    pub open: bool,
    /// The reports left out; all are fetched at first.
    pub off: Vec<Report>,
    pub back: Back,
    pub folder: Option<PathBuf>,
    pub done: Vec<Done>,
    pub error: Option<String>,
    /// The ready project, or why there is none.
    pub analysis: Option<Result<PathBuf, String>>,
    /// What a test reads in place of the bank's website.
    pub site: Option<fn() -> Box<dyn Source>>,
    /// The controls drawn in the last frame.
    pub rects: Vec<(String, egui::Rect)>,
}

impl BbFetchDlg {
    fn picked(&self) -> Vec<Report> {
        Report::ALL.into_iter().filter(|r| !self.off.contains(r)).collect()
    }

    fn problem(&self, busy: bool) -> Option<&'static str> {
        if busy {
            Some(w::BUSY)
        } else if self.picked().is_empty() {
            Some(w::NO_REPORT)
        } else if self.folder.is_none() {
            Some(w::NO_FOLDER)
        } else {
            None
        }
    }
}

/// How one report went: the colour, the word beside its name and the line under it.
fn told(d: &Done) -> (kit::Tone, &'static str, String) {
    if let Some(e) = &d.error {
        return (kit::Tone::Stopped, w::NOT_FETCHED, e.clone());
    }
    let n = kit::number;
    let what = if d.report == Report::Auctions { "auctions" } else { "figures" };
    let mut t = format!("Newest: {}. New {what}: {}. Changed figures: {}. In the table: {} {what}.", d.newest, n(d.added), n(d.changed), n(d.rows));
    if d.problems.is_empty() {
        return (kit::Tone::Good, w::FETCHED, t);
    }
    t.push_str(&format!(" Left out: {}, listed below.", n(d.problems.len())));
    (kit::Tone::Look, w::PARTLY, t)
}

impl MicroParquetApp {
    pub(crate) fn open_bb_fetch(&mut self) {
        let d = &mut self.shell6.bb_fetch;
        d.open = true;
        if d.folder.is_none() {
            d.folder = self.settings.bb_folder.as_ref().map(PathBuf::from);
        }
    }

    pub(crate) fn render_bb_fetch(&mut self, ctx: &egui::Context) {
        if !self.shell6.bb_fetch.open {
            return;
        }
        let busy = self.jobs.kind_busy(JobKind::BbFetch);
        let mut d = std::mem::take(&mut self.shell6.bb_fetch);
        let (mut open, mut go, mut close) = (true, false, small_window::esc_closes(ctx));
        let (mut show, mut analysis): (Option<PathBuf>, Option<PathBuf>) = (None, None);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        theme::modal(w::TITLE).medium().open(&mut open).show(ctx, |m| {
            m.body(|ui| {
                kit::note(ui, w::LEAD);
                kit::gap(ui);
                ui.add_enabled_ui(!busy, |ui| {
                    small_window::block(ui, |ui| {
                        kit::label(ui, w::REPORTS);
                        for r in Report::ALL {
                            let mut on = !d.off.contains(&r);
                            let c = checkbox(ui, &mut on, r.name());
                            rects.push((r.name().into(), c.rect));
                            if c.changed() {
                                d.off.retain(|o| *o != r);
                                if !on {
                                    d.off.push(r);
                                }
                            }
                        }
                    });
                    small_window::select(ui, w::BACK, &mut d.back, &Back::ALL);
                    if small_window::folder_field(ui, w::FOLDER, &mut d.folder) {
                        #[cfg(not(test))]
                        if let Some(f) = rfd::FileDialog::new().pick_folder() {
                            d.folder = Some(f);
                        }
                    }
                });
                if d.back != Back::Newest {
                    kit::note(ui, w::OLDER);
                    kit::gap(ui);
                }
                if busy {
                    kit::note(ui, w::RUNNING);
                }
                if let Some(e) = &d.error {
                    kit::strip(ui, kit::Tone::Stopped, e);
                }
                match &d.analysis {
                    Some(Ok(p)) => {
                        kit::file_row(ui, w::ANALYSIS, w::ANALYSIS_NOTE, kit::Tone::Good, w::READY, |ui, _| {
                            let b = kit::small_button(ui, w::OPEN, !busy, w::BUSY);
                            rects.push((format!("Open {}", w::ANALYSIS), b.rect));
                            if b.clicked() {
                                analysis = Some(p.clone());
                            }
                        });
                    }
                    None => {}
                    Some(Err(e)) => kit::strip(ui, kit::Tone::Stopped, &format!("{} {e}", w::NO_ANALYSIS)),
                }
                for r in &d.done {
                    let (tone, state, about) = told(r);
                    kit::file_row(ui, r.report.name(), &about, tone, state, |ui, _| {
                        if let Some(f) = &r.file {
                            let b = kit::small_button(ui, w::OPEN, !busy, w::BUSY);
                            rects.push((format!("Open {}", r.report.name()), b.rect));
                            if b.clicked() {
                                show = Some(f.clone());
                            }
                        }
                    });
                }
                if d.done.iter().any(|r| r.changed > 0) {
                    let changes = d.done.iter().find_map(|r| Some(r.file.as_ref()?.parent()?.join(CHANGES_FILE)));
                    kit::list_row(ui, w::CHANGES, w::CHANGES_NOTE, None, |ui| {
                        let b = kit::small_button(ui, w::OPEN, !busy, w::BUSY);
                        rects.push((format!("Open {}", w::CHANGES), b.rect));
                        if b.clicked() {
                            show = changes;
                        }
                    });
                }
                let left: Vec<(&str, &String)> = d.done.iter().flat_map(|r| r.problems.iter().map(|p| (r.report.name(), p))).collect();
                if !left.is_empty() {
                    let at = kit::fold(ui, "bb_left_out", &format!("{} ({})", w::LEFT_OUT, kit::number(left.len())), |ui| {
                        for (name, p) in &left {
                            kit::note(ui, format!("{name}: {p}"));
                        }
                    });
                    rects.push((w::LEFT_OUT.into(), at));
                }
            });
            m.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    go = kit::main_button(ui, w::FETCH, d.problem(busy));
                    rects.push(("Main".into(), ui.min_rect()));
                    let b = ui.button(w::CLOSE);
                    close |= b.clicked();
                    rects.push(("Close".into(), b.rect));
                });
            });
        });
        d.rects = rects;
        d.open = open && !close && show.is_none() && analysis.is_none();
        self.shell6.bb_fetch = d;
        if go {
            self.start_bb_fetch();
        }
        if let Some(p) = analysis {
            self.project_request(AfterPrompt::OpenPath(p));
        }
        if let Some(f) = show {
            self.open_data_file(f, false);
            self.show_opened_file();
        }
    }

    fn start_bb_fetch(&mut self) {
        let today = chrono::Local::now().date_naive();
        let d = &mut self.shell6.bb_fetch;
        let Some(folder) = d.folder.clone() else { return };
        d.done.clear();
        d.analysis = None;
        d.error = None;
        let ask = Ask { reports: d.picked(), since: d.back.since(today), folder };
        let site = d.site.unwrap_or(|| Box::new(Site::default()));
        self.settings.bb_folder = Some(ask.folder.display().to_string());
        self.save_settings();
        self.jobs.submit(JobKey::unique(JobKind::BbFetch), w::TITLE, true, move |ctx| fetch_and_renew(site().as_ref(), &ask, today, ctx).map(JobOutput::BbFetched));
    }

    pub(crate) fn apply_bb_fetched(&mut self, fetched: Fetched) {
        let Fetched { done, analysis } = fetched;
        let bad = done.iter().filter(|d| d.error.is_some()).count();
        let mut line = if bad == 0 { w::ALL_DONE.to_string() } else { format!("{bad} of {} Bangladesh Bank reports could not be fetched.", done.len()) };
        // a table that is open shows its old rows until it is refreshed
        let stale: Vec<&str> = self.tabs.iter().filter(|t| t.source.files().iter().any(|f| done.iter().any(|d| d.file.as_ref() == Some(f)))).map(|t| t.title.as_str()).collect();
        if !stale.is_empty() {
            line.push_str(&format!(" {} {}.", w::STALE, stale.join(", ")));
        }
        self.status_message = line;
        self.shell6.bb_fetch.done = done;
        // opened by itself only when nothing of the user's is in the way
        if let Some(Ok(path)) = &analysis {
            let is_open = self.project.active && self.project.path.as_ref() == Some(path);
            if (self.tabs.is_empty() && !self.project.active) || (is_open && !self.project_unsaved()) {
                self.open_bb_analysis(path.clone());
            }
        }
        self.shell6.bb_fetch.analysis = analysis;
    }

    fn open_bb_analysis(&mut self, path: PathBuf) {
        self.project_open_path(path);
        // the files are beside the project, so there is nothing to choose
        if let Some(draft) = self.project.sources.take_if(|s| s.rows.iter().all(|r| r.status != SourceStatus::Missing)) {
            self.active_tool = ActiveToolModal::None;
            self.project_open_or_ask(draft);
            self.activate_panel6(Panel6::DashboardStudio);
        }
    }

    pub(crate) fn bb_fetch_failed(&mut self, why: String) {
        self.status_message = why.clone();
        self.shell6.bb_fetch.error = Some(why);
    }
}
