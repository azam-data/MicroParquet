//! The three windows of the Slides page, as its sample draws them: "Build slides from the dashboard", "Check slides" and "Save the deck".

use super::model::{colours, galley, Mc};
use super::slides::{Act, SlidesPageUi};
use super::slides_numbers::{DeckView, SlidesWork};
use super::slides_panel::{cap, lab, note_box, para, radio, seg_row, tick};
use crate::ui::prelude::*;
use std::collections::BTreeSet;
use micro_parquet::dashboard::DashItem;
use micro_parquet::slides::draft::{build, Build, BuildStyle};
use micro_parquet::slides::{self as deck, checks, scene, Deck, SlideBook, SlideItem};

pub mod words {
    pub const BUILD: &str = "Build slides from the dashboard";
    pub const HOW: &str = "How";
    pub const LIKE: (&str, &str) = ("Like the dashboard", "KPI cards and charts together, fewer slides");
    pub const EACH: (&str, &str) = ("One item per slide", "Large charts for a meeting room screen");
    pub const COVER: &str = "Start with a title slide";
    pub const PREVIEW: &str = "Preview";
    pub const TICK_ONE: &str = "Tick at least one item.";
    pub const NO_DASHBOARD: &str = "This dashboard page has no items yet. Add charts, tables or KPI cards to it first.";
    pub const NEW_DECK: &str = "Makes a new deck";
    pub const AFTER: &str = "Goes after the slides you have now";
    pub const CANCEL: &str = "Cancel";
    pub const CLOSE: &str = "Close";
    pub const CHECK: &str = "Check slides";
    pub const TOTALS: &str = "Table rows and their totals on the slides";
    pub const SAME: &str = "Same \u{2713}";
    pub const DIFFERENT: &str = "Different \u{e4e0}";
    pub const LOOK: &str = "Look at it";
    pub const INFO: &str = "For your information";
    pub const SHOW: &str = "Show";
    pub const ALL_GOOD: &str = "Every slide has a title and no empty space, and all text fits.";
    pub const SAVE: &str = "Save the deck";
    pub const FILE_TYPE: &str = "File type";
    pub const TYPES: [&str; 2] = ["PowerPoint", "PDF"];
    pub const FILE_NAME: &str = "File name";
    pub const NOTES: &str = "Put in the speaker notes";
    pub const PDF: &str = "A PDF looks the same on every computer and cannot be edited.";
    pub const SAVE_PPTX: &str = "Save PowerPoint file";
    pub const SAVE_PDF: &str = "Save PDF";
    pub const NO_SLIDES: &str = "Add a slide first";
    pub const NONE_IN: &str = "Every slide is left out of the file.";
    pub const NO_NAME: &str = "Type a file name first.";
    pub const WAIT: &str = "Some numbers are still being worked out. Save again in a moment.";

    pub fn from_page(n: usize, name: &str) -> String {
        format!("From page {n}, {name}")
    }

    pub fn count(n: usize, one: &str) -> String {
        format!("{n} {one}{}", if n == 1 { "" } else { "s" })
    }

    pub fn add(n: usize) -> String {
        format!("Add {}", count(n, "slide"))
    }

    pub fn added(n: usize) -> String {
        format!("{} added", count(n, "slide"))
    }

    pub fn as_of(date: &str) -> String {
        format!("Position as of {date}")
    }

    pub fn editable(charts: usize, tables: usize) -> String {
        format!("{} and {} stay editable in PowerPoint. A Python chart goes in as a picture.", count(charts, "chart"), count(tables, "table"))
    }

    pub fn to_look(n: usize) -> String {
        format!("{} to look at first.", count(n, "point"))
    }

    pub fn in_file(n: usize) -> String {
        format!("{} in the file", count(n, "slide"))
    }
}

#[derive(Debug)]
pub enum Window {
    Build(Box<BuildWin>),
    Check,
    Save(SaveWin),
}

/// "Build slides from the dashboard".
#[derive(Debug, Default)]
pub struct BuildWin {
    pub new_deck: bool,
    pub style: BuildStyle,
    pub cover: bool,
    /// The items without a tick, by dashboard item id.
    pub off: BTreeSet<String>,
    /// The slides as they would be added, in a deck of their own, and what they were made from.
    draft: SlideBook,
    made_of: u64,
    work: SlidesWork,
}

/// "Save the deck".
#[derive(Debug, Default)]
pub struct SaveWin {
    pub pdf: bool,
    pub name: String,
    pub notes: bool,
}

/// The as-of month of a file name: "Dec 2026" of "18 Dec 2026"; nothing when the date is not known.
fn month_of(as_of: &str) -> Option<String> {
    let d = micro_parquet::model_calendar::parse_date(as_of).ok()?;
    micro_parquet::model_calendar::long_date(d).split_once(' ').map(|(_, m)| m.to_string())
}

impl MicroParquetApp {
    pub(crate) fn slides_open_build(&mut self, new_deck: bool) {
        if self.shell6.mode.is_read_only() {
            self.status_message = super::slides::words::READ_ONLY.to_string();
            return;
        }
        self.shell6.slides_page.window = Some(Window::Build(Box::new(BuildWin { new_deck, cover: true, ..Default::default() })));
    }

    pub(crate) fn slides_open_save(&mut self) {
        let Some(d) = self.shell6.slides.deck().filter(|d| !d.slides.is_empty()) else {
            self.status_message = words::NO_SLIDES.to_string();
            return;
        };
        let as_of = d.frozen.as_ref().map_or(self.shell6.slides_page.work.view.as_of.as_str(), |f| f.as_of.as_str());
        let name = [Some(d.name.clone()), month_of(as_of)].into_iter().flatten().collect::<Vec<_>>().join(" ");
        self.shell6.slides_page.window = Some(Window::Save(SaveWin { pdf: false, name, notes: true }));
    }

    pub(crate) fn slides_windows(&mut self, ctx: &egui::Context, book: &SlideBook, acts: &mut Vec<Act>) {
        let Some(w) = self.shell6.slides_page.window.take() else { return };
        let m = colours(self.dark_mode);
        let mut rects = Vec::new();
        let kept = match w {
            Window::Build(b) => self.slides_build_window(ctx, book, b, &m, &mut rects),
            Window::Check => self.slides_check_window(ctx, book, &m, acts, &mut rects),
            Window::Save(s) => self.slides_save_window(ctx, book, s, &m, acts, &mut rects),
        };
        self.shell6.slides_page.rects.extend(rects);
        self.shell6.slides_page.window = kept;
    }

    /// The items of the dashboard page that is open, with their names.
    fn slides_dash_items(&self) -> (String, Vec<(DashItem, String)>) {
        let Some((n, page)) = self.project.dashboard.as_ref().and_then(|d| {
            let i = self.dashboard_ui.page.min(d.pages.len().saturating_sub(1));
            Some((i + 1, d.pages.get(i)?))
        }) else {
            return (words::from_page(1, "Dashboard"), Vec::new());
        };
        let items = page.items.iter().filter_map(|i| Some((i.clone(), self.slides_dash_name(i)?))).collect();
        (words::from_page(n, &page.title), items)
    }

    /// Makes the slides of the Build window again when a choice or the dashboard changed.
    fn slides_draft(&self, book: &SlideBook, b: &mut BuildWin, items: &[(DashItem, String)]) {
        use std::hash::{Hash, Hasher};
        let as_of = self.report_as_of_text().unwrap_or_default();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (b.style == BuildStyle::OneEach, b.cover, &b.off, &as_of, &self.project.name, book.next_id, format!("{items:?}")).hash(&mut h);
        let made_of = h.finish();
        if b.made_of == made_of {
            return;
        }
        b.made_of = made_of;
        // the deck they go into gives them its look; the ids go on from the book's, so the numbers are there when they are added
        let mut draft = SlideBook { next_id: book.next_id, ..Default::default() };
        match book.deck().filter(|_| !b.new_deck) {
            Some(d) => draft.decks.push(Deck { slides: Vec::new(), frozen: None, ..d.clone() }),
            None => {
                draft.add_deck(deck::words::FROM_DASHBOARD);
                if let Some(d) = draft.deck_mut() {
                    d.show_logo = self.shell6.report.logo.is_some();
                    d.logo = self.shell6.report.logo.clone();
                }
            }
        }
        let picked: Vec<(&DashItem, String)> = items.iter().filter(|(i, _)| !b.off.contains(&i.id)).map(|(i, n)| (i, n.clone())).collect();
        let cover = b.cover.then(|| (self.project.name.replace('_', " "), if as_of.is_empty() { String::new() } else { words::as_of(&as_of) }));
        let slides = build(&mut draft, &Build { style: b.style, cover, items: picked });
        draft.insert(None, slides);
        b.draft = draft;
    }

    fn slides_build_window(&mut self, ctx: &egui::Context, book: &SlideBook, mut b: Box<BuildWin>, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<Window> {
        let (from, items) = self.slides_dash_items();
        self.slides_draft(book, &mut b, &items);
        // the preview's numbers are kept apart from the open deck's
        std::mem::swap(&mut self.shell6.slides_page.work, &mut b.work);
        self.slides_tick(&b.draft, ctx);
        let n = b.draft.deck().map_or(0, |d| d.slides.len());
        let (mut open, mut cancel, mut go) = (true, false, false);
        theme::modal(words::BUILD).medium().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                two_sides(ui, theme::SLD_WIN_BODY_BUILD, |ui, left| {
                    if left {
                        cap(ui, words::HOW, m);
                        for (i, (style, (label, under))) in [(BuildStyle::LikeDashboard, words::LIKE), (BuildStyle::OneEach, words::EACH)].into_iter().enumerate() {
                            if radio(ui, ("build", i), label, Some(under), b.style == style, m, rects) {
                                b.style = style;
                            }
                            ui.add_space(if i == 0 { theme::SLD_TICK_GAP } else { theme::SLD_SIDE_GAP });
                        }
                        cap(ui, &from, m);
                        if items.is_empty() {
                            note_box(ui, words::NO_DASHBOARD, None, m);
                        }
                        for (i, (item, name)) in items.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(theme::SLD_LIST_GAP);
                            }
                            let on = !b.off.contains(&item.id);
                            if tick(ui, ("build", &item.id), name, on, m, rects) {
                                if on {
                                    b.off.insert(item.id.clone());
                                } else {
                                    b.off.remove(&item.id);
                                }
                            }
                        }
                        ui.add_space(theme::SLD_SIDE_GAP);
                        if tick(ui, "build_cover", words::COVER, b.cover, m, rects) {
                            b.cover = !b.cover;
                        }
                    } else {
                        cap(ui, words::PREVIEW, m);
                        match b.draft.deck().filter(|d| !d.slides.is_empty()) {
                            Some(d) => {
                                let list: Vec<(usize, usize)> = (0..d.slides.len()).map(|i| (i, 0)).collect();
                                self.slides_preview(ui, d, &list, m);
                            }
                            None => {
                                let r = preview_box(ui, m);
                                let g = para(ui, words::TICK_ONE, theme::SLD_TEXT, egui::FontFamily::Proportional, m.c.muted, r.width());
                                ui.painter().galley(r.min, g, m.c.muted);
                            }
                        }
                    }
                })
            });
            d.footer_note(if b.new_deck { words::NEW_DECK } else { words::AFTER }, |ui| {
                go = crate::ui::window_kit::main_button(ui, &words::add(n), (n == 0).then_some(words::TICK_ONE));
                cancel = ui.button(words::CANCEL).clicked();
            });
        });
        std::mem::swap(&mut self.shell6.slides_page.work, &mut b.work);
        if go {
            // (the decks are lent to the page while it is drawn: the slides go in right after)
            self.shell6.slides_page.adding = Some((b.new_deck, std::mem::take(&mut b.draft)));
        }
        (open && !cancel && !go).then_some(Window::Build(b))
    }

    /// Puts the slides of the Build window into the open deck, or into a new one: one undo step.
    pub(crate) fn slides_add_built(&mut self) {
        let Some((new_deck, mut draft)) = self.shell6.slides_page.adding.take() else { return };
        let Some(mut made) = (!draft.decks.is_empty()).then(|| draft.decks.remove(0)) else { return };
        self.slides_edit("Build slides from the dashboard", |b, p| {
            let slides = std::mem::take(&mut made.slides);
            let n = slides.len();
            if new_deck || b.decks.is_empty() {
                b.add_deck(deck::words::FROM_DASHBOARD);
                if let Some(d) = b.deck_mut() {
                    (d.logo, d.show_logo) = (made.logo.take(), made.show_logo);
                }
            }
            // the ids of the draft are used up
            b.next_id = b.next_id.max(draft.next_id);
            p.cur = b.deck().map_or(0, |d| d.slides.len());
            p.sel = None;
            b.insert(None, slides);
            Some(words::added(n))
        });
    }

    fn slides_check_window(&mut self, ctx: &egui::Context, book: &SlideBook, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) -> Option<Window> {
        let d = book.deck()?;
        let view = self.shell6.slides_page.work.view.clone();
        let (points, sums) = checked(d, &view);
        let (mut open, mut close, mut save, mut show) = (true, false, false, None);
        theme::modal(words::CHECK).small().open(&mut open).show(ctx, |w| {
            w.body(|ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = theme::SLD_TICK_GAP;
                if let Some(same) = sums {
                    line_box(ui, words::TOTALS, Some((if same { words::SAME } else { words::DIFFERENT }, if same { m.c.text } else { theme::warning(ui) })), true, None, m, rects);
                }
                for p in &points {
                    let n = view.first.get(p.slide).copied().unwrap_or(p.slide + 1);
                    let state = if p.bad { (words::LOOK, theme::warning(ui)) } else { (words::INFO, m.c.muted) };
                    if line_box(ui, &format!("Slide {n} {}", p.text), Some(state), false, Some(p.slide), m, rects) {
                        show = Some(p.slide);
                    }
                }
                if points.iter().all(|p| !p.bad) {
                    line_box(ui, words::ALL_GOOD, None, false, None, m, rects);
                }
            });
            w.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    save = theme::primary_button(ui, super::slides::words::SAVE).clicked();
                    close = ui.button(words::CLOSE).clicked();
                })
            });
        });
        if save {
            acts.push(Act::Save);
        }
        if let Some(i) = show {
            acts.push(Act::Go(i));
        }
        (open && !close && !save && show.is_none()).then_some(Window::Check)
    }

    fn slides_save_window(&mut self, ctx: &egui::Context, book: &SlideBook, mut s: SaveWin, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) -> Option<Window> {
        let d = book.deck()?;
        let view = self.shell6.slides_page.work.view.clone();
        let bad = checked(d, &view).0.iter().filter(|p| p.bad).count();
        let (charts, tables) = editable(d);
        let (mut open, mut cancel, mut go, mut check) = (true, false, false, false);
        let problem = if view.out.is_empty() { Some(words::NONE_IN) } else { s.name.trim().is_empty().then_some(words::NO_NAME) };
        theme::modal(words::SAVE).medium().open(&mut open).show(ctx, |w| {
            w.body(|ui| {
                two_sides(ui, theme::SLD_WIN_BODY_SAVE, |ui, left| {
                    if !left {
                        cap(ui, &words::in_file(view.out.len()), m);
                        self.slides_preview(ui, d, &view.out, m);
                        return;
                    }
                    lab(ui, words::FILE_TYPE, m);
                    if let Some(i) = seg_row(ui, "slides_file_type", &[(words::TYPES[0], !s.pdf), (words::TYPES[1], s.pdf)], m, rects) {
                        s.pdf = i == 1;
                    }
                    ui.add_space(theme::SLD_SIDE_GAP);
                    lab(ui, words::FILE_NAME, m);
                    let pad = egui::vec2(theme::SLD_FIELD_PAD.x, theme::SLD_LIST_GAP);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), super::measures::input_h(theme::SLD_TEXT, pad)), egui::Sense::hover());
                    rects.push(("File name".into(), r));
                    // the ending follows the file type: it stands in the box and is not typed
                    let end = if s.pdf { ".pdf" } else { ".pptx" };
                    let mut shown = format!("{}{end}", s.name);
                    if super::measures::text_box(ui, r, egui::Id::unique("slides_file_name"), &mut shown, theme::SLD_TEXT, pad, egui::FontFamily::Proportional, "", true, m).changed() {
                        s.name = shown.strip_suffix(end).unwrap_or(&shown).to_string();
                    }
                    ui.add_space(theme::SLD_SIDE_GAP);
                    if !s.pdf {
                        if tick(ui, "save_notes", words::NOTES, s.notes, m, rects) {
                            s.notes = !s.notes;
                        }
                        ui.add_space(theme::SLD_SIDE_GAP);
                    }
                    note_box(ui, &if s.pdf { words::PDF.to_string() } else { words::editable(charts, tables) }, None, m);
                    if bad > 0 {
                        ui.add_space(theme::SLD_SIDE_GAP);
                        let ink = theme::warning(ui);
                        let r = note_box(ui, &format!("{} {}", words::to_look(bad), words::SHOW), Some(ink), m);
                        rects.push(("Show the points".into(), r));
                        check = ui.interact(r, egui::Id::unique("slides_save_check"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
                    }
                })
            });
            w.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    go = crate::ui::window_kit::main_button(ui, if s.pdf { words::SAVE_PDF } else { words::SAVE_PPTX }, problem);
                    cancel = ui.button(words::CANCEL).clicked();
                })
            });
        });
        if check {
            acts.push(Act::Check);
        }
        if go && self.slides_save(d, &s) {
            return None;
        }
        (open && !cancel && !check).then_some(Window::Save(s))
    }

    /// Asks where, then writes the file as a job. Returns whether it was started.
    fn slides_save(&mut self, d: &Deck, s: &SaveWin) -> bool {
        let view = self.shell6.slides_page.work.view.clone();
        if checked(d, &view).0.iter().any(|p| p.text.contains(checks::STILL_WORKING)) {
            self.status_message = words::WAIT.to_string();
            return false;
        }
        let end = if s.pdf { "pdf" } else { "pptx" };
        let name = format!("{}.{end}", micro_parquet::charts::echarts::file_stem(s.name.trim()));
        let test = self.shell6.slides_page.file.take();
        #[cfg(not(test))]
        let picked = test.or_else(|| rfd::FileDialog::new().add_filter(words::TYPES[usize::from(s.pdf)], &[end]).set_file_name(&name).set_title(words::SAVE).save_file());
        #[cfg(test)]
        let picked = test.filter(|_| !name.is_empty());
        let Some(path) = picked else { return false };
        let (deck, notes, pdf) = (d.clone(), s.notes, s.pdf);
        let label = if pdf { "Writing the PDF" } else { "Writing the PowerPoint file" };
        self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
            ctx.check()?;
            let name = |it: &SlideItem| view.name(it);
            let c = view.ctx(&deck, &name);
            if pdf {
                deck::pdf::write(&path, &c, &deck.name)?;
            } else {
                deck::pptx::write(&path, &c, &deck::pptx::Options { title: deck.name.clone(), notes })?;
            }
            let message = format!("Saved {} to {}", words::count(view.out.len(), "slide"), path.display());
            Ok(JobOutput::Exported(micro_parquet::tab_jobs::ExportOutcome { message, path_used: None, written: Some(path) }))
        });
        true
    }

    /// `.sd-prev`: two columns of slides with their names.
    fn slides_preview(&mut self, ui: &mut egui::Ui, d: &Deck, list: &[(usize, usize)], m: &Mc) {
        let inner = preview_box(ui, m);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(inner.expand(theme::SLD_PREV_PAD * theme::HALF).intersect(ui.clip_rect()));
        let (w, h) = d.size.points();
        let col = (inner.width() - theme::SLD_PREV_GAP) * theme::HALF;
        let pic_w = col.min(theme::SLD_PREV_W);
        let k = pic_w / w;
        let line = super::model::line_h(theme::SLD_PREV_NAME);
        let row_h = h * k + theme::SLD_PREV_NAME_GAP + line;
        let view = self.shell6.slides_page.work.view.clone();
        egui::ScrollArea::vertical().id_salt("slides_preview").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            for (n, pair) in list.chunks(2).enumerate() {
                let (r, _) = ui.allocate_exact_size(egui::vec2(inner.width(), row_h + theme::SLD_PREV_GAP), egui::Sense::hover());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                for (j, (i, part)) in pair.iter().enumerate() {
                    let pic = egui::Rect::from_min_size(r.min + egui::vec2(j as f32 * (col + theme::SLD_PREV_GAP), 0.0), egui::vec2(pic_w, h * k));
                    let p = ui.painter().with_clip_rect(pic.intersect(ui.clip_rect()));
                    self.paint_slide(&p, d, *i, *part, pic.min, k);
                    let title = view.titles.get(*i).cloned().unwrap_or_default();
                    let g = galley(ui, &format!("{}. {title}", 2 * n + j + 1), theme::SLD_PREV_NAME, egui::FontFamily::Proportional, m.c.muted, Some(pic_w));
                    ui.painter().galley(pic.left_bottom() + egui::vec2(0.0, theme::SLD_PREV_NAME_GAP), g, m.c.muted);
                }
            }
        });
    }
}

/// The points of a deck, and whether its tables' rows add up to their totals.
fn checked(d: &Deck, view: &DeckView) -> (Vec<checks::Point>, Option<bool>) {
    let name = |it: &SlideItem| view.name(it);
    let c: scene::Ctx = view.ctx(d, &name);
    (checks::points(&c), checks::tables_add_up(&c))
}

/// How many charts and tables of the file stay editable.
fn editable(d: &Deck) -> (usize, usize) {
    use micro_parquet::dashboard::DashItemKind as K;
    let of = |f: &dyn Fn(&SlideItem) -> bool| d.slides.iter().filter(|s| !s.left_out).flat_map(|s| s.items()).filter(|(_, i)| f(i)).count();
    (of(&|i| matches!(i.what, deck::What::Item(K::Chart(_) | K::TableChart(_) | K::Extended(_)))), of(&|i| i.is_table()))
}

/// `grid gap-5`: 250 px at the left, the rest at the right, `h` high.
fn two_sides(ui: &mut egui::Ui, h: f32, mut add: impl FnMut(&mut egui::Ui, bool)) {
    let h = h.min(ui.available_height());
    let (all, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    let left = egui::Rect::from_min_size(all.min, egui::vec2(theme::SLD_WIN_LEFT, h));
    let right = egui::Rect::from_min_max(egui::pos2(left.right() + theme::SLD_WIN_GAP, all.top()), all.max);
    let mut l = ui.new_child(egui::UiBuilder::new().id_salt("slides_left").max_rect(left).layout(egui::Layout::top_down(egui::Align::Min)));
    egui::ScrollArea::vertical().id_salt("slides_left").auto_shrink([false, false]).show(&mut l, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        add(ui, true);
    });
    let mut r = ui.new_child(egui::UiBuilder::new().id_salt("slides_right").max_rect(right).layout(egui::Layout::top_down(egui::Align::Min)));
    r.spacing_mut().item_spacing = egui::Vec2::ZERO;
    add(&mut r, false);
}

/// The elevated box of `.sd-prev`, over what is left of the room; returns the inside.
fn preview_box(ui: &mut egui::Ui, m: &Mc) -> egui::Rect {
    let (r, _) = ui.allocate_exact_size(ui.available_size(), egui::Sense::hover());
    ui.painter().rect_filled(r, theme::SLD_PREV_RADIUS, m.c.elevated);
    r.shrink(theme::SLD_PREV_PAD)
}

/// A line of the Check window: what, how it stands, and "Show". Returns whether Show was clicked.
fn line_box(ui: &mut egui::Ui, what: &str, state: Option<(&str, egui::Color32)>, soft: bool, show: Option<usize>, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let c = &m.c;
    let pad = theme::SLD_BOX_PAD + 1.0;
    let w = ui.available_width();
    let state_g = state.map(|(s, ink)| (galley(ui, s, theme::SLD_TEXT, theme::family_bold(), ink, None), ink));
    let btn = show.map(|_| super::model::button_size(ui, words::SHOW, true));
    let right = state_g.as_ref().map_or(0.0, |(g, _)| g.size().x + theme::SLD_START_CARD_GAP) + btn.map_or(0.0, |b| b.x + theme::SLD_BAR_GAP);
    let g = para(ui, what, theme::SLD_TEXT, egui::FontFamily::Proportional, c.text, w - 2.0 * pad - right);
    let h = g.size().y.max(btn.map_or(0.0, |b| b.y)) + 2.0 * pad;
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    ui.painter().rect(r, theme::SLD_BOX_RADIUS, if soft { c.accent_soft } else { c.elevated }, if soft { egui::Stroke::NONE } else { theme::line(c.border) }, egui::StrokeKind::Inside);
    ui.painter().galley(egui::pos2(r.left() + pad, r.center().y - g.size().y * theme::HALF), g, c.text);
    let mut x = r.right() - pad;
    let mut hit = false;
    if let (Some(i), Some(b)) = (show, btn) {
        let br = egui::Rect::from_min_size(egui::pos2(x - b.x, r.center().y - b.y * theme::HALF), b);
        rects.push((format!("Show slide {}", i + 1), br));
        hit = super::model::button(ui, br, words::SHOW, super::model::Look::Plain, true, None, m).clicked();
        x = br.left() - theme::SLD_BAR_GAP;
    }
    if let Some((g, ink)) = state_g {
        ui.painter().galley(egui::pos2(x - g.size().x, r.center().y - g.size().y * theme::HALF), g, ink);
    }
    hit
}

impl SlidesPageUi {
    /// Whether a window or Present is open over the page.
    pub fn busy(&self) -> bool {
        self.window.is_some() || self.show.is_some()
    }
}
