//! The gallery's "Recipes" tab: the chart recipes of the app and the user's own, each with its picture; what the picked one needs; and the two ways
//! to bring one in (a file, or pasted text). The chosen recipe goes to "More charts and maps", where its columns are picked.

use super::gallery::{small, GalleryUi, Room};
use super::gallery_parts::{cards, note, put, Caption, Pic};
use super::model::Mc;
use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::charts_abc::ExtendedChartKind;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::recipes::library::{self, Entry, Home};
use micro_parquet::recipes::{read, RecipeInfo, Takes};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

pub mod words {
    pub const OPEN: &str = "Open a recipe file\u{2026}";
    pub const PASTE: &str = "Paste a recipe";
    pub const READING: &str = "Reading the recipes\u{2026}";
    pub const NONE_FOUND: &str = "No recipe has that in its name or description.";
    pub const SAFE: &str = "A recipe is a chart written as text (Vega or Vega-Lite, as in Deneb for Power BI). It is drawn inside the app: it can't use the internet, open files or run programs.";
    pub const STILL: &str = "It has parts that answer to the mouse. They are drawn as they are at the start.";
    pub const YOURS: &str = "Your own recipe";
    pub const DELETE: &str = "Delete";
    pub const PASTE_BOX: &str = "The recipe's text";
    pub const PASTE_HINT: &str = "Paste the whole text of the recipe here (it starts with {).";
}

/// Lines of the box a recipe is pasted in.
const PASTE_ROWS: usize = 18;
/// The recipes' paper is white in both themes, with the sample's ink (`#0F172A`, `#475569`).
const PAPER_INK: &str = "#0F172A";
const PAPER_INK2: &str = "#475569";

/// The window's state while it is open, and the recipes once read.
#[derive(Debug, Default)]
pub struct ChartRecipesUi {
    entries: Option<Vec<Entry>>,
    coming: Option<Receiver<Vec<Entry>>>,
    picked: Option<Home>,
    /// The text box of a pasted recipe is open.
    pasting: bool,
    pasted: String,
    message: Option<String>,
    /// The folder of the user's recipes, when a test has its own.
    pub folder: Option<PathBuf>,
}

impl ChartRecipesUi {
    fn dir(&self) -> PathBuf {
        self.folder.clone().unwrap_or_else(library::folder)
    }

    /// The recipes, read in the background the first time.
    fn load(&mut self, ctx: &egui::Context) {
        if self.entries.is_some() {
            return;
        }
        match &self.coming {
            None => {
                let (tx, rx) = channel();
                let (dir, ctx) = (self.dir(), ctx.clone());
                let started = std::thread::Builder::new().name("read recipes".into()).spawn(move || {
                    let _ = tx.send(library::own(&dir).into_iter().chain(library::bundled().iter().cloned()).collect());
                    ctx.request_repaint();
                });
                if started.is_ok() {
                    self.coming = Some(rx);
                } else {
                    self.entries = Some(Vec::new());
                }
            }
            Some(rx) => match rx.try_recv() {
                Ok(e) => {
                    self.entries = Some(e);
                    self.coming = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.entries = Some(Vec::new()),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            },
        }
    }

    /// Keeps a recipe among the user's own and picks it; one that can't be drawn is refused with what is missing.
    pub fn bring_in(&mut self, info: Result<RecipeInfo, String>) {
        let kept = info.and_then(|i| match i.refused() {
            Some(why) => Err(why),
            None => library::keep(&self.dir(), &i).map(|p| (p, i)),
        });
        match kept {
            Ok((path, info)) => {
                let entries = self.entries.get_or_insert_with(Vec::new);
                let home = Home::File(path);
                if !entries.iter().any(|e| e.home == home) {
                    entries.insert(0, Entry { home: home.clone(), info });
                }
                self.picked = Some(home);
                self.pasting = false;
                self.pasted.clear();
                self.message = None;
            }
            Err(e) => self.message = Some(e),
        }
    }

    /// How many there are, for the tab.
    pub fn count(&self) -> usize {
        self.entries.as_ref().map_or(library::bundled().len(), Vec::len)
    }

    /// Why no recipe can be used now.
    pub fn off(&self) -> Option<&'static str> {
        match (self.pasting, self.entry()) {
            (true, _) => self.pasted.trim().is_empty().then_some("Paste a recipe first."),
            (false, None) => Some("Click a recipe first."),
            _ => None,
        }
    }

    fn entry(&self) -> Option<&Entry> {
        let home = self.picked.as_ref()?;
        self.entries.as_ref()?.iter().find(|e| e.home == *home)
    }
}

/// The recipe's small picture, whole, on white: recipes are drawn for a white page.
fn picture(ui: &egui::Ui, room: egui::Rect, info: &RecipeInfo) {
    let c = super::shell_colours(ui.visuals().dark_mode);
    let side = (room.width().max(room.height()) * ui.ctx().pixels_per_point()).round() as u32;
    let Some(tex) = info.picture.as_ref().and_then(|p| crate::ui::chart_render::picture_at(ui.ctx(), p, side)) else {
        ui.painter().rect_filled(room, theme::GAL_THUMB_RADIUS, c.elevated);
        ui.painter().text(room.center(), egui::Align2::CENTER_CENTER, theme::ph::CHART_BAR, egui::FontId::proportional(theme::GAL_ICON_PT), c.accent);
        return;
    };
    ui.painter().rect_filled(room, theme::GAL_THUMB_RADIUS, egui::Color32::WHITE);
    let size = ui.ctx().tex_manager().read().meta(tex).map(|m| egui::vec2(m.resolution[0] as f32, m.resolution[1] as f32)).unwrap_or(egui::vec2(16.0, 9.0));
    let k = (room.width() / size.x).min(room.height() / size.y);
    ui.painter().image(tex, egui::Rect::from_center_size(room.center(), size * k), egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
}

/// What the picked recipe needs, under its picture.
fn details(ui: &mut egui::Ui, e: &Entry, m: &Mc) {
    let i = &e.info;
    let mut line = |t: &str, ink| {
        put(ui, t, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, ink, theme::DG_LINE);
    };
    line("Columns it needs", m.c.text2);
    for f in &i.fields {
        let kind = match f.takes {
            Takes::Any => "any column",
            Takes::Number => "a number",
            Takes::Date => "a date",
        };
        let about = if f.about.is_empty() { String::new() } else { format!(". {}", f.about) };
        line(&format!("{}: {kind}{}{about}", f.label, if f.optional { " (may be left out)" } else { "" }), m.c.text);
    }
    if i.every_row {
        line("It counts or averages by itself, so it is given the table's rows (10,000 at most).", m.c.muted);
    }
    if i.still {
        line(words::STILL, m.c.muted);
    }
    let mut by: Vec<String> = Vec::new();
    if matches!(e.home, Home::File(_)) {
        by.push(words::YOURS.to_string());
    }
    if !i.author.is_empty() {
        by.push(format!("By {}", i.author));
    }
    if !i.licence.is_empty() {
        by.push(format!("Licence: {}", i.licence));
    }
    if !by.is_empty() {
        line(&by.join(" \u{b7} "), m.c.muted);
    }
}

impl MicroParquetApp {
    /// The gallery's "Recipes" tab: the recipes with their pictures, and the picked one large with what it needs.
    pub(super) fn gallery_recipes(&mut self, l: &mut egui::Ui, r: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
        let m = room.m;
        let s = &mut self.shell6.chart_recipes;
        s.load(l.ctx());
        let (mut open_file, mut paste) = (false, false);
        let mut search = std::mem::take(&mut g.search);
        super::gallery::bar(l, &mut search, room, |ui, room| {
            open_file = small(ui, words::OPEN, room);
            paste = small(ui, words::PASTE, room);
        });
        g.search = search;
        let mut picked = None;
        egui::ScrollArea::vertical().id_salt(("dg_recipes", g.opened)).auto_shrink([false, false]).show(l, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::DG_LIST_TOP);
            let Some(entries) = &s.entries else {
                note(ui, words::READING, m);
                return;
            };
            let shown: Vec<&Entry> = entries.iter().filter(|e| super::gallery::found(&g.search, &[&e.info.name, &e.info.about, &e.info.author])).collect();
            if shown.is_empty() {
                note(ui, words::NONE_FOUND, m);
            }
            let caps: Vec<Caption> = shown.iter().map(|e| Caption { name: e.info.name.clone(), ..Default::default() }).collect();
            let on = shown.iter().position(|e| Some(&e.home) == s.picked.as_ref());
            let hit = cards(ui, 2, &Pic { shape: theme::DG_PIC, pad: theme::DG_PIC_PAD }, &caps, on, m, &mut room.rects, &mut |ui, i, r| picture(ui, r, &shown[i].info));
            picked = hit.one.map(|i| (shown[i].home.clone(), hit.twice));
            ui.add_space(theme::DG_SIDE - theme::DG_GAP);
        });
        if let Some((home, twice)) = picked {
            s.picked = Some(home);
            s.pasting = false;
            s.message = None;
            if twice {
                room.acts.push(super::gallery::Do::UseRecipe);
            }
        }
        if paste {
            s.pasting = !s.pasting;
            s.message = None;
        }
        // the first recipe is on show until another is picked
        if s.picked.is_none() {
            s.picked = s.entries.as_ref().and_then(|e| e.first()).map(|e| e.home.clone());
        }
        let mut delete = None;
        egui::ScrollArea::vertical().id_salt(("dg_recipe", g.opened)).auto_shrink([false, false]).show(r, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::DG_RIGHT_PAD.x as i8, theme::DG_RIGHT_PAD.y as i8)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                if let Some(e) = &s.message {
                    put(ui, e, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, m.bad, theme::DG_LINE);
                    ui.add_space(theme::DG_RIGHT_GAP);
                }
                if s.pasting {
                    let b = ui.add(egui::TextEdit::multiline(&mut s.pasted).hint_text(words::PASTE_HINT).code_editor().desired_rows(PASTE_ROWS).desired_width(f32::INFINITY));
                    room.rects.push((words::PASTE_BOX.into(), b.rect));
                    ui.add_space(theme::DG_RIGHT_GAP);
                    note(ui, words::SAFE, m);
                } else if let Some(e) = s.entry() {
                    let (ink, ink2) = (micro_parquet::designs::draw::colour(PAPER_INK), micro_parquet::designs::draw::colour(PAPER_INK2));
                    let round = egui::epaint::CornerRadiusF32::same(theme::DG_PAPER_RADIUS);
                    egui::Frame::new().fill(egui::Color32::WHITE).stroke(theme::line(m.c.border)).corner_radius(round).inner_margin(theme::DG_PAPER_PAD).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        put(ui, &e.info.name, theme::DG_SAY, theme::family_bold(), ink, theme::DG_SAY_LINE);
                        ui.add_space(theme::DG_SUB_TOP);
                        if !e.info.about.is_empty() {
                            put(ui, &e.info.about, theme::DG_SUB, egui::FontFamily::Proportional, ink2, theme::DG_LINE);
                        }
                        ui.add_space(theme::DG_SUB_BOTTOM);
                        let (at, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::DG_DRAWING_MIN), egui::Sense::hover());
                        picture(ui, at, &e.info);
                    });
                    ui.add_space(theme::DG_RIGHT_GAP);
                    details(ui, e, m);
                    if let Home::File(p) = &e.home {
                        ui.add_space(theme::DG_RIGHT_GAP);
                        if small(ui, words::DELETE, room) {
                            delete = Some(p.clone());
                        }
                    }
                    ui.add_space(theme::DG_RIGHT_GAP);
                    note(ui, words::SAFE, m);
                }
            });
        });
        if open_file {
            #[cfg(not(test))]
            if let Some(p) = rfd::FileDialog::new().add_filter("Chart recipe", &["json"]).pick_file() {
                s.bring_in(library::read_file(&p));
            }
        }
        if let Some(p) = delete {
            match library::remove(&s.dir(), &p) {
                Ok(()) => {
                    if let Some(e) = &mut s.entries {
                        e.retain(|e| e.home != Home::File(p.clone()));
                    }
                    s.picked = None;
                }
                Err(e) => s.message = Some(e),
            }
        }
    }

    /// "Use this recipe"; a pasted one is kept among the user's own first. True when the window closes.
    pub(super) fn gallery_use_recipe(&mut self) -> bool {
        let s = &mut self.shell6.chart_recipes;
        if s.pasting {
            let text = s.pasted.clone();
            s.bring_in(read(&text, "Pasted recipe"));
        }
        let Some(info) = s.entry().filter(|_| !s.pasting).map(|e| e.info.clone()) else { return false };
        self.use_recipe(&info);
        true
    }

    /// Puts the recipe on "More charts and maps", with the first columns that fit.
    pub(crate) fn use_recipe(&mut self, info: &RecipeInfo) {
        let c = &mut self.shell6.charts_abc;
        c.selected = ExtendedChartKind::Recipe;
        c.picks = micro_parquet::project::SavedExtendedChart { recipe: Some(info.as_use()), ..Default::default() };
        c.status = None;
        c.open = true;
        self.active_tool = ActiveToolModal::None;
        self.chart_builder_next = false;
        self.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
    }
}
