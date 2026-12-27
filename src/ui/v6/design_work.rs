//! What the design gallery and the Visuals page ask the engine for, away from the screen: what a table holds, and a design on a table or
//! on its sample. One thread answers; an answer is kept as long as the table and the picks stay as they are.

use crate::app::MicroParquetApp;
use eframe::egui;
use micro_parquet::charts::extended::{Drawing, ExtendedData};
use micro_parquet::designs::draw::DesignDrawing;
use micro_parquet::designs::fit::{self, Profile};
use micro_parquet::designs::gallery::{self, TableIn};
use micro_parquet::designs::{Design, DesignUse, LookKind};
use micro_parquet::models::TabSource;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Answers kept before the oldest go: the samples, and a page or two of the user's own.
const KEPT: usize = 400;

type Drawn = Result<Arc<DesignDrawing>, String>;

enum Answer {
    Profile(u64, Result<Arc<Profile>, String>),
    Drawing(u64, Drawn),
}

type Job = Box<dyn FnOnce() -> Answer + Send>;

#[derive(Default)]
pub struct DesignWork {
    worker: Option<(Sender<(Job, egui::Context)>, Receiver<Answer>)>,
    profiles: HashMap<u64, Option<Result<Arc<Profile>, String>>>,
    drawings: HashMap<u64, Option<Drawn>>,
    order: Vec<u64>,
    /// The columns a design takes of a table on its own, by table and design.
    fits: HashMap<(u64, String), Result<DesignUse, Vec<String>>>,
}

impl std::fmt::Debug for DesignWork {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DesignWork({} tables, {} drawings)", self.profiles.len(), self.drawings.len())
    }
}

fn hash(v: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn drawing_of(d: Result<ExtendedData, String>) -> Drawn {
    match d?.own {
        Some(Drawing::G(g)) => Ok(Arc::new(*g)),
        _ => Err("The design gave no drawing.".to_string()),
    }
}

impl DesignWork {
    /// Takes in what has been worked out since the last frame.
    pub fn take_answers(&mut self) {
        let Some((_, rx)) = &self.worker else { return };
        while let Ok(a) = rx.try_recv() {
            match a {
                Answer::Profile(k, p) => {
                    self.profiles.insert(k, Some(p));
                }
                Answer::Drawing(k, d) => {
                    self.drawings.insert(k, Some(d));
                }
            }
        }
    }

    /// Whether an answer is still on its way.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.profiles.values().any(Option::is_none) || self.drawings.values().any(Option::is_none)
    }

    fn send(&mut self, ctx: &egui::Context, job: Job) -> bool {
        if self.worker.is_none() {
            let (tx, jobs) = channel::<(Job, egui::Context)>();
            let (out, rx) = channel();
            let started = std::thread::Builder::new().name("design gallery".into()).spawn(move || {
                while let Ok((job, ctx)) = jobs.recv() {
                    if out.send(job()).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            if started.is_err() {
                return false;
            }
            self.worker = Some((tx, rx));
        }
        self.worker.as_ref().is_some_and(|(tx, _)| tx.send((job, ctx.clone())).is_ok())
    }

    /// What the table holds; `None` while it is read.
    pub fn profile(&mut self, ctx: &egui::Context, t: &TableIn) -> Option<Result<Arc<Profile>, String>> {
        if let Some(p) = self.profiles.get(&t.sig) {
            return p.clone();
        }
        self.profiles.insert(t.sig, None);
        let (key, table) = (t.sig, t.clone());
        if !self.send(ctx, Box::new(move || Answer::Profile(key, table.profile().map(Arc::new)))) {
            self.profiles.insert(key, Some(Err("The table could not be read. Close other programs to free memory, then try again.".to_string())));
        }
        None
    }

    /// The columns the app picks for the design, or what the table lacks; `None` while the table is read.
    pub fn fit(&mut self, ctx: &egui::Context, t: &TableIn, d: &Design) -> Option<Result<DesignUse, Vec<String>>> {
        let p = match self.profile(ctx, t)? {
            Ok(p) => p,
            Err(e) => return Some(Err(vec![e])),
        };
        Some(self.fits.entry((t.sig, d.id.clone())).or_insert_with(|| fit::pick(d, &p, &t.roles())).clone())
    }

    fn drawing(&mut self, ctx: &egui::Context, key: u64, work: impl FnOnce() -> Result<ExtendedData, String> + Send + 'static) -> Option<Drawn> {
        if let Some(d) = self.drawings.get(&key) {
            return d.clone();
        }
        if self.order.len() >= KEPT {
            let old = self.order.remove(0);
            self.drawings.remove(&old);
        }
        self.order.push(key);
        self.drawings.insert(key, None);
        if !self.send(ctx, Box::new(move || Answer::Drawing(key, drawing_of(work())))) {
            self.drawings.insert(key, Some(Err("The design could not be drawn. Close other programs to free memory, then try again.".to_string())));
        }
        None
    }

    /// The design on its sample.
    pub fn sample(&mut self, ctx: &egui::Context, d: &'static Design) -> Option<Drawn> {
        self.drawing(ctx, hash(("sample", &d.id)), move || gallery::sample(d))
    }

    /// The design on a table, in its look; `None` while it is worked out.
    pub fn on_table(&mut self, ctx: &egui::Context, t: &TableIn, u: &DesignUse) -> Option<Drawn> {
        // the look changes colours alone, not the numbers
        let plain = DesignUse { look: LookKind::App, ..u.clone() };
        let key = hash((t.sig, serde_json::to_string(&plain).unwrap_or_default()));
        let (table, look) = (t.clone(), u.look);
        let d = self.drawing(ctx, key, move || table.work_out(&plain))?;
        Some(d.map(|d| if d.look == look { d } else { Arc::new(d.in_look(look)) }))
    }
}

impl MicroParquetApp {
    /// The tables a design can read: the data tabs, without pivots, charts and tables whose file is gone.
    pub(crate) fn design_tables(&self) -> Vec<TableIn> {
        (0..self.tabs.len()).filter_map(|i| self.design_table(i)).collect()
    }

    pub(crate) fn design_table(&self, idx: usize) -> Option<TableIn> {
        let t = self.tabs.get(idx)?;
        if self.tab_is_pivot(idx) || self.chart_tabs.contains_key(&t.id) || matches!(t.source, TabSource::Unavailable { .. }) {
            return None;
        }
        let steps = t.steps[..t.exec_steps.min(t.steps.len())].to_vec();
        let sig = hash((t.id, t.total_rows, micro_parquet::tab_jobs::source_signature(&t.source, &steps), &t.control_col));
        Some(TableIn { tab: t.id, title: t.title.clone(), source: t.source.clone(), steps, temp_dir: self.paths.temp_dir.clone(), control: t.control_col.clone(), sig })
    }

    /// The table a chart of the project reads, by its project key.
    pub(crate) fn design_table_of(&self, key: &str) -> Option<TableIn> {
        self.design_table(self.dash_index_of_key(key)?)
    }
}
