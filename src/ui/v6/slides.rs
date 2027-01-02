//! The Slides page, as its design sample draws it (`renderSlidesStudio` in slides.js): the 42 px toolbar, the strip of slides, the open
//! slide on the canvas with its editing marks, the speaker notes, and in Author mode the 280 px side panel (`slides_panel`).
//!
//! The slide is drawn by the slides engine (`slides_numbers` keeps its numbers), the same drawing as the PDF, the small pictures and
//! Present. This file lays out and asks: every edit is an [`Act`] that goes through `slides_edit`, one undo step each.

use super::dashboard_menus::{line, pop_menu, sep, Line};
use super::model::{button, button_size, colours, galley, line_h, Look as Btn, Mc};
use super::slides_panel::para;
use super::top_bar::{seg, seg_height, seg_width};
use crate::ui::prelude::*;
use micro_parquet::dashboard::{DashItemKind, ImageSpec};
use micro_parquet::report_studio::Watermark;
use micro_parquet::shell6::Panel6;
use micro_parquet::slides::{self as deck, spec, Cover, Deck, LayoutKind, LongTable, Look, ShowOnly, SlideBook, SlideSize, TitleFrom, What, WordSize};

/// The wording of the page, in one place (the sample's words).
pub mod words {
    // (the star is the icon font's sparkle, which the text font does not have)
    pub const NEW_SLIDE: &str = "+ New slide \u{25be}";
    pub const NEW_SLIDE_END: &str = "+ New slide";
    pub const NEW_SLIDE_CAP: &str = "New slide after this one";
    pub const BUILD: &str = "\u{e6a2} Build from dashboard\u{2026}";
    pub const LOGO: &str = "Logo\u{2026}";
    pub const LOGO_TIP: &str = "Picks a picture for the top right of every slide";
    pub const LIVE: &str = "\u{25cf} Live";
    pub const FROZEN: &str = "\u{2744} Frozen";
    pub const LIVE_TIP: &str = "Live: numbers follow the data. Frozen: they stay as they are now";
    pub const WATERMARK: &str = "Watermark: ";
    pub const WATERMARK_TIP: &str = "Watermark";
    pub const CHECK: &str = "\u{2713} Check slides";
    pub const PRESENT: &str = "\u{25b6} Present";
    pub const SAVE: &str = "Save as PowerPoint\u{2026}";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change the slides.";
    pub const NO_DECK: &str = "New deck";
    pub const DECKS: &str = "Decks in this project";
    pub const DECK_EMPTY: &str = "New empty deck";
    pub const DECK_BUILD: &str = "New deck from the dashboard\u{2026}";
    pub const DECK_COPY: &str = "Copy this deck";
    pub const DECK_RENAME: &str = "Rename this deck\u{2026}";
    pub const DECK_DELETE: &str = "Delete this deck";
    pub const COPY_FROM: &str = "Copy the slides of";
    pub const NO_OTHER: &str = "This project has no other deck with slides.";
    pub const DUPLICATE: &str = "Duplicate";
    pub const LEAVE_OUT: &str = "Leave out of the file";
    pub const PUT_IN: &str = "Show in the file again";
    pub const MOVE_UP: &str = "Move up";
    pub const MOVE_DOWN: &str = "Move down";
    pub const DELETE: &str = "Delete";
    pub const LEFT_OUT: &str = "Left out";
    pub const NOTES: &str = "Speaker notes (go into the PowerPoint file, not on the slide)";
    pub const NOTES_HINT: &str = "What to say on this slide";
    pub const START: &str = "Start this deck";
    pub const START_SUB: &str = "The slides use the charts, tables and KPI cards you already have in this project.";
    pub const START_VIEWER: &str = "This deck has no slides.";
    pub const START_BUILD: &str = "\u{e6a2} Build from the dashboard";
    pub const START_BUILD_SUB: &str = "A finished first draft that you can change. The quickest way.";
    pub const START_COPY: &str = "Copy another deck";
    pub const START_COPY_SUB: &str = "Same slides as last month, with this month's numbers.";
    pub const START_NEW: &str = "Start with an empty slide";
    pub const START_NEW_SUB: &str = "Pick a layout and drag things onto it.";
    pub const TITLE_HINT: &str = "Type a title";
    pub const SUB_HINT: &str = "Type a line below the title";
    pub const WORDS_HINT: &str = "Type your comments in the panel on the right";
    pub const EMPTY_KPI: &str = "Add a KPI card";
    pub const EMPTY: &str = "Drag a chart, table or text here";
    pub const EMPTY_SUB: &str = "or click, then pick from the list";
    pub const TAKE_OFF: &str = "Take off the slide";
    pub const FIRST_SLIDE: &str = "This is the first slide.";
    pub const LAST_SLIDE: &str = "This is the last slide.";

    pub const SENT: &str = "Added as the last slide";
    pub const NO_CARDS: &str = "There is no KPI card to send. Make one with \"+ New KPI card\" first.";
    pub const SEND: &str = "Send to Slides";

    pub fn n_slides(n: usize) -> String {
        format!("{n} slide{}", if n == 1 { "" } else { "s" })
    }

    pub fn goes_on(n: usize) -> String {
        format!("The table goes on over {n} slides")
    }

    pub fn status(at: usize, of: usize, file: usize) -> String {
        format!("Slide {at} of {of} \u{b7} {file} in the file")
    }
}

/// The tab of the side panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideTab {
    #[default]
    Content,
    Slide,
    Item,
    Deck,
}

/// What is open over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    Decks,
    NewSlide,
    Slide(usize),
    CopyFrom,
}

/// A text that is being typed. It goes into the deck when its box loses the keyboard, so typing is one undo step.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Title(String),
    Sub(String),
    Notes(String),
    Words(String),
    ItemName(String),
    DeckName(String),
    Footer(String),
}

/// What is dragged on the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SlideDrag {
    New(What, String),
    Space(usize),
    Slide(usize),
}

/// What the page asks for after it was drawn.
#[derive(Clone, Debug)]
pub(crate) enum Act {
    Go(usize),
    Pick(Option<usize>),
    Tab(SideTab),
    Menu(Menu, egui::Rect),
    OpenDeck(usize),
    NewDeck,
    CopyDeck,
    RenameDeck,
    DeleteDeck,
    CopyFrom(usize),
    StartEmpty,
    AddSlide(LayoutKind),
    Duplicate(usize),
    DeleteSlide(usize),
    LeaveOut(usize),
    Move(usize, usize),
    Layout(LayoutKind),
    Split(u8),
    Title(TitleFrom),
    Only(Option<ShowOnly>),
    Add(What, String),
    Put(usize, What),
    Swap(usize, usize),
    TakeOff(usize),
    Head(bool),
    Long(LongTable),
    Size(WordSize),
    Token(String),
    OpenSource,
    Shape(SlideSize),
    PickLogo,
    Freeze(bool),
    Watermark(Watermark),
    Colours(Look),
    ThemeFile,
    Cover(Cover),
    Font(String),
    ShowLogo(bool),
    ShowDate(bool),
    ShowNumber(bool),
    Build { new_deck: bool },
    Check,
    Save,
    Present,
}

/// What the page holds while the project is open.
#[derive(Debug, Default)]
pub struct SlidesPageUi {
    pub cur: usize,
    pub sel: Option<usize>,
    pub tab: SideTab,
    pub search: String,
    pub menu: Option<Menu>,
    pub anchor: Option<egui::Rect>,
    pub draft: Option<(Field, String)>,
    /// The box of the draft was drawn with the keyboard this frame.
    pub draft_live: bool,
    /// The box that takes the keyboard on the next frame.
    pub focus: Option<Field>,
    /// Where the cursor was in the words of a text box (a live number goes in there).
    pub cursor: Option<usize>,
    /// The width of the left side while its slider is dragged.
    pub split: Option<u8>,
    /// The field picked under "Show only" that has no value picked yet, by slide.
    pub only: Option<(String, micro_parquet::dashboard::PageFilter)>,
    pub window: Option<super::slides_windows::Window>,
    pub show: Option<super::slides_present::Show>,
    pub work: super::slides_numbers::SlidesWork,
    /// The slides the Build window made, on their way into a deck (a new one when `true`).
    pub adding: Option<(bool, SlideBook)>,
    pub rects: Vec<(String, egui::Rect)>,
    /// The file a test picks in place of the file dialog.
    pub file: Option<PathBuf>,
}

impl SlidesPageUi {
    /// The decks were put back by Undo or Redo.
    pub fn restored(&mut self) {
        self.sel = None;
        self.draft = None;
        self.menu = None;
    }

    /// The text a box shows: what is being typed in it, else what the deck holds.
    pub fn text_of(&self, f: &Field, held: &str) -> String {
        match &self.draft {
            Some((d, t)) if d == f => t.clone(),
            _ => held.to_string(),
        }
    }

    /// Call after a text box was drawn: keeps what is typed until the box loses the keyboard.
    pub fn typed(&mut self, resp: &egui::Response, f: Field, text: String) {
        if resp.changed() {
            self.draft = Some((f, text));
            self.draft_live = true;
        } else if self.draft.as_ref().is_some_and(|(d, _)| *d == f) && resp.has_focus() {
            self.draft_live = true;
        }
    }
}

/// A project's first deck, with the logo of the report when there is one; nothing when the project has a deck.
fn first_deck(b: &mut SlideBook, logo: Option<ImageSpec>) {
    if !b.decks.is_empty() {
        return;
    }
    b.add_deck(deck::words::NEW_DECK);
    if let Some(d) = b.deck_mut() {
        d.show_logo = logo.is_some();
        d.logo = logo;
    }
}

impl MicroParquetApp {
    /// "Send to Slides": a new last slide with this item, and the Slides page opens on it. One undo step.
    pub(crate) fn send_to_slides(&mut self, kind: DashItemKind, title: &str) {
        let logo = self.shell6.report.logo.clone();
        let mut sent = false;
        self.slides_edit("Send to Slides", |b, p| {
            first_deck(b, logo);
            let mut s = b.new_slide(LayoutKind::One, title);
            let item = b.new_item(What::Item(kind));
            s.items = vec![Some(item)];
            p.cur = b.deck().map_or(0, |d| d.slides.len());
            p.sel = None;
            b.insert(None, vec![s]);
            sent = true;
            Some(words::SENT.to_string())
        });
        if sent {
            self.activate_panel6(Panel6::Slides);
        }
    }

    /// The Slides page (the rail's "Slides").
    pub(crate) fn render_slides_page(&mut self, ui: &mut egui::Ui) {
        // the decks are lent to the page while it is drawn (a deck can hold a picture and frozen numbers: no copy per frame)
        let book = std::mem::take(&mut self.shell6.slides);
        let page = &mut self.shell6.slides_page;
        page.cur = page.cur.min(book.deck().map_or(0, |d| d.slides.len()).saturating_sub(1));
        page.draft_live = false;
        page.rects.clear();
        let mut acts = Vec::new();
        self.slides_tick(&book, ui.ctx());
        self.slides_draw(ui, &book, &mut acts);
        self.slides_menus(ui.ctx(), &book, &mut acts);
        self.slides_windows(ui.ctx(), &book, &mut acts);
        if self.shell6.slides_page.show.is_some() {
            self.slides_show(ui.ctx(), &book);
        } else {
            self.slides_keys(ui.ctx(), &book, &mut acts);
        }
        self.shell6.slides = book;
        // what was typed goes in first: a click on a button leaves the text box
        if !self.shell6.slides_page.draft_live {
            self.slides_keep();
        }
        self.slides_add_built();
        for a in acts {
            self.apply_slides_act(a);
        }
        self.ws.hint_rects = self.shell6.slides_page.rects.clone();
    }

    /// Puts what is being typed into the deck: one undo step.
    pub(crate) fn slides_keep(&mut self) {
        let Some((field, text)) = self.shell6.slides_page.draft.take() else { return };
        let text = text.trim_end().to_string();
        self.slides_edit("Change words on a slide", move |b, _| {
            let d = b.deck_mut()?;
            let slide = |d: &mut Deck, id: &str, f: &mut dyn FnMut(&mut deck::Slide)| d.slides.iter_mut().filter(|s| s.id == id).for_each(f);
            let item = |d: &mut Deck, id: &str, f: &mut dyn FnMut(&mut deck::SlideItem)| d.slides.iter_mut().flat_map(|s| s.items.iter_mut().flatten()).filter(|i| i.id == id).for_each(f);
            match field {
                Field::Title(id) => slide(d, &id, &mut |s| {
                    s.title = text.trim().to_string();
                    s.title_from = TitleFrom::Own;
                }),
                Field::Sub(id) => slide(d, &id, &mut |s| s.sub = text.trim().to_string()),
                Field::Notes(id) => slide(d, &id, &mut |s| s.notes = text.clone()),
                Field::Words(id) => item(d, &id, &mut |i| {
                    if let What::Words { text: t, .. } = &mut i.what {
                        *t = text.clone();
                    }
                }),
                Field::ItemName(id) => item(d, &id, &mut |i| i.name = Some(text.trim().to_string()).filter(|t| !t.is_empty())),
                Field::DeckName(id) if d.id == id && !text.trim().is_empty() => d.name = text.trim().to_string(),
                Field::Footer(id) if d.id == id => d.footer = text.trim().to_string(),
                Field::DeckName(_) | Field::Footer(_) => {}
            }
            None
        });
    }

    /// Every change to the decks: one undo step and one line in the step log, refused in Viewer mode. `f` may return a message.
    pub(crate) fn slides_edit(&mut self, label: &str, f: impl FnOnce(&mut SlideBook, &mut SlidesPageUi) -> Option<String>) {
        if self.shell6.mode.is_read_only() {
            self.status_message = words::READ_ONLY.to_string();
            return;
        }
        let before = self.shell6.slides.clone();
        let said = f(&mut self.shell6.slides, &mut self.shell6.slides_page);
        if before.decks != self.shell6.slides.decks {
            self.apply_slides_change(label, before);
        }
        if let Some(m) = said {
            self.status_message = m;
        }
    }

    pub(crate) fn apply_slides_act(&mut self, a: Act) {
        let cur = self.shell6.slides_page.cur;
        let sel = self.shell6.slides_page.sel;
        // a change of the open slide, and of the picked item
        macro_rules! slide {
            ($label:expr, |$s:ident| $body:expr) => {
                self.slides_edit($label, |b, _| {
                    if let Some($s) = b.deck_mut().and_then(|d| d.slides.get_mut(cur)) {
                        $body;
                    }
                    None
                })
            };
        }
        macro_rules! item {
            ($label:expr, |$i:ident| $body:expr) => {
                self.slides_edit($label, |b, _| {
                    if let Some($i) = sel.and_then(|k| b.deck_mut()?.slides.get_mut(cur)?.item_mut(k)) {
                        $body;
                    }
                    None
                })
            };
        }
        macro_rules! deck {
            ($label:expr, |$d:ident| $body:expr) => {{
                let logo = self.shell6.report.logo.clone();
                self.slides_edit($label, |b, _| {
                    // the settings of a deck can be chosen before it has slides
                    first_deck(b, logo);
                    if let Some($d) = b.deck_mut() {
                        $body;
                    }
                    None
                })
            }};
        }
        match a {
            Act::Go(i) => {
                let p = &mut self.shell6.slides_page;
                (p.cur, p.sel) = (i, None);
                if p.tab == SideTab::Item {
                    p.tab = SideTab::Content;
                }
            }
            Act::Pick(s) => {
                let filled = s.is_some_and(|k| self.shell6.slides.deck().and_then(|d| d.slides.get(cur)).is_some_and(|x| x.item(k).is_some()));
                let p = &mut self.shell6.slides_page;
                p.sel = s;
                if filled {
                    p.tab = SideTab::Item;
                } else if s.is_some() || p.tab == SideTab::Item {
                    p.tab = SideTab::Content;
                }
            }
            Act::Tab(t) => self.shell6.slides_page.tab = t,
            Act::Menu(m, at) => {
                let p = &mut self.shell6.slides_page;
                (p.menu, p.anchor) = (Some(m), Some(at));
            }
            Act::OpenDeck(i) => {
                self.shell6.slides.open = i;
                self.apply_slides_act(Act::Go(0));
            }
            Act::NewDeck => {
                let logo = self.shell6.report.logo.clone();
                self.slides_edit("New deck", |b, p| {
                    if b.decks.is_empty() {
                        first_deck(b, logo);
                    } else {
                        let name = format!("{} {}", deck::words::NEW_DECK, b.decks.len() + 1);
                        b.add_deck(&name);
                    }
                    p.cur = 0;
                    p.sel = None;
                    None
                });
            }
            Act::CopyDeck => self.slides_edit("Copy the deck", |b, _| {
                b.copy_deck();
                None
            }),
            Act::RenameDeck => {
                if let Some(d) = self.shell6.slides.deck() {
                    let f = Field::DeckName(d.id.clone());
                    let p = &mut self.shell6.slides_page;
                    (p.tab, p.focus) = (SideTab::Deck, Some(f));
                }
            }
            Act::DeleteDeck => self.slides_edit("Delete the deck", |b, p| {
                b.delete_deck();
                (p.cur, p.sel) = (0, None);
                Some(deck::words::DECK_GONE.to_string())
            }),
            Act::CopyFrom(i) => self.slides_edit("Copy the slides of another deck", |b, p| {
                b.copy_slides_from(i);
                p.cur = 0;
                None
            }),
            Act::StartEmpty => {
                let logo = self.shell6.report.logo.clone();
                self.slides_edit("Start a deck", |b, _| {
                    first_deck(b, logo);
                    let s = b.new_slide(LayoutKind::Title, "");
                    b.insert(None, vec![s]);
                    None
                });
            }
            Act::AddSlide(l) => {
                let logo = self.shell6.report.logo.clone();
                self.slides_edit("Add a slide", |b, p| {
                    first_deck(b, logo);
                    let s = b.new_slide(l, "");
                    p.cur = b.insert(Some(cur), vec![s])?;
                    (p.sel, p.tab) = (None, SideTab::Content);
                    None
                });
            }
            Act::Duplicate(i) => self.slides_edit("Duplicate a slide", |b, p| {
                p.cur = b.duplicate(i)?;
                p.sel = None;
                None
            }),
            Act::DeleteSlide(i) => self.slides_edit("Delete a slide", |b, p| {
                let d = b.deck_mut()?;
                if i >= d.slides.len() {
                    return None;
                }
                d.slides.remove(i);
                if p.cur >= i && p.cur > 0 {
                    p.cur -= 1;
                }
                p.sel = None;
                Some(deck::words::SLIDE_GONE.to_string())
            }),
            Act::LeaveOut(i) => self.slides_edit("Leave a slide out of the file, or put it back", |b, _| {
                let s = b.deck_mut()?.slides.get_mut(i)?;
                s.left_out = !s.left_out;
                None
            }),
            Act::Move(from, to) => self.slides_edit("Move a slide", |b, p| {
                if b.move_slide(from, to) {
                    (p.cur, p.sel) = (to, None);
                }
                None
            }),
            Act::Layout(l) => self.slides_edit("Change the layout of a slide", |b, p| {
                p.sel = None;
                let lost = deck::set_layout(b.deck_mut()?.slides.get_mut(cur)?, l);
                (lost > 0).then(|| deck::words::taken_off(lost))
            }),
            Act::Split(v) => slide!("Change the width of the left side", |s| s.split = v.clamp(deck::SPLIT_MIN, deck::SPLIT_MAX)),
            Act::Title(from) => {
                let shown = self.shell6.slides_page.work.view.titles.get(cur).cloned().unwrap_or_default();
                slide!("Change the title of a slide", |s| {
                    // "My own title" starts from the one that was shown
                    if from == TitleFrom::Own && s.title_from != TitleFrom::Own {
                        s.title = shown;
                    }
                    s.title_from = from;
                })
            }
            Act::Only(f) => {
                self.shell6.slides_page.only = None;
                slide!("Change what a slide shows", |s| s.filter = f)
            }
            Act::Add(what, title) => self.slides_edit("Add to a slide", |b, p| {
                let words = matches!(what, What::Words { .. });
                match b.add_item(cur, p.sel, what, &title)? {
                    deck::Added::Space(i) => {
                        p.sel = Some(i);
                        if words {
                            p.tab = SideTab::Item;
                        }
                        None
                    }
                    deck::Added::NewSlide(i) => {
                        (p.cur, p.sel) = (i, None);
                        Some(deck::words::FULL.to_string())
                    }
                }
            }),
            Act::Put(i, what) => self.slides_edit("Put an item on a slide", |b, p| {
                let new = b.new_item(what);
                let s = b.deck_mut()?.slides.get_mut(cur)?;
                if let Some(why) = deck::refuse(s, &new, i) {
                    return Some(why.to_string());
                }
                *s.items.get_mut(i)? = Some(new);
                (p.sel, p.tab) = (Some(i), SideTab::Item);
                None
            }),
            Act::Swap(from, to) => self.slides_edit("Move an item on a slide", |b, p| match deck::swap(b.deck_mut()?.slides.get_mut(cur)?, from, to) {
                Ok(()) => {
                    p.sel = Some(to);
                    None
                }
                Err(why) => Some(why.to_string()),
            }),
            Act::TakeOff(i) => {
                let p = &mut self.shell6.slides_page;
                (p.sel, p.tab) = (None, SideTab::Content);
                slide!("Take an item off a slide", |s| {
                    if let Some(x) = s.items.get_mut(i) {
                        *x = None;
                    }
                })
            }
            Act::Head(on) => item!("Show or hide the name of an item", |i| i.head = on),
            Act::Long(l) => item!("Change how a long table is shown", |i| i.long = l),
            Act::Size(z) => item!("Change the size of a text", |i| {
                if let What::Words { size, .. } = &mut i.what {
                    *size = z;
                }
            }),
            Act::Token(name) => {
                let at = self.shell6.slides_page.cursor;
                item!("Add a live number", |i| {
                    if let What::Words { text, .. } = &mut i.what {
                        let k = at.and_then(|n| text.char_indices().nth(n).map(|(b, _)| b)).unwrap_or(text.len());
                        let gap = if text[..k].chars().last().is_some_and(|c| !c.is_whitespace()) { " " } else { "" };
                        text.insert_str(k, &format!("{gap}{{{{{name}}}}}"));
                    }
                });
                // the next one goes after it
                self.shell6.slides_page.cursor = None;
            }
            Act::OpenSource => {
                let what = sel.and_then(|k| Some(self.shell6.slides.deck()?.slides.get(cur)?.item(k)?.what.clone()));
                match what {
                    Some(What::Item(DashItemKind::Chart(key) | DashItemKind::Pivot(key))) => {
                        self.dash_open_source(&key);
                        if !self.dashboard_ui.notice.is_empty() {
                            self.status_message = std::mem::take(&mut self.dashboard_ui.notice);
                        }
                    }
                    Some(What::Item(DashItemKind::Kpi(_))) => self.activate_panel6(Panel6::Kpis),
                    Some(What::Item(DashItemKind::TableChart(_) | DashItemKind::Extended(_))) => self.activate_panel6(Panel6::Visuals),
                    _ => self.activate_panel6(Panel6::DashboardStudio),
                }
            }
            Act::Shape(z) => deck!("Change the shape of the slides", |d| d.size = z),
            Act::PickLogo => {
                let Some(path) = self.slides_pick_file("Picture", &["png", "jpg", "jpeg"]) else { return };
                match ImageSpec::from_file(&path) {
                    Ok(pic) => deck!("Change the logo of the deck", |d| {
                        d.logo = Some(pic);
                        d.show_logo = true;
                    }),
                    Err(e) => self.status_message = format!("{e:#}"),
                }
            }
            Act::Freeze(false) => deck!("Switch the deck to Live", |d| d.frozen = None),
            Act::Freeze(true) => {
                let Some(d) = self.shell6.slides.deck() else { return };
                match self.slides_freeze(d) {
                    Ok(f) => deck!("Freeze the deck", |d| d.frozen = Some(f)),
                    Err(e) => self.status_message = e,
                }
            }
            Act::Watermark(w) => deck!("Change the watermark of the deck", |d| d.watermark = w),
            Act::Colours(l) => deck!("Change the colours of the deck", |d| d.look = l),
            Act::ThemeFile => {
                let Some(path) = self.slides_pick_file("PowerPoint", &["pptx", "potx"]) else { return };
                match deck::theme_file::read(&path) {
                    Ok((look, font)) => deck!("Take the colours of a PowerPoint file", |d| {
                        d.look = look;
                        d.font = font;
                    }),
                    Err(e) => self.status_message = format!("{e:#}"),
                }
            }
            Act::Cover(c) => deck!("Change the title slides of the deck", |d| d.cover = c),
            Act::Font(f) => deck!("Change the font of the deck", |d| d.font = f),
            Act::ShowLogo(on) => {
                if on && self.shell6.slides.deck().is_some_and(|d| d.logo.is_none()) {
                    self.apply_slides_act(Act::PickLogo);
                } else {
                    deck!("Show or hide the logo", |d| d.show_logo = on)
                }
            }
            Act::ShowDate(on) => deck!("Show or hide the as-of date", |d| d.as_of = on),
            Act::ShowNumber(on) => deck!("Show or hide the slide number", |d| d.number = on),
            Act::Build { new_deck } => self.slides_open_build(new_deck),
            Act::Check => self.shell6.slides_page.window = Some(super::slides_windows::Window::Check),
            Act::Save => self.slides_open_save(),
            Act::Present => self.slides_present(),
        }
    }

    /// A file the user picks (a test names it before).
    pub(crate) fn slides_pick_file(&mut self, name: &str, kinds: &[&str]) -> Option<PathBuf> {
        let test = self.shell6.slides_page.file.take();
        #[cfg(not(test))]
        let picked = test.or_else(|| rfd::FileDialog::new().add_filter(name, kinds).pick_file());
        #[cfg(test)]
        let picked = test.filter(|p| !name.is_empty() && p.extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.contains(&e)));
        picked
    }

    // ------------------------------------------------------------------------------------------------ drawing

    fn slides_draw(&mut self, ui: &mut egui::Ui, book: &SlideBook, acts: &mut Vec<Act>) {
        let m = colours(self.dark_mode);
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page;
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.painter().rect_filled(full, 0.0, m.canvas);
        let author = !self.shell6.mode.is_read_only();
        let bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::SLD_BAR_H));
        self.slides_toolbar(ui, bar, book, author, &m, acts);
        let body = egui::Rect::from_min_max(bar.left_bottom(), full.max);
        let Some(d) = book.deck().filter(|d| !d.slides.is_empty()) else {
            self.slides_start(ui, body, book, author, &m, acts);
            return;
        };
        let side_w = if author { theme::SLD_SIDE_W.min(body.width() * theme::HALF) } else { 0.0 };
        let strip = egui::Rect::from_min_size(body.min, egui::vec2(theme::SLD_STRIP_W, body.height()));
        let side = egui::Rect::from_min_max(egui::pos2(body.right() - side_w, body.top()), body.max);
        let mid = egui::Rect::from_min_max(strip.right_top(), side.left_bottom());
        let notes_h = if author { theme::SLD_NOTES_H } else { 0.0 };
        let stage = egui::Rect::from_min_max(mid.min, egui::pos2(mid.right(), mid.bottom() - notes_h));
        self.slides_strip(ui, strip, d, author, &m, acts);
        self.slides_stage(ui, stage, d, author, &m, acts);
        if author {
            let r = egui::Rect::from_min_max(stage.left_bottom(), mid.max);
            self.slides_notes(ui, r, d, &m);
            self.slides_side(ui, side, d, &m, acts);
        }
        if let Some(SlideDrag::New(_, label)) = egui::DragAndDrop::payload::<SlideDrag>(ui.ctx()).as_deref() {
            super::field_list::label_at_pointer(ui.ctx(), label, &m);
        }
        self.shell6.slides_page.rects.extend([("Slides strip".to_string(), strip), ("Slides stage".to_string(), stage)]);
    }

    /// The words of the status bar while the page is open.
    pub(crate) fn slides_status(&self) -> Option<String> {
        let d = self.shell6.slides.deck().filter(|d| self.shell6.active_panel == Panel6::Slides && !d.slides.is_empty())?;
        let p = &self.shell6.slides_page;
        Some(words::status(p.cur + 1, d.slides.len(), p.work.view.out.len()))
    }

    fn slides_toolbar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, book: &SlideBook, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let deck_now = book.deck();
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        // the right group first: the left one scrolls sideways in what is left when the window is narrow
        let mut rx = bar.right() - theme::SLD_BAR_PAD;
        let mut right: Vec<(&str, Btn, Act)> = vec![(words::SAVE, Btn::Primary, Act::Save), (words::PRESENT, Btn::Plain, Act::Present)];
        if author {
            right.push((words::CHECK, Btn::Plain, Act::Check));
        }
        for (label, look, act) in right {
            let s = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(rx - s.x, cy - s.y * theme::HALF), s);
            rx = r.left() - theme::SLD_BAR_GAP_RIGHT;
            rects.push((label.into(), r));
            if button(ui, r, label, look, true, None, m).clicked() {
                acts.push(act);
            }
        }
        let room = egui::Rect::from_min_max(bar.min, egui::pos2(rx, bar.bottom() - 1.0));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::left_to_right(egui::Align::Min)));
        child.set_clip_rect(room.intersect(ui.clip_rect()));
        egui::ScrollArea::horizontal().id_salt("slides_bar").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut child, |ui| {
            let from = ui.max_rect().left();
            let mut x = from + theme::SLD_BAR_PAD;
            let xs = |ui: &egui::Ui, x: &mut f32, label: &str| -> egui::Rect {
                let s = button_size(ui, label, true);
                let r = egui::Rect::from_min_size(egui::pos2(*x, cy - s.y * theme::HALF), s);
                *x = r.right() + theme::SLD_BAR_GAP;
                r
            };
            let name = format!("{} \u{25be}", deck_now.map_or(words::NO_DECK, |d| d.name.as_str()));
            let r = xs(ui, &mut x, &name);
            rects.push(("Deck".into(), r));
            if button(ui, r, &name, Btn::Plain, true, None, m).clicked() {
                acts.push(Act::Menu(Menu::Decks, r));
            }
            if author {
                let r = xs(ui, &mut x, words::NEW_SLIDE);
                rects.push(("New slide".into(), r));
                if button(ui, r, words::NEW_SLIDE, Btn::Plain, true, None, m).clicked() {
                    acts.push(Act::Menu(Menu::NewSlide, r));
                }
                let r = xs(ui, &mut x, words::BUILD);
                rects.push(("Build from dashboard".into(), r));
                if button(ui, r, words::BUILD, Btn::Plain, true, None, m).clicked() {
                    acts.push(Act::Build { new_deck: false });
                }
                let seg_at = |ui: &mut egui::Ui, x: &mut f32, id: &str, items: &[(&str, bool)], tip: &str| -> (Option<usize>, egui::Rect) {
                    let labels: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
                    let r = egui::Rect::from_min_size(egui::pos2(*x, cy - seg_height() * theme::HALF), egui::vec2(seg_width(ui, &labels), seg_height()));
                    *x = r.right() + theme::SLD_BAR_GAP;
                    (seg(ui, id, r, items, tip, c), r)
                };
                let size = deck_now.map_or(SlideSize::Wide, |d| d.size);
                let (p, r) = seg_at(ui, &mut x, "slides_size", &SlideSize::ALL.map(|z| (z.label(), z == size)), "");
                rects.push(("Slide shape".into(), r));
                if let Some(z) = p.and_then(|i| SlideSize::ALL.get(i)) {
                    acts.push(Act::Shape(*z));
                }
                let r = xs(ui, &mut x, words::LOGO);
                rects.push(("Logo".into(), r));
                if button(ui, r, words::LOGO, Btn::Plain, true, None, m).on_hover_text(words::LOGO_TIP).clicked() {
                    acts.push(Act::PickLogo);
                }
                let frozen = deck_now.is_some_and(|d| d.frozen.is_some());
                let (p, r) = seg_at(ui, &mut x, "slides_live", &[(words::LIVE, !frozen), (words::FROZEN, frozen)], words::LIVE_TIP);
                rects.push(("Live or Frozen".into(), r));
                if let Some(i) = p {
                    acts.push(Act::Freeze(i == 1));
                }
                let mark = deck_now.map_or(Watermark::None, |d| d.watermark);
                let items: Vec<(Watermark, String)> = Watermark::ALL.iter().map(|w| (*w, format!("{}{}", words::WATERMARK, w.label()))).collect();
                // as wide as its longest choice, like a browser's select
                let w = items.iter().map(|(_, s)| galley(ui, s, theme::REP_SELECT_TEXT, egui::FontFamily::Proportional, c.text, None).size().x).fold(0.0, f32::max) + 2.0 * theme::REP_SELECT_PAD.x + theme::VIS_SELECT_ARROW_W + 2.0;
                let h = line_h(theme::REP_SELECT_TEXT) + 2.0 * theme::REP_SELECT_PAD.y + 2.0;
                let r = egui::Rect::from_min_size(egui::pos2(x, cy - h * theme::HALF), egui::vec2(w, h));
                x = r.right() + theme::SLD_BAR_GAP;
                rects.push(("Watermark".into(), r));
                ui.interact(r, egui::Id::unique("slides_watermark_tip"), egui::Sense::hover()).on_hover_text(words::WATERMARK_TIP);
                if let Some(w) = super::visuals::select(ui, "slides_watermark", r, &format!("{}{}", words::WATERMARK, mark.label()), &items, &mark, theme::REP_SELECT_TEXT, theme::REP_SELECT_PAD, None, m) {
                    acts.push(Act::Watermark(w));
                }
            }
            ui.allocate_rect(egui::Rect::from_min_max(egui::pos2(from, bar.top()), egui::pos2(x, bar.bottom() - 1.0)), egui::Sense::hover());
        });
        self.shell6.slides_page.rects.extend(rects);
    }

    /// The first screen of a deck with no slides.
    fn slides_start(&mut self, ui: &mut egui::Ui, body: egui::Rect, book: &SlideBook, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        let title = galley(ui, if author { words::START } else { words::START_VIEWER }, theme::SLD_START_TITLE, theme::family_bold(), c.text, None);
        if !author {
            ui.painter().galley(body.center() - title.size() * theme::HALF, title, c.text);
            return;
        }
        let sub = para(ui, words::START_SUB, theme::SLD_START_SUB, egui::FontFamily::Proportional, c.text2, body.width());
        let cards = [(words::START_BUILD, words::START_BUILD_SUB, true), (words::START_COPY, words::START_COPY_SUB, false), (words::START_NEW, words::START_NEW_SUB, false)];
        let inner = theme::SLD_START_CARD_W - 2.0 * theme::SLD_START_CARD_PAD - 2.0;
        let drawn: Vec<_> = cards
            .iter()
            .map(|(t, s, first)| {
                let ink = if *first { c.accent } else { c.text };
                (para(ui, t, theme::SLD_START_CARD_TITLE, theme::family_bold(), ink, inner), para(ui, s, theme::BTN_TEXT, egui::FontFamily::Proportional, c.text2, inner), ink)
            })
            .collect();
        let card_h = drawn.iter().map(|(t, s, _)| t.size().y + s.size().y).fold(0.0, f32::max) + theme::SLD_START_LINE_GAP + 2.0 * theme::SLD_START_CARD_PAD + 2.0;
        // side by side, or under each other in a narrow window
        let per_row = (((body.width() + theme::SLD_START_CARD_GAP) / (theme::SLD_START_CARD_W + theme::SLD_START_CARD_GAP)) as usize).clamp(1, cards.len());
        let rows = cards.len().div_ceil(per_row);
        let grid = egui::vec2(per_row as f32 * (theme::SLD_START_CARD_W + theme::SLD_START_CARD_GAP) - theme::SLD_START_CARD_GAP, rows as f32 * (card_h + theme::SLD_START_CARD_GAP) - theme::SLD_START_CARD_GAP);
        let h = title.size().y + theme::SLD_START_LINE_GAP + sub.size().y + theme::SLD_START_GAP + grid.y;
        let mut y = (body.center().y - h * theme::HALF).max(body.top());
        for (g, ink, gap) in [(title, c.text, theme::SLD_START_LINE_GAP), (sub, c.text2, theme::SLD_START_GAP)] {
            let s = g.size();
            ui.painter().galley(egui::pos2(body.center().x - s.x * theme::HALF, y), g, ink);
            y += s.y + gap;
        }
        let from: Vec<usize> = book.decks.iter().enumerate().filter(|(_, d)| !d.slides.is_empty()).map(|(i, _)| i).collect();
        for (i, (t, s, ink)) in drawn.into_iter().enumerate() {
            let at = egui::pos2(body.center().x - grid.x * theme::HALF + (i % per_row) as f32 * (theme::SLD_START_CARD_W + theme::SLD_START_CARD_GAP), y + (i / per_row) as f32 * (card_h + theme::SLD_START_CARD_GAP));
            let r = egui::Rect::from_min_size(at, egui::vec2(theme::SLD_START_CARD_W, card_h));
            let off = i == 1 && from.is_empty();
            let resp = ui.interact(r, egui::Id::unique(("slides_start", i)), if off { egui::Sense::hover() } else { egui::Sense::click() });
            let resp = if off { resp.on_hover_text(words::NO_OTHER) } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) };
            ui.painter().rect(r, theme::SLD_START_CARD_RADIUS, c.surface, theme::line(if resp.hovered() && !off { c.accent } else { c.border }), egui::StrokeKind::Inside);
            let p = r.min + egui::Vec2::splat(theme::SLD_START_CARD_PAD + 1.0);
            let th = t.size().y;
            ui.painter().galley_with_override_text_color(p, t, if off { c.muted } else { ink });
            ui.painter().galley_with_override_text_color(p + egui::vec2(0.0, th + theme::SLD_START_LINE_GAP), s, if off { c.muted } else { c.text2 });
            self.shell6.slides_page.rects.push((cards[i].0.into(), r));
            if resp.clicked() {
                acts.push(match (i, from.as_slice()) {
                    (0, _) => Act::Build { new_deck: false },
                    (1, [one]) => Act::CopyFrom(*one),
                    (1, _) => Act::Menu(Menu::CopyFrom, r),
                    _ => Act::StartEmpty,
                });
            }
        }
    }

    /// The strip of slides at the left.
    fn slides_strip(&mut self, ui: &mut egui::Ui, strip: egui::Rect, d: &Deck, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(strip, 0.0, c.surface);
        ui.painter().vline(strip.right() - 0.5, strip.y_range(), theme::line(c.border));
        let inner = egui::Rect::from_min_max(strip.min, egui::pos2(strip.right() - 1.0, strip.bottom()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        let (w, h) = d.size.points();
        let k = theme::SLD_THUMB_W / w;
        let pic_h = h * k;
        let row_h = pic_h + 2.0 + 2.0 * theme::SLD_ROW_PAD_Y;
        let view = self.shell6.slides_page.work.view.clone();
        let cur = self.shell6.slides_page.cur;
        let drag = egui::DragAndDrop::payload::<SlideDrag>(ui.ctx()).and_then(|p| if let SlideDrag::Slide(i) = *p { Some(i) } else { None });
        egui::ScrollArea::vertical().id_salt("slides_strip").auto_shrink([false, false]).show(&mut child, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::SLD_STRIP_PAD);
            for (i, s) in d.slides.iter().enumerate() {
                let (outer, _) = ui.allocate_exact_size(egui::vec2(inner.width(), row_h), egui::Sense::hover());
                let r = outer.shrink2(egui::vec2(theme::SLD_STRIP_PAD, 0.0));
                self.shell6.slides_page.rects.push((format!("Slide row {}", i + 1), r));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                let resp = ui.interact(r, egui::Id::unique(("slides_row", &s.id)), if author { egui::Sense::click_and_drag() } else { egui::Sense::click() });
                let on = i == cur;
                if on {
                    ui.painter().rect_filled(r, theme::SLD_ROW_RADIUS, c.accent_soft);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, theme::SLD_ROW_RADIUS, c.hover);
                }
                let n = if s.left_out { "\u{2013}".to_string() } else { view.first.get(i).map(|n| n.to_string()).unwrap_or_default() };
                let nx = r.left() + theme::SLD_ROW_PAD_L + theme::SLD_ROW_N_W;
                let ink = if on { c.accent } else { c.muted };
                let g = galley(ui, &n, theme::SLD_ROW_N, if on { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, None);
                ui.painter().galley(egui::pos2(nx - g.size().x, r.top() + theme::SLD_ROW_PAD_Y + 1.0), g, ink);
                let frame = egui::Rect::from_min_size(egui::pos2(nx + theme::SLD_ROW_GAP, r.top() + theme::SLD_ROW_PAD_Y), egui::vec2(theme::SLD_THUMB_W + 2.0, pic_h + 2.0));
                let pic = frame.shrink(1.0);
                self.paint_slide(&ui.painter_at(pic), d, i, 0, pic.min, k);
                if s.left_out {
                    // `.off .box { opacity: .4 }`: the row's own colour over it
                    let back = if on { c.accent_soft } else { c.surface };
                    ui.painter().rect_filled(pic, 0.0, back.gamma_multiply(1.0 - theme::SLD_THUMB_OFF));
                }
                ui.painter().rect_stroke(frame, theme::SLD_THUMB_RADIUS, theme::line(if on { c.accent } else { c.border }), egui::StrokeKind::Inside);
                if on {
                    ui.painter().rect_stroke(frame, theme::SLD_THUMB_RADIUS, theme::line(c.accent), egui::StrokeKind::Outside);
                }
                let parts = view.parts.get(i).copied().unwrap_or(1);
                let tag = if s.left_out { Some((words::LEFT_OUT.to_string(), String::new())) } else { (parts > 1).then(|| (words::n_slides(parts), words::goes_on(parts))) };
                if let Some((text, tip)) = tag {
                    let (back, ink) = theme::slide_tag();
                    let g = galley(ui, &text, theme::SLD_TAG_TEXT, theme::family_semibold(), ink, None);
                    let size = egui::vec2(g.size().x + 2.0 * theme::SLD_TAG_PAD, line_h(theme::SLD_TAG_TEXT));
                    let t = egui::Rect::from_min_size(r.max - theme::SLD_TAG_AT - size, size);
                    ui.painter().rect_filled(t, theme::SLD_TAG_RADIUS, back);
                    ui.painter().galley(t.center() - g.size() * theme::HALF, g, ink);
                    if !tip.is_empty() {
                        ui.interact(t, egui::Id::unique(("slides_tag", &s.id)), egui::Sense::hover()).on_hover_text(tip);
                    }
                }
                let mut on_button = false;
                if author && drag.is_none() && (resp.hovered() || ui.rect_contains_pointer(r)) {
                    let top = r.top() + theme::SLD_TAG_AT.y;
                    let mut x = r.right() - theme::SLD_TAG_AT.x;
                    for (k, (glyph, tip, act)) in [(theme::ph::X, words::DELETE, Act::DeleteSlide(i)), (theme::ph::COPY, words::DUPLICATE, Act::Duplicate(i))].into_iter().enumerate() {
                        let b = egui::Rect::from_min_size(egui::pos2(x - theme::SLD_ROW_BTN, top), egui::Vec2::splat(theme::SLD_ROW_BTN));
                        x = b.left() - theme::SLD_ROW_BTN_GAP;
                        let br = ui.interact(b, egui::Id::unique(("slides_row_btn", &s.id, k)), egui::Sense::click()).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
                        let hot = br.hovered();
                        ui.painter().rect(b, theme::SLD_TAG_RADIUS, c.surface, theme::line(if hot { c.accent } else { c.border }), egui::StrokeKind::Inside);
                        ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, glyph, egui::FontId::proportional(theme::SLD_TAG_TEXT), if hot { c.accent } else { c.text2 });
                        self.shell6.slides_page.rects.push((format!("{tip} slide {}", i + 1), b));
                        on_button |= hot;
                        if br.clicked() {
                            acts.push(act);
                        }
                    }
                }
                if resp.clicked() && !on_button {
                    acts.push(Act::Go(i));
                }
                if author {
                    if resp.secondary_clicked() {
                        let at = ui.input(|x| x.pointer.interact_pos()).unwrap_or(r.center());
                        acts.push(Act::Menu(Menu::Slide(i), egui::Rect::from_min_size(at, egui::Vec2::ZERO)));
                    }
                    if resp.dragged() && drag.is_none() && ui.input(|x| x.pointer.is_decidedly_dragging()) {
                        egui::DragAndDrop::set_payload(ui.ctx(), SlideDrag::Slide(i));
                    }
                    let over = ui.input(|x| x.pointer.interact_pos()).filter(|p| outer.contains(*p));
                    if let (Some(from), Some(p)) = (drag, over) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                        let before = p.y < r.center().y;
                        let y = if before { r.top() - theme::SLD_DROP_OUT } else { r.bottom() + theme::SLD_DROP_OUT - theme::SLD_DROP_H };
                        let line = egui::Rect::from_min_size(egui::pos2(r.left() + theme::SLD_ROW_PAD_L, y), egui::vec2(r.width() - theme::SLD_ROW_PAD_L - theme::SLD_ROW_PAD_R, theme::SLD_DROP_H));
                        ui.painter().rect_filled(line, theme::SLD_DROP_OUT, c.accent);
                        if ui.input(|x| x.pointer.any_released()) {
                            egui::DragAndDrop::clear_payload(ui.ctx());
                            let mut to = if before { i } else { i + 1 };
                            if from < to {
                                to -= 1;
                            }
                            acts.push(Act::Move(from, to));
                        }
                    }
                }
            }
            if author {
                ui.add_space(theme::SLD_STRIP_PAD);
                let s = button_size(ui, words::NEW_SLIDE_END, true);
                let (r, _) = ui.allocate_exact_size(egui::vec2(inner.width(), s.y), egui::Sense::hover());
                let r = r.shrink2(egui::vec2(theme::SLD_STRIP_PAD, 0.0));
                self.shell6.slides_page.rects.push(("New slide at the end".into(), r));
                if button(ui, r, words::NEW_SLIDE_END, Btn::Plain, true, None, m).clicked() {
                    acts.push(Act::Menu(Menu::NewSlide, r));
                }
            }
            ui.add_space(theme::SLD_STRIP_PAD);
        });
    }

    /// The open slide on the canvas, with its editing marks.
    fn slides_stage(&mut self, ui: &mut egui::Ui, stage: egui::Rect, d: &Deck, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let (w, h) = d.size.points();
        let k = ((stage.width() - theme::SLD_STAGE_FREE.x) / w).min((stage.height() - theme::SLD_STAGE_FREE.y) / h).max(theme::SLD_STAGE_MIN);
        let paper = egui::Rect::from_center_size(stage.center(), egui::vec2(w * k, h * k));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(stage));
        child.set_clip_rect(stage.intersect(ui.clip_rect()));
        let ui = &mut child;
        let back = ui.interact(stage, egui::Id::unique("slides_canvas"), egui::Sense::click());
        let cur = self.shell6.slides_page.cur;
        let sel = self.shell6.slides_page.sel;
        if back.clicked() && sel.is_some() {
            acts.push(Act::Pick(None));
        }
        ui.painter().add(m.shadow_lg.as_shape(paper, 0.0));
        ui.painter().rect_stroke(paper, 0.0, theme::line(m.c.border), egui::StrokeKind::Outside);
        self.paint_slide(ui.painter(), d, cur, 0, paper.min, k);
        self.shell6.slides_page.rects.push(("Slide".into(), paper));
        let Some(s) = d.slides.get(cur).filter(|_| author) else { return };
        let on_screen = |r: egui::Rect| egui::Rect::from_min_max(paper.min + r.min.to_vec2() * k, paper.min + r.max.to_vec2() * k);
        let main = theme::slide_ink(d.look.main());
        let grey = theme::slide_ink(spec::LINE_HEAD);
        self.slides_titles(ui, d, cur, paper, k, main, grey);
        if s.layout.is_plain() {
            return;
        }
        let drag = egui::DragAndDrop::payload::<SlideDrag>(ui.ctx()).filter(|p| !matches!(**p, SlideDrag::Slide(_)));
        for (i, space) in s.rects(d.size).iter().enumerate() {
            let r = on_screen(space.rect);
            self.shell6.slides_page.rects.push((format!("Space {}", i + 1), r));
            let it = s.item(i);
            let sense = if it.is_some() { egui::Sense::click_and_drag() } else { egui::Sense::click() };
            let resp = ui.interact(r, egui::Id::unique(("slides_space", &s.id, i)), sense).on_hover_cursor(egui::CursorIcon::PointingHand);
            let edge = |w: f32, colour: egui::Color32| {
                let out = (theme::SLD_EDGE_OUT + w * theme::HALF) * k;
                ui.painter().rect_stroke(r.expand(out), (theme::SLD_SLOT_RADIUS + theme::SLD_EDGE_OUT) * k, egui::Stroke::new(w * k, colour), egui::StrokeKind::Middle);
            };
            match it {
                None => {
                    let grey = theme::slide_ink(spec::INK_GHOST);
                    let stroke = egui::Stroke::new(theme::SLD_EMPTY_LINE * k, grey);
                    let path = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
                    ui.painter().extend(egui::Shape::dashed_line(&path, stroke, theme::SLD_EMPTY_DASH * k, theme::SLD_EMPTY_DASH * k));
                    let big = galley(ui, if space.small { words::EMPTY_KPI } else { words::EMPTY }, theme::SLD_EMPTY_TEXT * k, egui::FontFamily::Proportional, theme::slide_ink(spec::INK_SUB), Some(r.width()));
                    let small = (!space.small).then(|| galley(ui, words::EMPTY_SUB, theme::SLD_EMPTY_SMALL * k, egui::FontFamily::Proportional, theme::slide_ink(spec::INK_FOOT), Some(r.width())));
                    let all = big.size().y + small.as_ref().map_or(0.0, |g| g.size().y + theme::SLD_EMPTY_GAP * k);
                    let top = r.center().y - all * theme::HALF;
                    let bh = big.size().y;
                    ui.painter().galley(egui::pos2(r.center().x - big.size().x * theme::HALF, top), big, theme::slide_ink(spec::INK_SUB));
                    if let Some(g) = small {
                        ui.painter().galley(egui::pos2(r.center().x - g.size().x * theme::HALF, top + bh + theme::SLD_EMPTY_GAP * k), g, theme::slide_ink(spec::INK_FOOT));
                    }
                }
                Some(it) => {
                    if let What::Words { text, size } = &it.what {
                        if text.trim().is_empty() {
                            let head = if it.head { spec::HEAD_H } else { 0.0 };
                            let grey = theme::slide_ink(spec::INK_GHOST);
                            let g = galley(ui, words::WORDS_HINT, size.points() * k, egui::FontFamily::Proportional, grey, Some(r.width()));
                            ui.painter().galley(r.min + egui::vec2(0.0, head * k), g, grey);
                        }
                    }
                    if resp.dragged() && drag.is_none() && ui.input(|x| x.pointer.is_decidedly_dragging()) {
                        egui::DragAndDrop::set_payload(ui.ctx(), SlideDrag::Space(i));
                    }
                }
            }
            let over = drag.is_some() && ui.input(|x| x.pointer.interact_pos()).is_some_and(|p| r.contains(p));
            if over {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                ui.painter().rect_filled(r, theme::SLD_SLOT_RADIUS * k, main.gamma_multiply(theme::SLD_OVER_TINT));
                edge(theme::SLD_EDGE_OVER, main);
                if ui.input(|x| x.pointer.any_released()) {
                    if let Some(p) = egui::DragAndDrop::take_payload::<SlideDrag>(ui.ctx()) {
                        match &*p {
                            SlideDrag::New(what, _) => acts.push(Act::Put(i, what.clone())),
                            SlideDrag::Space(from) if *from != i => acts.push(Act::Swap(*from, i)),
                            _ => {}
                        }
                    }
                }
            } else if sel == Some(i) {
                edge(theme::SLD_EDGE_SEL, main);
            } else if resp.hovered() && drag.is_none() {
                edge(theme::SLD_EDGE_HOVER, grey);
            }
            let mut on_tool = false;
            if it.is_some() && drag.is_none() && (sel == Some(i) || ui.rect_contains_pointer(r)) {
                let size = (theme::SLD_TOOLS_BTN + egui::Vec2::splat(2.0)) * k;
                let b = egui::Rect::from_min_size(egui::pos2(r.right() - size.x, r.top() - theme::SLD_TOOLS_UP * k), size);
                let br = ui.interact(b, egui::Id::unique(("slides_take_off", &s.id, i)), egui::Sense::click()).on_hover_text(words::TAKE_OFF).on_hover_cursor(egui::CursorIcon::PointingHand);
                on_tool = br.hovered();
                ui.painter().rect(b, theme::SLD_TOOLS_RADIUS * k, theme::slide_ink(0xFFFFFF), egui::Stroke::new(k, theme::slide_ink(spec::LINE)), egui::StrokeKind::Inside);
                ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::SLD_TOOLS_TEXT * k), if on_tool { main } else { theme::slide_ink(spec::INK_SUB) });
                self.shell6.slides_page.rects.push((format!("Take off {}", i + 1), b));
                if br.clicked() {
                    acts.push(Act::TakeOff(i));
                }
            }
            if resp.clicked() && !on_tool {
                acts.push(Act::Pick(Some(i)));
            }
        }
    }

    /// The title and the line under it, typed on the slide itself.
    #[allow(clippy::too_many_arguments)]
    fn slides_titles(&mut self, ui: &mut egui::Ui, d: &Deck, cur: usize, paper: egui::Rect, k: f32, main: egui::Color32, grey: egui::Color32) {
        let Some(s) = d.slides.get(cur) else { return };
        let (w, _) = d.size.points();
        let plain = s.layout.is_plain();
        let filled = plain && d.cover == Cover::Colour;
        let shown = self.shell6.slides_page.work.view.titles.get(cur).cloned().unwrap_or_default();
        let (bottom, top) = deck::scene::cover_places(s.layout);
        let room = if plain { w * (1.0 - spec::COVER_RIGHT) - spec::COVER_EDGE } else { w - spec::EDGE - spec::TITLE_RIGHT };
        let left = if plain { spec::COVER_EDGE } else { spec::EDGE };
        for title in [true, false] {
            let field = if title { Field::Title(s.id.clone()) } else { Field::Sub(s.id.clone()) };
            let held = if title { shown.as_str() } else { s.sub.as_str() };
            let mut text = self.shell6.slides_page.text_of(&field, held);
            let (pt, lead) = match (title, plain) {
                (true, true) => (spec::COVER_PT, spec::TITLE_LEADING),
                (true, false) => (spec::TITLE_PT, spec::TITLE_LEADING),
                (false, true) => (spec::COVER_SUB_PT, spec::COVER_SUB_LEADING),
                (false, false) => (spec::SUB_PT, spec::LEADING),
            };
            let family = if title { theme::family_semibold() } else { egui::FontFamily::Proportional };
            let ink = theme::slide_ink(match (title, plain, filled) {
                (_, _, true) => 0xFFFFFF,
                (true, true, false) => d.look.main(),
                (true, false, _) => spec::INK,
                (false, true, _) => spec::INK_HEAD,
                (false, false, _) => spec::INK_SUB,
            });
            let laid = |ui: &egui::Ui, t: &str, colour: egui::Color32| {
                let mut job = egui::text::LayoutJob::simple(t.to_string(), egui::FontId::new(pt * k, family.clone()), colour, room * k);
                job.sections.iter_mut().for_each(|s| s.format.line_height = Some(pt * lead * k));
                ui.fonts_mut(|f| f.layout_job(job))
            };
            let tall = (laid(ui, &text, ink).size().y / k).max(pt * lead);
            let y = match (title, plain) {
                (true, true) => bottom - tall,
                (true, false) => spec::TITLE_TOP,
                (false, true) => top,
                (false, false) => spec::SUB_TOP,
            };
            let r = egui::Rect::from_min_size(paper.min + egui::vec2(left, y) * k, egui::vec2(room, tall) * k);
            self.shell6.slides_page.rects.push((if title { "Slide title" } else { "Slide line" }.into(), r));
            let id = egui::Id::unique(("slides_text", &field));
            let want = self.shell6.slides_page.focus.as_ref() == Some(&field);
            if want {
                self.shell6.slides_page.focus = None;
                ui.memory_mut(|x| x.request_focus(id));
            }
            if want || ui.memory(|x| x.has_focus(id)) {
                // the drawn words make room for the box
                ui.painter().rect_filled(r, 0.0, if filled { main } else { theme::slide_ink(0xFFFFFF) });
                let one_line = title || !plain;
                if one_line && ui.input(|x| x.key_pressed(egui::Key::Enter)) {
                    ui.memory_mut(|x| x.surrender_focus(id));
                }
                let mut layouter = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _: f32| laid(ui, t.as_str(), ink);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
                let mut edit = egui::TextEdit::multiline(&mut text).id(id).frame(egui::Frame::NONE).margin(egui::epaint::MarginF32::ZERO).desired_width(r.width()).desired_rows(1).layouter(&mut layouter);
                if one_line {
                    edit = edit.return_key(None);
                }
                let resp = child.add(edit);
                let ring = if filled { theme::slide_ink(0xFFFFFF) } else { main };
                ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(theme::SLD_EDGE_SEL * k, ring), egui::StrokeKind::Outside);
                self.shell6.slides_page.typed(&resp, field, text);
                continue;
            }
            let resp = ui.interact(r, id.with("open"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::Text);
            if held.trim().is_empty() && (title || plain) {
                let ghost = if filled { theme::slide_ink(0xFFFFFF) } else { theme::slide_ink(spec::INK_GHOST) };
                let g = laid(ui, if title { words::TITLE_HINT } else { words::SUB_HINT }, ghost);
                ui.painter().galley(r.min, g, ghost);
            }
            if resp.hovered() {
                ui.painter().rect_stroke(r, 0.0, egui::Stroke::new(k, grey), egui::StrokeKind::Outside);
            }
            if resp.clicked() {
                self.shell6.slides_page.focus = Some(field);
                self.shell6.slides_page.sel = None;
                ui.ctx().request_repaint();
            }
        }
    }

    fn slides_notes(&mut self, ui: &mut egui::Ui, r: egui::Rect, d: &Deck, m: &Mc) {
        let c = &m.c;
        ui.painter().rect_filled(r, 0.0, c.surface);
        ui.painter().hline(r.x_range(), r.top() + 0.5, theme::line(c.border));
        let Some(s) = d.slides.get(self.shell6.slides_page.cur) else { return };
        let inner = egui::Rect::from_min_max(r.min + theme::SLD_NOTES_PAD + egui::vec2(0.0, 1.0), r.max - theme::SLD_NOTES_PAD);
        let g = galley(ui, words::NOTES, theme::SLD_LAB, theme::family_semibold(), c.muted, Some(inner.width()));
        let top = inner.top() + g.size().y + theme::SLD_LAB_GAP;
        ui.painter().galley(inner.min, g, c.muted);
        let area = egui::Rect::from_min_max(egui::pos2(inner.left(), top), inner.max);
        self.slides_area(ui, area, Field::Notes(s.id.clone()), &s.notes, words::NOTES_HINT, theme::SLD_AREA_PAD, m);
        self.shell6.slides_page.rects.push(("Speaker notes".into(), area));
    }

    /// A `textarea` in `r`; what is typed goes into the deck when it loses the keyboard. It remembers where the cursor was.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn slides_area(&mut self, ui: &mut egui::Ui, r: egui::Rect, field: Field, held: &str, hint: &str, pad: egui::Vec2, m: &Mc) {
        let c = &m.c;
        let id = egui::Id::unique(("slides_text", &field));
        if self.shell6.slides_page.focus.as_ref() == Some(&field) {
            self.shell6.slides_page.focus = None;
            ui.memory_mut(|x| x.request_focus(id));
        }
        let focused = ui.memory(|x| x.has_focus(id));
        ui.painter().rect(r, theme::MODEL_FIELD_RADIUS, c.surface, theme::line(if focused { c.accent } else { c.border }), egui::StrokeKind::Inside);
        let inner = r.shrink2(pad + egui::Vec2::splat(1.0));
        let mut text = self.shell6.slides_page.text_of(&field, held);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(r.shrink(1.0).intersect(ui.clip_rect()));
        let out = egui::ScrollArea::vertical().id_salt(id.with("scroll")).auto_shrink([false, false]).show(&mut child, |ui| {
            egui::TextEdit::multiline(&mut text)
                .id(id)
                .frame(egui::Frame::NONE)
                .margin(egui::epaint::MarginF32::ZERO)
                .desired_width(inner.width())
                .min_size(inner.size())
                .font(egui::FontId::proportional(theme::SLD_TEXT))
                .text_color(c.text)
                .hint_text(egui::RichText::new(hint).size(theme::SLD_TEXT).color(c.muted))
                .show(ui)
        });
        if let (Field::Words(_), Some(at)) = (&field, out.inner.cursor_range) {
            self.shell6.slides_page.cursor = Some(at.primary.index.0);
        }
        self.shell6.slides_page.typed(&out.inner.response, field, text);
    }

    /// The menus over the page.
    fn slides_menus(&mut self, ctx: &egui::Context, book: &SlideBook, acts: &mut Vec<Act>) {
        let (Some(menu), Some(anchor)) = (self.shell6.slides_page.menu, self.shell6.slides_page.anchor) else { return };
        let m = colours(self.dark_mode);
        let author = !self.shell6.mode.is_read_only();
        let mut rects = Vec::new();
        let close = match menu {
            Menu::Decks => {
                let n = book.decks.len();
                let mut lines: Vec<Line> = book.decks.iter().enumerate().map(|(i, d)| Line { hint: if i == book.open { "\u{2713}".into() } else { String::new() }, ..line(d.name.clone()) }).collect();
                if author {
                    if n > 0 {
                        lines.push(sep());
                    }
                    lines.extend([line(words::DECK_EMPTY), line(words::DECK_BUILD)]);
                    if n > 0 {
                        lines.extend([line(words::DECK_COPY), line(words::DECK_RENAME), line(words::DECK_DELETE)]);
                    }
                }
                let (picked, close) = pop_menu(ctx, "Decks", anchor, theme::SLD_MENU_DECKS_W, Some(words::DECKS), &lines, &m, &mut rects);
                if let Some(i) = picked {
                    acts.push(match lines[i].label.as_str() {
                        _ if i < n => Act::OpenDeck(i),
                        words::DECK_EMPTY => Act::NewDeck,
                        words::DECK_BUILD => Act::Build { new_deck: true },
                        words::DECK_COPY => Act::CopyDeck,
                        words::DECK_RENAME => Act::RenameDeck,
                        _ => Act::DeleteDeck,
                    });
                }
                close
            }
            Menu::CopyFrom => {
                let from: Vec<usize> = (0..book.decks.len()).filter(|i| !book.decks[*i].slides.is_empty()).collect();
                let lines: Vec<Line> = from.iter().map(|i| line(book.decks[*i].name.clone())).collect();
                let (picked, close) = pop_menu(ctx, "Copy from", anchor, theme::SLD_MENU_DECKS_W, Some(words::COPY_FROM), &lines, &m, &mut rects);
                if let Some(i) = picked.and_then(|i| from.get(i)) {
                    acts.push(Act::CopyFrom(*i));
                }
                close
            }
            Menu::Slide(i) => {
                let Some((s, last)) = book.deck().and_then(|d| Some((d.slides.get(i)?, d.slides.len() - 1))) else {
                    self.shell6.slides_page.menu = None;
                    return;
                };
                let lines = [
                    line(words::DUPLICATE),
                    line(if s.left_out { words::PUT_IN } else { words::LEAVE_OUT }),
                    Line { off: (i == 0).then_some(words::FIRST_SLIDE), ..line(words::MOVE_UP) },
                    Line { off: (i == last).then_some(words::LAST_SLIDE), ..line(words::MOVE_DOWN) },
                    sep(),
                    line(words::DELETE),
                ];
                let (picked, close) = pop_menu(ctx, "Slide", anchor, theme::SLD_MENU_SLIDE_W, Some(&format!("Slide {}", i + 1)), &lines, &m, &mut rects);
                match picked {
                    Some(0) => acts.push(Act::Duplicate(i)),
                    Some(1) => acts.push(Act::LeaveOut(i)),
                    Some(2) if i > 0 => acts.push(Act::Move(i, i - 1)),
                    Some(3) => acts.push(Act::Move(i, i + 1)),
                    Some(5) => acts.push(Act::DeleteSlide(i)),
                    _ => {}
                }
                close
            }
            Menu::NewSlide => {
                let screen = ctx.content_rect();
                let w = theme::SLD_MENU_NEW_W;
                let at = egui::pos2(anchor.left().min(screen.right() - w - theme::RIBBON_MENU_SCREEN_PAD), anchor.bottom() + theme::RIBBON_MENU_DROP);
                let mut picked = None;
                let card = egui::Area::new(egui::Id::unique("slides_new_menu")).order(egui::Order::Foreground).fade_in(false).fixed_pos(at).constrain_to(screen).show(ctx, |ui| {
                    egui::Frame::NONE.fill(m.c.surface).stroke(theme::line(m.c.border)).corner_radius(theme::RIBBON_MENU_RADIUS).shadow(m.shadow_lg).inner_margin(theme::SLD_MENU_NEW_PAD).show(ui, |ui| {
                        ui.set_width(w - 2.0 * theme::SLD_MENU_NEW_PAD - 2.0);
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        super::slides_panel::cap(ui, words::NEW_SLIDE_CAP, &m);
                        picked = super::slides_panel::layout_grid(ui, None, &m, &mut rects);
                    })
                });
                acts.extend(picked.map(Act::AddSlide));
                let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !card.response.rect.contains(p) && !anchor.contains(p)));
                picked.is_some() || outside || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            }
        };
        self.shell6.slides_page.rects.extend(rects);
        if close {
            self.shell6.slides_page.menu = None;
        }
    }

    /// Delete takes the picked item off; the arrow keys and Page Up / Page Down go through the slides. Not while a text box, a menu or
    /// a window has the keyboard.
    fn slides_keys(&mut self, ctx: &egui::Context, book: &SlideBook, acts: &mut Vec<Act>) {
        let p = &self.shell6.slides_page;
        if p.menu.is_some() || p.busy() || ctx.egui_wants_keyboard_input() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let Some(d) = book.deck().filter(|d| !d.slides.is_empty()) else { return };
        let hit = |ks: [egui::Key; 2]| ctx.input(|i| i.modifiers.is_none() && ks.iter().any(|k| i.key_pressed(*k)));
        if hit([egui::Key::Delete, egui::Key::Delete]) && !self.shell6.mode.is_read_only() {
            if let Some(i) = p.sel.filter(|i| d.slides.get(p.cur).is_some_and(|s| s.item(*i).is_some())) {
                acts.push(Act::TakeOff(i));
            }
        }
        if hit([egui::Key::ArrowDown, egui::Key::PageDown]) && p.cur + 1 < d.slides.len() {
            acts.push(Act::Go(p.cur + 1));
        }
        if hit([egui::Key::ArrowUp, egui::Key::PageUp]) && p.cur > 0 {
            acts.push(Act::Go(p.cur - 1));
        }
    }
}
