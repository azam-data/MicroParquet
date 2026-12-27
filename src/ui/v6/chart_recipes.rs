//! The list of chart recipes: those of the app and the user's own, each with its picture; what the picked one needs; and the two ways
//! to bring one in (a file, or pasted text). The chosen recipe goes to "More charts and maps", where its columns are picked.

use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::charts_abc::ExtendedChartKind;
use crate::ui::theme;
use crate::ui::window_kit as kit;
use crate::ui::ModalOutcome;
use eframe::egui;
use micro_parquet::recipes::library::{self, Entry, Home};
use micro_parquet::recipes::{read, RecipeInfo, Takes};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};

pub mod words {
    pub const TITLE: &str = "Chart recipes";
    pub const NOTE: &str = "Opens under More charts, where you pick the columns.";
    pub const USE: &str = "Use this recipe";
    pub const OPEN: &str = "Open a recipe file\u{2026}";
    pub const PASTE: &str = "Paste a recipe";
    pub const READING: &str = "Reading the recipes\u{2026}";
    pub const NONE_FOUND: &str = "No recipe has that in its name or description.";
    pub const PICK: &str = "Click a recipe to see what it needs.";
    pub const SAFE: &str = "A recipe is a chart written as text (Vega or Vega-Lite, as in Deneb for Power BI). It is drawn inside the app: it can't use the internet, open files or run programs.";
    pub const STILL: &str = "It has parts that answer to the mouse. They are drawn as they are at the start.";
    pub const YOURS: &str = "Your own recipe";
    pub const DELETE: &str = "Delete";
    pub const PASTE_HINT: &str = "Paste the whole text of the recipe here (it starts with {).";
}

/// Where the last frame drew the window's controls and buttons, for the tests.
#[derive(Clone, Debug, Default)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Rects {
    pub controls: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
}

/// The window's state while it is open, and the recipes once read.
#[derive(Debug, Default)]
pub struct ChartRecipesUi {
    entries: Option<Vec<Entry>>,
    coming: Option<Receiver<Vec<Entry>>>,
    search: String,
    picked: Option<Home>,
    /// The text box of a pasted recipe is open.
    pasting: bool,
    pasted: String,
    message: Option<String>,
    /// The folder of the user's recipes, when a test has its own.
    pub folder: Option<PathBuf>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub rects: Rects,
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
                self.search.clear();
                self.pasting = false;
                self.pasted.clear();
                self.message = None;
            }
            Err(e) => self.message = Some(e),
        }
    }

    fn entry(&self) -> Option<&Entry> {
        let home = self.picked.as_ref()?;
        self.entries.as_ref()?.iter().find(|e| e.home == *home)
    }
}

fn card(ui: &mut egui::Ui, w: f32, e: &Entry, on: bool) -> egui::Response {
    let c = super::shell_colours(ui.visuals().dark_mode);
    let text_h = theme::TEXT_CONTROL * theme::GAL_LINE;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 2.0 * theme::GAL_CARD_PAD + theme::REC_THUMB_H + theme::GAL_THUMB_GAP + text_h), egui::Sense::click());
    let border = if on || resp.hovered() { c.accent } else { c.border };
    ui.painter().rect(rect, theme::GAL_CARD_RADIUS, c.surface, theme::line(border), egui::StrokeKind::Inside);
    let inner = rect.shrink(theme::GAL_CARD_PAD);
    let thumb = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), theme::REC_THUMB_H));
    picture(ui, thumb, &e.info);
    let mut job = egui::text::LayoutJob::single_section(e.info.name.clone(), egui::TextFormat { font_id: egui::FontId::new(theme::TEXT_CONTROL, theme::family_medium()), color: c.text, ..Default::default() });
    job.wrap = egui::text::TextWrapping { max_width: inner.width(), max_rows: 1, break_anywhere: true, overflow_character: Some('\u{2026}') };
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(egui::pos2(inner.left(), thumb.bottom() + theme::GAL_THUMB_GAP), g, c.text);
    resp.on_hover_text(&e.info.name)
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

/// What the picked recipe is and what it needs.
fn details(ui: &mut egui::Ui, e: &Entry) {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    let i = &e.info;
    let small = |t: String| egui::RichText::new(t).size(theme::AC_SMALL).color(tk.muted);
    ui.label(theme::semibold(&i.name).size(theme::AC_TEXT).color(tk.ink));
    if i.picture.is_some() {
        let room = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::REC_PICTURE_H), egui::Sense::hover()).0;
        picture(ui, room, i);
    }
    if !i.about.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(&i.about).size(theme::AC_TEXT)).wrap());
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
        ui.add(egui::Label::new(small(by.join(" \u{b7} "))).wrap());
    }
    kit::gap(ui);
    kit::label(ui, "Columns it needs");
    for f in &i.fields {
        let kind = match f.takes {
            Takes::Any => "any column",
            Takes::Number => "a number",
            Takes::Date => "a date",
        };
        let about = if f.about.is_empty() { String::new() } else { format!(". {}", f.about) };
        ui.add(egui::Label::new(egui::RichText::new(format!("{}: {kind}{}{about}", f.label, if f.optional { " (may be left out)" } else { "" })).size(theme::AC_TEXT)).wrap());
    }
    if i.every_row {
        kit::note(ui, "It counts or averages by itself, so it is given the table's rows (10,000 at most).");
    }
    if i.still {
        kit::note(ui, words::STILL);
    }
}

impl MicroParquetApp {
    pub(crate) fn render_chart_recipes_modal(&mut self, ctx: &egui::Context) -> ModalOutcome {
        let s = &mut self.shell6.chart_recipes;
        s.load(ctx);
        let mut open = true;
        let mut rects = Rects::default();
        let mut picked = None;
        let mut use_now = false;
        let mut open_file = false;
        let mut delete = None;
        let (mut main, mut cancel) = (false, false);
        let mut foot = Vec::new();
        // what each part of the window drew, put together afterwards
        let was_pasting = s.pasting;
        let mut paste_pressed = false;
        let mut right_rects = Rects::default();
        theme::modal(words::TITLE).large().open(&mut open).show(ctx, |d| {
            let chosen = s.entry().cloned();
            let entries = &s.entries;
            let (search, pasted) = (&mut s.search, &mut s.pasted);
            let message = s.message.clone();
            d.split(
                Some(theme::REC_LIST_W),
                true,
                |ui| {
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::TextEdit::singleline(search).hint_text("Search").desired_width(theme::REC_SEARCH_W));
                        rects.controls.push(("Search".into(), r.rect));
                        let b = kit::small_button(ui, words::OPEN, true, "");
                        rects.buttons.push((words::OPEN.into(), b.rect));
                        open_file = b.clicked();
                        let b = kit::small_button(ui, words::PASTE, true, "");
                        rects.buttons.push((words::PASTE.into(), b.rect));
                        paste_pressed = b.clicked();
                    });
                    kit::gap(ui);
                    let Some(entries) = entries else {
                        kit::empty(ui, words::READING);
                        return;
                    };
                    let want = search.trim().to_lowercase();
                    let shown: Vec<&Entry> = entries.iter().filter(|e| want.is_empty() || format!("{} {} {}", e.info.name, e.info.about, e.info.author).to_lowercase().contains(&want)).collect();
                    if shown.is_empty() {
                        kit::empty(ui, words::NONE_FOUND);
                    }
                    let cols = theme::REC_COLS;
                    let w = ((ui.available_width() - (cols as f32 - 1.0) * theme::GAL_GAP) / cols as f32).floor();
                    for row in shown.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = theme::GAL_GAP;
                            for e in row {
                                let r = card(ui, w, e, chosen.as_ref().is_some_and(|c| c.home == e.home));
                                rects.controls.push((e.info.name.clone(), r.rect));
                                use_now |= r.double_clicked();
                                if r.clicked() {
                                    picked = Some(e.home.clone());
                                }
                            }
                        });
                    }
                },
                |ui| {
                    if let Some(m) = &message {
                        kit::strip(ui, kit::Tone::Stopped, m);
                        kit::gap(ui);
                    }
                    if was_pasting {
                        kit::label(ui, words::PASTE);
                        let r = ui.add(egui::TextEdit::multiline(pasted).hint_text(words::PASTE_HINT).code_editor().desired_rows(18).desired_width(f32::INFINITY));
                        right_rects.controls.push((words::PASTE.into(), r.rect));
                    } else if let Some(e) = &chosen {
                        details(ui, e);
                        if let Home::File(p) = &e.home {
                            kit::gap(ui);
                            let b = kit::small_button(ui, words::DELETE, true, "");
                            right_rects.buttons.push((words::DELETE.into(), b.rect));
                            if b.on_hover_text("Takes it out of this list. Charts made with it keep working.").clicked() {
                                delete = Some(p.clone());
                            }
                        }
                    } else {
                        kit::note(ui, words::PICK);
                        kit::note(ui, words::SAFE);
                    }
                },
            );
            let problem = match (was_pasting, &chosen) {
                (true, _) => pasted.trim().is_empty().then_some("Paste a recipe first."),
                (false, None) => Some("Click a recipe first."),
                _ => None,
            };
            d.footer_note(words::NOTE, |ui| {
                let r = ui.add_enabled_ui(problem.is_none(), |ui| theme::primary_button(ui, words::USE)).inner;
                foot.push((words::USE.to_string(), r.rect));
                main = r.on_disabled_hover_text(problem.unwrap_or_default()).clicked();
                cancel = ui.button(kit::words::CANCEL).clicked();
            });
        });
        rects.controls.append(&mut right_rects.controls);
        rects.buttons.append(&mut right_rects.buttons);
        rects.buttons.append(&mut foot);
        if paste_pressed {
            s.pasting = !s.pasting;
            s.message = None;
        }
        s.rects = rects;
        if let Some(h) = picked {
            s.picked = Some(h);
            s.pasting = false;
            s.message = None;
        }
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
        if (main || use_now) && s.pasting {
            let text = s.pasted.clone();
            s.bring_in(read(&text, "Pasted recipe"));
        }
        if main || use_now {
            if let Some(info) = s.entry().filter(|_| !s.pasting).map(|e| e.info.clone()) {
                self.use_recipe(&info);
                return ModalOutcome { close: true, step: None };
            }
        }
        ModalOutcome { close: !open || cancel, step: None }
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
