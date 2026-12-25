//! The Sources and next month page: every outside file a saved project reads (its data files, and the pictures and the
//! report logo read from a file), where each is now, and where next month's file is. The page changes nothing itself: it
//! hands the project, with next month's places, to the one way a project opens, so every table, pivot, measure, KPI card,
//! visual, dashboard and report is worked out again from the new files. A file that is not there, is not the same kind, or
//! lacks a column the project uses stops the update with a plain reason; nothing is defaulted.

use crate::dashboard::{DashItemKind, ImageSpec};
use crate::models::IngestionConfig;
use crate::project::{file_uses, locate, read_check, Project, Recipe};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What a row of the page is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A data file (CSV or Parquet) that tables are built from.
    Data,
    /// A picture of a dashboard, or the report's logo, read from a file.
    Picture,
}

/// Where a picture sits in the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureAt {
    Dashboard { page: String, item: String },
    ReportLogo,
    /// The logo of a deck of the Slides page.
    DeckLogo { deck: String },
    /// A picture on a slide.
    Slide { item: String },
}

/// The result of checking next month's place of one row.
#[derive(Clone, Debug, PartialEq)]
pub enum Check {
    /// Next month's place is this month's: the file is read again as it is.
    Same,
    /// The file is there and fits ("All 12 columns are there").
    Ready(String),
    /// Why the file cannot be used.
    Problem(String),
}

/// One outside file of the project.
#[derive(Clone, Debug)]
pub struct Row {
    pub kind: Kind,
    /// The file's name now ("Loans_Nov.csv").
    pub name: String,
    /// The path the project saved (data files), by which the opening reads the new place.
    pub saved_path: String,
    /// Where the file is read from now.
    pub now: PathBuf,
    /// Next month's place, as typed (starts as this month's).
    pub next: String,
    /// The tables (or the dashboard page, the report) that read it.
    pub used_by: Vec<String>,
    pub is_parquet: bool,
    pub config: IngestionConfig,
    /// The columns the project reads from it.
    pub columns: Vec<String>,
    pub picture: Option<PictureAt>,
}

impl Row {
    /// Next month's place differs from this month's.
    pub fn changed(&self, project_dir: &Path) -> bool {
        resolve(&self.next, project_dir).is_some_and(|p| p != self.now)
    }
}

/// `text` as a path: trimmed, and below the project's folder when it is not a full path. `None` when nothing is typed.
pub fn resolve(text: &str, project_dir: &Path) -> Option<PathBuf> {
    let t = text.trim().trim_matches('"');
    if t.is_empty() {
        return None;
    }
    let p = PathBuf::from(t);
    Some(if p.is_absolute() { p } else { project_dir.join(p) })
}

/// The rows of the page: data files in the order the tables first read them, then the pictures that came from a file.
pub fn rows(project: &Project, project_dir: &Path) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let none = BTreeMap::new();
    for tab in &project.tabs {
        for (sf, is_parquet, config) in file_uses(tab) {
            if let Some(r) = out.iter_mut().find(|r| r.kind == Kind::Data && r.saved_path == sf.file.path) {
                if !r.used_by.contains(&tab.title) {
                    r.used_by.push(tab.title.clone());
                }
                for c in &sf.columns {
                    if !r.columns.contains(c) {
                        r.columns.push(c.clone());
                    }
                }
                continue;
            }
            let (now, _) = locate(&sf.file, project_dir, &none);
            out.push(Row {
                kind: Kind::Data,
                name: if sf.file.name.is_empty() { file_name(&now) } else { sf.file.name.clone() },
                saved_path: sf.file.path.clone(),
                next: now.display().to_string(),
                now,
                used_by: vec![tab.title.clone()],
                is_parquet,
                config: config.clone(),
                columns: sf.columns.clone(),
                picture: None,
            });
        }
    }
    let mut picture = |spec: &ImageSpec, at: PictureAt, used: String| {
        if spec.file.trim().is_empty() {
            return; // a picture pasted or picked before G3f: the project does not know its file
        }
        let now = resolve(&spec.file, project_dir).unwrap_or_default();
        out.push(Row { kind: Kind::Picture, name: file_name(&now), saved_path: spec.file.clone(), next: spec.file.clone(), now, used_by: vec![used], is_parquet: false, config: IngestionConfig::default(), columns: Vec::new(), picture: Some(at) });
    };
    if let Some(d) = &project.dashboard {
        for page in &d.pages {
            for item in &page.items {
                if let DashItemKind::Image(spec) = &item.kind {
                    picture(spec, PictureAt::Dashboard { page: page.id.clone(), item: item.id.clone() }, format!("Dashboard page {}", page.title));
                }
            }
        }
    }
    if let Some(spec) = project.report_design.as_ref().and_then(|r| r.logo.as_ref()) {
        picture(spec, PictureAt::ReportLogo, "Report logo".to_string());
    }
    for d in &project.slides.decks {
        if let Some(spec) = &d.logo {
            picture(spec, PictureAt::DeckLogo { deck: d.id.clone() }, format!("Logo of the deck {}", d.name));
        }
        for s in &d.slides {
            for (_, it) in s.items() {
                if let crate::slides::What::Item(DashItemKind::Image(spec)) = &it.what {
                    picture(spec, PictureAt::Slide { item: it.id.clone() }, format!("Deck {}", d.name));
                }
            }
        }
    }
    out
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.display().to_string())
}

/// Changes `find` to `with` in next month's place of every row ("Nov-2026" to "Dec-2026"). Gives how many rows changed.
pub fn replace_in_all(rows: &mut [Row], find: &str, with: &str) -> Result<usize, String> {
    if find.is_empty() {
        return Err("Type the words to change in every path, such as Nov-2026.".to_string());
    }
    let mut n = 0;
    for r in rows.iter_mut() {
        if r.next.contains(find) {
            r.next = r.next.replace(find, with);
            n += 1;
        }
    }
    Ok(n)
}

/// Checks next month's place of `row`: there, the same kind of file, and every column the project uses (a picture: it reads).
pub fn check(row: &Row, project_dir: &Path) -> Check {
    let Some(path) = resolve(&row.next, project_dir) else {
        return Check::Problem("Type next month's file, or leave this month's.".to_string());
    };
    if !path.is_file() {
        return Check::Problem(format!("Not found: {}", path.display()));
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match row.kind {
        Kind::Data => {
            if row.is_parquet && ext != "parquet" {
                return Check::Problem("This month's file is a Parquet file; next month's must be one too.".to_string());
            }
            if !row.is_parquet && ext == "parquet" {
                return Check::Problem("This month's file is a CSV file; next month's must be one too.".to_string());
            }
            match read_check(&path, &file_name(&path), &row.columns, row.is_parquet, &row.config) {
                Err(e) => Check::Problem(capital(&e)),
                Ok(_) if path == row.now => Check::Same,
                Ok(_) => Check::Ready(format!("All {} {} the project uses are there", row.columns.len(), if row.columns.len() == 1 { "column" } else { "columns" })),
            }
        }
        Kind::Picture => match ImageSpec::from_file(&path) {
            Err(e) => Check::Problem(format!("{:#}", e)),
            Ok(_) if path == row.now => Check::Same,
            Ok(s) => Check::Ready(format!("Picture reads ({} \u{00d7} {} px)", s.w, s.h)),
        },
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// One file the update changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub kind: Kind,
    pub from: PathBuf,
    pub to: PathBuf,
}

/// What "Update all" opens: the project with next month's pictures in it, and the new places of its data files.
#[derive(Clone, Debug)]
pub struct Plan {
    pub project: Project,
    /// Saved path → next month's file, for the opening.
    pub relinks: BTreeMap<String, PathBuf>,
    pub changes: Vec<Change>,
}

/// Checks every row and, when all fit and at least one file changes, gives what to open. Otherwise the reasons, one per file.
pub fn plan(project: &Project, project_dir: &Path, rows: &[Row]) -> Result<Plan, Vec<String>> {
    let mut problems = Vec::new();
    for r in rows {
        if let Check::Problem(p) = check(r, project_dir) {
            problems.push(format!("{}: {}", r.name, p));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut out = Plan { project: project.clone(), relinks: BTreeMap::new(), changes: Vec::new() };
    for r in rows.iter().filter(|r| r.changed(project_dir)) {
        let Some(to) = resolve(&r.next, project_dir) else { continue };
        match (&r.kind, &r.picture) {
            (Kind::Data, _) => {
                out.relinks.insert(r.saved_path.clone(), to.clone());
            }
            (Kind::Picture, Some(at)) => {
                let mut spec = ImageSpec::from_file(&to).map_err(|e| vec![format!("{}: {:#}", r.name, e)])?;
                spec.file = r.next.trim().to_string();
                put_picture(&mut out.project, at, spec);
            }
            (Kind::Picture, None) => continue,
        }
        out.changes.push(Change { kind: r.kind, from: r.now.clone(), to });
    }
    if out.changes.is_empty() {
        return Err(vec!["Nothing to update: every file is this month's. Type or browse to next month's files first.".to_string()]);
    }
    Ok(out)
}

fn put_picture(project: &mut Project, at: &PictureAt, spec: ImageSpec) {
    match at {
        PictureAt::Dashboard { page, item } => {
            let found = project.dashboard.as_mut().and_then(|d| d.pages.iter_mut().find(|p| &p.id == page)).and_then(|p| p.items.iter_mut().find(|i| &i.id == item));
            if let Some(i) = found {
                i.kind = DashItemKind::Image(spec);
            }
        }
        PictureAt::ReportLogo => {
            if let Some(r) = project.report_design.as_mut() {
                r.logo = Some(spec);
            }
        }
        PictureAt::DeckLogo { deck } => {
            if let Some(d) = project.slides.decks.iter_mut().find(|d| &d.id == deck) {
                d.logo = Some(spec);
            }
        }
        PictureAt::Slide { item } => {
            let found = project.slides.decks.iter_mut().flat_map(|d| d.slides.iter_mut()).flat_map(|s| s.items.iter_mut().flatten()).find(|i| &i.id == item);
            if let Some(i) = found {
                i.what = crate::slides::What::Item(DashItemKind::Image(spec));
            }
        }
    }
}

/// What the project works out again from its tables, for the confirmation: ("Tables and pivots", 7), ("Charts", 4), ...
/// Only the kinds the project has are listed.
pub fn worked_out_again(project: &Project) -> Vec<(&'static str, usize)> {
    let tables = project.tabs.iter().filter(|t| !matches!(t.recipe, Recipe::Chart(_))).count();
    let charts = project.tabs.len() - tables;
    let measures = project.model.measures.len() + project.model.formula_measures.len();
    let (pages, cards) = project.dashboard.as_ref().map(|d| (d.pages.len(), d.pages.iter().map(|p| p.items.len()).sum())).unwrap_or((0, 0));
    let blocks = project.report_design.as_ref().map(|r| r.blocks.len()).unwrap_or(0);
    // a frozen deck keeps its numbers
    let slides = project.slides.decks.iter().filter(|d| d.frozen.is_none()).map(|d| d.slides.len()).sum();
    [("Tables and pivots", tables), ("Charts", charts), ("Measures", measures), ("Dashboard pages", pages), ("Dashboard cards", cards), ("Report blocks", blocks), ("Slides", slides)].into_iter().filter(|(_, n)| *n > 0).collect()
}

/// A table's size before and after, for the confirmation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Count {
    pub title: String,
    pub rows: Option<usize>,
    /// The control column's total, when the table has one.
    pub total: Option<f64>,
}
