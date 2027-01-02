//! "From web": an address is loaded, its tables are listed, one is shown and brought in; "My web tables" brings them up to date. The
//! window only asks and tells: the reading, the keeping and the update are `micro_parquet::web_import`.

use super::nicknames::{nickname_row, NickDraft};
use super::small_window;
use crate::ui::kit::controls::checkbox;
use crate::ui::prelude::*;
use crate::ui::v6::add_column as sheet;
use crate::ui::v6::data_tools::Preview;
use crate::ui::window_kit as kit;
use micro_parquet::jobs::{JobCtx, JobKey};
use micro_parquet::web_import::browser::{Browser, Installed};
use micro_parquet::web_import::columns::{has_groups, Style};
use micro_parquet::web_import::net::{Internet, Source};
use micro_parquet::web_import::page::{look, ready, Found, How, Ready};
use micro_parquet::web_import::saved::{self, key_problem, place_for, stem, Keep, Outcome, Saved};
use micro_parquet::web_import::WebDone;
use std::path::Path;

pub mod words {
    pub const TITLE: &str = "From web";
    pub const NEW: &str = "New table";
    pub const MINE: &str = "My web tables";
    pub const ADDRESS: &str = "Address of the web page";
    pub const ADDRESS_HINT: &str = "https://www.example.com/rates";
    pub const LOAD: &str = "Load";
    pub const BROWSER: &str = "Read it through the browser";
    pub const BROWSER_TIP: &str = "For a page that fills its tables in after it opens. Edge or Chrome opens it out of sight, without your sign-ins. Without the tick this is done only when the page has no table otherwise.";
    pub const LEAD: &str = "Paste the address of a page with a table and press Load. Every table on it is listed here. A link to a CSV, JSON or Excel file works too. Pages that ask for a sign-in can't be read.";
    pub const LOADING: &str = "Loading\u{2026} The bar below has Cancel.";
    pub const ONLINE: &str = "Goes online only when you press Load, Update or Refresh.";
    pub const TABLES: &str = "Tables found";
    pub const PREVIEW: &str = "First rows";
    pub const NAME: &str = "Table name";
    pub const FOLDER: &str = "Folder it is kept in";
    pub const HEADS: &str = "Heading rows";
    pub const STYLE: &str = "Numbers on the page";
    pub const GROUPS: &str = "Put the lines that name the rows under them in a column of their own";
    pub const KEEP: &str = "When you update it";
    pub const KEYS: &str = "Columns that tell one row from another";
    pub const IMPORT: &str = "Import";
    pub const CLOSE: &str = "Close";
    pub const OPEN: &str = "Open";
    pub const UPDATE: &str = "Update";
    pub const UPDATE_ALL: &str = "Update all";
    pub const REMOVE: &str = "Remove";
    pub const REMOVE_TIP: &str = "Takes it off this list. The table's file stays.";
    pub const CHANGES: &str = "Changed values";
    pub const NONE_YET: &str = "No table from the web yet. Bring one in under \"New table\".";
    pub const MINE_LEAD: &str = "Update reads the page again. An open table also updates when you press Refresh on the Data page, or Refresh all.";
    pub const BUSY: &str = "Something is being loaded";
    pub const NOT_LOADED: &str = "Load a page first";
    pub const KEEPS: [(super::Keep, &str); 3] = [
        (super::Keep::Newest, "Show what the page shows then (old rows go)"),
        (super::Keep::Rows, "Keep old rows, add new ones, correct changed ones"),
        (super::Keep::Days, "Keep a copy from every day, with the date"),
    ];
    pub const STYLES: [(super::Style, &str); 2] = [(super::Style::Point, "1,234.56"), (super::Style::Comma, "1.234,56")];
}

/// Rows of the preview.
const SHOWN: usize = 8;
/// A heading is never higher than this.
const MOST_HEADS: usize = 9;

/// What a test reads in place of the internet and the browser.
pub type Made = fn() -> (Box<dyn Source>, Box<dyn Browser>);

#[derive(Debug, Default)]
pub struct WebDlg {
    pub open: bool,
    pub mine: bool,
    pub address: String,
    pub browser: bool,
    pub found: Option<Found>,
    pub error: Option<String>,
    pub at: usize,
    pub heads: usize,
    pub groups: bool,
    /// `None`: as the table's own cells say.
    pub style: Option<Style>,
    pub shown: Option<Result<Ready, String>>,
    pub name: String,
    pub nick: NickDraft,
    pub folder: Option<PathBuf>,
    pub keep: Keep,
    pub keys: Vec<String>,
    /// How each update went.
    pub updated: Vec<(PathBuf, Result<Outcome, String>)>,
    /// The kept tables as their small files say; read when the list is shown.
    pub list: Option<Vec<(PathBuf, Result<Saved, String>)>>,
    pub made: Option<Made>,
    /// The controls drawn in the last frame.
    pub rects: Vec<(String, egui::Rect)>,
}

impl WebDlg {
    fn grid(&self) -> Option<&micro_parquet::web_import::html::Grid> {
        self.found.as_ref().and_then(|f| f.tables.get(self.at))
    }

    /// Another table of the page is shown, with the settings that fit it.
    fn pick(&mut self, at: usize) {
        self.at = at;
        self.style = None;
        self.keys.clear();
        let Some(g) = self.grid() else { return };
        let (heads, groups, name) = (g.heads, has_groups(g, g.heads), g.name.clone());
        self.heads = heads;
        self.groups = groups;
        self.name = match (name.is_empty(), &self.found) {
            (true, Some(f)) if !f.title.is_empty() => if f.tables.len() > 1 { format!("{} {}", f.title, at + 1) } else { f.title.clone() },
            (true, _) => format!("Web table {}", at + 1),
            _ => name,
        };
        self.work_out();
    }

    fn work_out(&mut self) {
        self.shown = self.grid().map(|g| ready(g, self.heads, self.groups, self.style).map_err(|e| format!("{e:#}")));
        if let Some(Ok(r)) = &self.shown {
            self.keys.retain(|k| r.columns.iter().any(|c| c.name == *k));
        }
    }

    fn problem(&self, busy: bool) -> Option<String> {
        if busy {
            return Some(words::BUSY.into());
        }
        let r = match &self.shown {
            None => return Some(words::NOT_LOADED.into()),
            Some(Err(e)) => return Some(e.clone()),
            Some(Ok(r)) => r,
        };
        if r.frame.height() == 0 {
            return Some("This table has no rows under its headings.".into());
        }
        if self.keep == Keep::Rows {
            if let Some(p) = key_problem(&r.frame, &self.keys) {
                return Some(p);
            }
        }
        let Some(folder) = &self.folder else { return Some("Choose the folder first.".into()) };
        place_for(folder, &self.name).err().map(|e| format!("{e:#}")).or_else(|| self.nick.problem.clone())
    }
}

/// "1 row", "1,200 rows".
fn count(n: usize, what: &str) -> String {
    format!("{} {what}{}", kit::number(n), if n == 1 { "" } else { "s" })
}

fn said(o: &Outcome) -> String {
    let n = kit::number;
    let mut t = match (o.added, o.changed) {
        (0, 0) if o.before == o.after => format!("{}.", count(o.after, "row")),
        (a, 0) => format!("{}, {} before. {} added.", count(o.after, "row"), n(o.before), n(a)),
        (a, c) => format!("{}, {} before. {} added, {} changed.", count(o.after, "row"), n(o.before), n(a), count(c, "value")),
    };
    for note in &o.notes {
        t.push(' ');
        t.push_str(note);
    }
    t
}

/// Updates the tables one by one. Cancel stops them all; those that are done stay done, and each of the others says so.
pub(super) fn update_each(tables: Vec<PathBuf>, s: &dyn Source, b: &dyn Browser, now: chrono::NaiveDateTime, ctx: &JobCtx) -> Vec<(PathBuf, Result<Outcome, String>)> {
    let each = |t: PathBuf| {
        let went = if ctx.is_cancelled() { Err(anyhow::anyhow!("")) } else { saved::update(&t, s, b, now, ctx) };
        let went = went.map_err(|e| if ctx.is_cancelled() { "Stopped by you. The table is as it was.".to_string() } else { format!("{e:#}") });
        (t, went)
    };
    tables.into_iter().map(each).collect()
}

/// The first rows as the page has them: a figure keeps all its decimals.
fn preview(r: &Ready) -> Preview {
    use polars::prelude::AnyValue;
    let cols = r.frame.get_columns();
    let mut rows = vec![cols.iter().map(|c| c.name().to_string()).collect::<Vec<_>>()];
    for i in 0..r.frame.height().min(SHOWN) {
        rows.push(
            cols.iter()
                .map(|c| match c.get(i) {
                    Ok(AnyValue::Null) | Err(_) => "(blank)".to_string(),
                    Ok(AnyValue::String(s)) => s.to_string(),
                    Ok(AnyValue::Float64(v)) => {
                        let text = v.to_string();
                        micro_parquet::models::format_with_commas(v, text.split_once('.').map_or(0, |(_, d)| d.len()))
                    }
                    Ok(v) => v.to_string(),
                })
                .collect(),
        );
    }
    Preview { rows, numeric: cols.iter().map(|c| c.dtype().is_numeric()).collect(), new_from: usize::MAX }
}

impl MicroParquetApp {
    pub(crate) fn open_web_import(&mut self) {
        let root = self.paths.root_dir.join("web_tables");
        let folder = self.settings.web_folder.as_ref().map(PathBuf::from).unwrap_or(root);
        let d = &mut self.shell6.web;
        d.open = true;
        d.folder.get_or_insert(folder);
        d.list = None;
    }

    pub(crate) fn render_web_import(&mut self, ctx: &egui::Context) {
        if !self.shell6.web.open {
            return;
        }
        let busy = self.jobs.kind_busy(JobKind::Web);
        let others = self.nickname_others(None);
        let mut d = std::mem::take(&mut self.shell6.web);
        if d.mine && d.list.is_none() {
            d.list = Some(self.web_list());
        }
        let (mut open, mut close, mut load, mut import) = (true, small_window::esc_closes(ctx), false, false);
        let mut show: Option<PathBuf> = None;
        let mut update: Vec<PathBuf> = Vec::new();
        let mut remove: Option<PathBuf> = None;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let problem = if d.mine { None } else { d.problem(busy) };
        theme::modal(words::TITLE).large().open(&mut open).show(ctx, |m| {
            m.header(|ui| {
                let mut mine = d.mine;
                let top = ui.cursor().min;
                crate::ui::kit::buttons::segmented_control(ui, &mut mine, &[(false, words::NEW), (true, words::MINE)]);
                rects.push(("Switch".into(), egui::Rect::from_min_max(top, ui.min_rect().max)));
                if mine != d.mine {
                    d.mine = mine;
                    d.list = None;
                }
                if d.mine {
                    return;
                }
                kit::gap(ui);
                kit::label(ui, words::ADDRESS);
                kit::from_right(ui, theme::CONTROL_H, |ui| {
                    let b = ui.add_enabled(!busy, egui::Button::new(words::LOAD));
                    rects.push((words::LOAD.into(), b.rect));
                    load |= b.clicked();
                    let e = ui.add(egui::TextEdit::singleline(&mut d.address).id_salt("web_address").hint_text(words::ADDRESS_HINT).desired_width(ui.available_width()));
                    rects.push((words::ADDRESS.into(), e.rect));
                    load |= !busy && e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
                let c = checkbox(ui, &mut d.browser, words::BROWSER).on_hover_text(words::BROWSER_TIP);
                rects.push((words::BROWSER.into(), c.rect));
                // a real part: the middle starts under the last part, and plain space is none
                ui.allocate_space(egui::vec2(0.0, theme::AC_LABEL_GAP));
            });
            if d.mine {
                m.body(|ui| {
                    kit::note(ui, words::MINE_LEAD);
                    kit::gap(ui);
                    if let Some(e) = &d.error {
                        kit::strip(ui, kit::Tone::Stopped, e);
                    }
                    let list = d.list.as_deref().unwrap_or_default();
                    if list.is_empty() {
                        kit::empty(ui, words::NONE_YET);
                    }
                    for (path, s) in list {
                        let name = stem(path);
                        let went = d.updated.iter().find(|(p, _)| p == path).map(|(_, o)| o);
                        let (tone, state, about) = match (s, went) {
                            (Err(e), _) => (kit::Tone::Stopped, "Can't be updated".to_string(), e.clone()),
                            (Ok(_), Some(Err(e))) => (kit::Tone::Stopped, "Not updated".to_string(), e.clone()),
                            (Ok(s), Some(Ok(o))) => (kit::Tone::Good, "Updated just now".to_string(), format!("{} {}", said(o), s.url)),
                            (Ok(s), None) => (kit::Tone::Good, format!("Last read {}", s.updated.format("%d %b %Y, %H:%M")), s.url.clone()),
                        };
                        kit::file_row(ui, &name, &about, tone, &state, |ui, _| {
                            let mut button = |ui: &mut egui::Ui, text: &str, on: bool| {
                                let b = kit::small_button(ui, text, on, words::BUSY);
                                rects.push((format!("{text} {name}"), b.rect));
                                b
                            };
                            if button(ui, words::REMOVE, !busy).on_hover_text(words::REMOVE_TIP).clicked() {
                                remove = Some(path.clone());
                            }
                            if saved::changes_path(path).is_file() && button(ui, words::CHANGES, !busy).clicked() {
                                show = Some(saved::changes_path(path));
                            }
                            if path.is_file() && button(ui, words::OPEN, !busy).clicked() {
                                show = Some(path.clone());
                            }
                            if s.is_ok() && button(ui, words::UPDATE, !busy).clicked() {
                                update.push(path.clone());
                            }
                        });
                    }
                    if busy {
                        kit::note(ui, words::LOADING);
                    }
                });
            } else if let Some(found) = d.found.take() {
                let mut pick = None;
                let mut again = false;
                let mut listed: Vec<(String, egui::Rect)> = Vec::new();
                m.split(
                    Some(theme::WEB_LIST_W),
                    true,
                    |ui| {
                        kit::label(ui, &format!("{} ({})", words::TABLES, found.tables.len()));
                        for (i, g) in found.tables.iter().enumerate() {
                            let name = if g.name.is_empty() { format!("Table {}", i + 1) } else { g.name.clone() };
                            let size = format!("{}, {}", count(g.rows.len().saturating_sub(g.heads), "row"), count(g.rows.first().map_or(0, Vec::len), "column"));
                            let r = kit::nav_item(ui, &name, &size, None, i == d.at);
                            listed.push((format!("Table {}", i + 1), r.rect));
                            if r.on_hover_text(&name).clicked() {
                                pick = Some(i);
                            }
                        }
                        if found.how == How::Browser {
                            kit::gap(ui);
                            kit::note(ui, "Read through the browser, because the page fills its tables in after it opens.");
                        }
                    },
                    |ui| {
                        if busy {
                            kit::note(ui, words::LOADING);
                        }
                        if let Some(e) = &d.error {
                            kit::strip(ui, kit::Tone::Stopped, e);
                            kit::gap(ui);
                        }
                        kit::label(ui, words::PREVIEW);
                        match &d.shown {
                            Some(Ok(r)) => {
                                sheet::table(ui, &preview(r), &sheet::ink_of(ui.visuals().dark_mode));
                                for n in &r.notes {
                                    kit::strip(ui, kit::Tone::Look, n);
                                }
                            }
                            Some(Err(e)) => kit::strip(ui, kit::Tone::Stopped, e),
                            None => {}
                        }
                        kit::gap(ui);
                        kit::side_by_side(ui, 2, |c| {
                            if let [a, b] = c {
                                let most = found.tables.get(d.at).map_or(0, |g| g.rows.len().saturating_sub(1)).min(MOST_HEADS);
                                let mut heads = d.heads.min(most);
                                rects.push((words::HEADS.into(), kit::number_box(a, words::HEADS, &mut heads, 0..=most, 0.05, "").rect));
                                if heads != d.heads {
                                    d.heads = heads;
                                    again = true;
                                }
                                let now = d.shown.as_ref().and_then(|s| s.as_ref().ok()).map(|r| r.style).or(d.style).unwrap_or_default();
                                let mut style = now;
                                let options: Vec<(Style, String)> = words::STYLES.iter().map(|(s, t)| (*s, t.to_string())).collect();
                                rects.push((words::STYLE.into(), kit::choice_box(b, "web_style", words::STYLE, &mut style, &options).rect));
                                if style != now {
                                    d.style = Some(style);
                                    again = true;
                                }
                            }
                        });
                        if found.tables.get(d.at).is_some_and(|g| has_groups(g, d.heads)) {
                            let c = checkbox(ui, &mut d.groups, words::GROUPS);
                            rects.push((words::GROUPS.into(), c.rect));
                            again |= c.changed();
                        }
                        kit::gap(ui);
                        let options: Vec<(Keep, String)> = words::KEEPS.iter().map(|(k, t)| (*k, t.to_string())).collect();
                        rects.push((words::KEEP.into(), kit::choice_box(ui, "web_keep", words::KEEP, &mut d.keep, &options).rect));
                        if let (Keep::Rows, Some(Ok(r))) = (d.keep, &d.shown) {
                            kit::gap(ui);
                            kit::label(ui, words::KEYS);
                            let all: Vec<String> = r.columns.iter().map(|c| c.name.clone()).collect();
                            kit::tick_list(ui, "web_keys", &all, &mut d.keys);
                        }
                        kit::gap(ui);
                        rects.push((words::NAME.into(), kit::text_box(ui, words::NAME, &mut d.name).rect));
                        kit::gap(ui);
                        nickname_row(ui, &mut d.nick, &d.name, &others);
                        kit::gap(ui);
                        if small_window::folder_field(ui, words::FOLDER, &mut d.folder) {
                            #[cfg(not(test))]
                            if let Some(f) = rfd::FileDialog::new().pick_folder() {
                                d.folder = Some(f);
                            }
                        }
                        // a greyed button says why in the window too, once the page is there
                        if let Some(p) = problem.as_ref().filter(|_| !busy && d.shown.as_ref().is_some_and(Result::is_ok)) {
                            kit::strip(ui, kit::Tone::Look, p);
                        }
                    },
                );
                rects.extend(listed);
                d.found = Some(found);
                if let Some(i) = pick {
                    d.pick(i);
                } else if again {
                    d.work_out();
                }
            } else {
                m.body(|ui| {
                    kit::note(ui, if busy { words::LOADING } else { words::LEAD });
                    if let Some(e) = &d.error {
                        kit::gap(ui);
                        kit::strip(ui, kit::Tone::Stopped, e);
                    }
                });
            }
            m.footer_note(words::ONLINE, |ui| {
                if d.mine {
                    let any = d.list.as_ref().is_some_and(|l| l.iter().any(|(_, s)| s.is_ok()));
                    let b = ui.add_enabled_ui(any && !busy, |ui| theme::primary_button(ui, words::UPDATE_ALL)).inner;
                    rects.push((words::UPDATE_ALL.into(), b.rect));
                    if b.clicked() {
                        update = d.list.iter().flatten().filter(|(_, s)| s.is_ok()).map(|(p, _)| p.clone()).collect();
                    }
                } else {
                    import = kit::main_button(ui, words::IMPORT, problem.as_deref());
                    rects.push((words::IMPORT.into(), ui.min_rect()));
                }
                let b = ui.button(words::CLOSE);
                rects.push((words::CLOSE.into(), b.rect));
                close |= b.clicked();
            });
        });
        d.rects = rects;
        d.open = open && !close && show.is_none();
        self.shell6.web = d;
        if let Some(p) = remove {
            self.settings.web_tables.retain(|t| Path::new(t) != p);
            self.save_settings();
            self.shell6.web.list = None;
        }
        if load {
            self.start_web_look();
        } else if import {
            self.start_web_keep();
        } else if !update.is_empty() {
            self.start_web_update(update, None);
        }
        if let Some(p) = show {
            self.open_web_table(&p, None);
        }
    }

    /// The tables brought in before, newest first. One whose file is gone is left out.
    fn web_list(&self) -> Vec<(PathBuf, Result<Saved, String>)> {
        self.settings
            .web_tables
            .iter()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .map(|p| {
                let s = saved::recipe(&p).map_err(|e| format!("{e:#}")).and_then(|s| s.ok_or_else(|| "The small file beside it that holds its address is gone. Import it again.".to_string()));
                (p, s)
            })
            .collect()
    }

    fn web_sources(&self) -> Made {
        self.shell6.web.made.unwrap_or(|| (Box::new(Internet), Box::new(Installed(None))))
    }

    pub(super) fn web_job(&mut self, title: &str, work: impl FnOnce(&dyn Source, &dyn Browser, &JobCtx) -> anyhow::Result<WebDone> + Send + 'static) {
        let made = self.web_sources();
        self.shell6.web.error = None;
        self.jobs.submit(JobKey::unique(JobKind::Web), title, true, move |ctx| {
            let (source, browser) = made();
            work(source.as_ref(), browser.as_ref(), ctx).map(|d| JobOutput::Web(Box::new(d)))
        });
    }

    fn start_web_look(&mut self) {
        let d = &mut self.shell6.web;
        let (url, how) = (d.address.clone(), if d.browser { How::Browser } else { How::Plain });
        d.found = None;
        d.shown = None;
        self.web_job("Loading the web page", move |s, b, ctx| look(&url, how, s, b, ctx).map(WebDone::Looked));
    }

    fn start_web_keep(&mut self) {
        let d = &self.shell6.web;
        let (Some(f), Some(g), Some(Ok(r)), Some(folder)) = (&d.found, d.grid(), &d.shown, &d.folder) else { return };
        let s = Saved {
            format: 1,
            url: f.url.clone(),
            how: f.how,
            table: g.name.clone(),
            place: d.at,
            heads: d.heads,
            groups: d.groups,
            style: r.style,
            columns: r.columns.clone(),
            keep: d.keep,
            keys: if d.keep == Keep::Rows { d.keys.clone() } else { Vec::new() },
            updated: chrono::Local::now().naive_local(),
        };
        let (frame, folder, name) = (r.frame.clone(), folder.clone(), d.name.clone());
        self.web_job("Keeping the web table", move |_, _, ctx| {
            let table = place_for(&folder, &name)?;
            saved::create(&table, &s, frame, ctx)?;
            Ok(WebDone::Kept(table))
        });
    }

    /// Brings tables up to date. `refresh`: the tab whose Refresh asked for it; its files are read again also when the web can't be reached.
    pub(crate) fn start_web_update(&mut self, tables: Vec<PathBuf>, refresh: Option<u64>) {
        let now = chrono::Local::now().naive_local();
        let title = if tables.len() == 1 { format!("Updating {}", tables.first().map(|t| stem(t)).unwrap_or_default()) } else { "Updating the web tables".to_string() };
        self.status_message = format!("{title}\u{2026}");
        self.web_job(&title, move |s, b, ctx| {
            Ok(WebDone::Updated(update_each(tables, s, b, now, ctx), refresh))
        });
    }

    pub(crate) fn apply_web(&mut self, done: WebDone) {
        match done {
            WebDone::Looked(f) => {
                let n = f.tables.len();
                self.status_message = format!("{n} {} found on the page.", if n == 1 { "table" } else { "tables" });
                self.shell6.web.found = Some(f);
                self.shell6.web.pick(0);
            }
            WebDone::Kept(table) => {
                let d = &mut self.shell6.web;
                d.open = false;
                d.found = None;
                d.shown = None;
                let nick = std::mem::take(&mut d.nick).nick();
                self.settings.web_folder = d.folder.as_ref().map(|f| f.display().to_string());
                let at = table.display().to_string();
                self.settings.web_tables.retain(|t| *t != at);
                self.settings.web_tables.insert(0, at);
                self.save_settings();
                self.open_web_table(&table, nick);
            }
            WebDone::Updated(went, refresh) => self.web_updated(went, refresh),
            WebDone::All(done) => self.refresh_all_online_done(*done),
        }
    }

    fn web_updated(&mut self, went: Vec<(PathBuf, Result<Outcome, String>)>, refresh: Option<u64>) {
        let good: Vec<PathBuf> = went.iter().filter(|(_, o)| o.is_ok()).map(|(p, _)| p.clone()).collect();
        let mut line = match went.as_slice() {
            [(p, Ok(o))] => format!("Updated '{}' from the web: {}", stem(p), said(o)),
            [(p, Err(e))] => format!("'{}' was not updated from the web and shows what it had. {e}", stem(p)),
            all => format!("{} of {} web tables updated.", good.len(), all.len()),
        };
        if went.len() > 1 {
            for (p, e) in went.iter().filter_map(|(p, o)| o.as_ref().err().map(|e| (p, e))) {
                line.push_str(&format!(" {}: {e}", stem(p)));
            }
        }
        self.status_message = line.clone();
        // the tab that asked reads its other files again too, and tells how it went
        if let Some(i) = refresh.and_then(|id| self.tab_position(id)) {
            self.refresh_files(i, Some(line));
        }
        let asked = refresh.and_then(|id| self.tab_position(id)).and_then(|i| self.tabs.get(i)).map(|t| t.source.files()).unwrap_or_default();
        let others: Vec<usize> = (0..self.tabs.len()).filter(|i| self.tabs.get(*i).is_some_and(|t| t.source.files().iter().any(|f| good.contains(f) && !asked.contains(f)))).collect();
        for i in others {
            self.refresh_tab_at(i, true, None);
        }
        self.web_note_updates(went);
    }

    /// "My web tables" tells how each went.
    pub(super) fn web_note_updates(&mut self, went: Vec<(PathBuf, Result<Outcome, String>)>) {
        let d = &mut self.shell6.web;
        d.updated.retain(|(p, _)| !went.iter().any(|(q, _)| q == p));
        d.updated.extend(went);
        d.list = None;
    }

    pub(crate) fn web_failed(&mut self, why: String) {
        self.status_message = why.clone();
        self.shell6.web.error = Some(why);
    }

    fn open_web_table(&mut self, path: &Path, nick: Option<String>) {
        self.show_opened_file();
        let title = stem(path);
        let source = TabSource::SingleFile { path: path.to_path_buf(), is_parquet: true, config: IngestionConfig::default() };
        let id = self.create_tab_from_source_with(title.clone(), source, Vec::new(), HashMap::new(), None);
        self.nickname_at_import(id, &title, nick);
    }

    /// The files of tab `at` that came from the web.
    pub(crate) fn web_files(&self, at: usize) -> Vec<PathBuf> {
        let files = self.tabs.get(at).map(|t| t.source.files()).unwrap_or_default();
        files.into_iter().filter(|f| saved::recipe_path(f).is_file()).collect()
    }
}
