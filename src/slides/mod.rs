//! The Slides page's decks (Slide Deck Studio): what a deck is made of, its fixed layouts, and every change to it. Nothing here draws
//! or works a number out: `content` holds the numbers of an item, `scene` lays a slide out for the screen and the PDF, `pptx` writes
//! the PowerPoint file. A slide is measured in points: one pixel of the approved design is one point in PowerPoint.

pub mod checks;
pub mod content;
pub mod draft;
pub mod pdf;
pub mod pptx;
pub mod scene;
pub mod theme_file;
pub mod titles;

use crate::charts::colours::HexColour;
use crate::dashboard::{DashItemKind, ImageSpec, PageFilter};
use content::SlideData;
use egui::Rect;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The design's numbers (slides.css and SD.rects of the approved sample), in points.
pub mod spec {
    pub const H: f32 = 540.0;
    pub const W_WIDE: f32 = 960.0;
    pub const W_NARROW: f32 = 720.0;
    /// The left and right edge of a slide with items, and of a title slide.
    pub const EDGE: f32 = 44.0;
    pub const COVER_EDGE: f32 = 56.0;
    /// `right: 150px` of a title, which leaves room for the logo.
    pub const TITLE_RIGHT: f32 = 150.0;
    pub const TITLE_TOP: f32 = 28.0;
    pub const TITLE_PT: f32 = 25.0;
    pub const TITLE_LEADING: f32 = 1.15;
    pub const SUB_TOP: f32 = 62.0;
    pub const SUB_PT: f32 = 14.0;
    /// The top of the space for items, without and with a line under the title.
    pub const BOX_TOP: f32 = 84.0;
    pub const BOX_TOP_SUB: f32 = 104.0;
    pub const BOX_BOTTOM: f32 = 48.0;
    /// Half the gap between two spaces.
    pub const GAP: f32 = 9.0;
    pub const HEAD_H: f32 = 24.0;
    pub const HEAD_PT: f32 = 13.0;
    pub const TABLE_HEAD_H: f32 = 24.0;
    pub const TABLE_ROW_H: f32 = 23.0;
    pub const TABLE_NOTE_H: f32 = 18.0;
    pub const TABLE_PT: f32 = 12.0;
    pub const CELL_PAD: f32 = 9.0;
    pub const NOTE_PT: f32 = 9.5;
    /// A KPI card taller than this is the large one.
    pub const KPI_BIG: f32 = 170.0;
    pub const COVER_PT: f32 = 40.0;
    pub const COVER_SUB_PT: f32 = 18.0;
    pub const COVER_SUB_LEADING: f32 = 1.6;
    /// The bottom of the title and the top of the words under it, on a title slide and on a section slide.
    pub const COVER_TITLE: (f32, f32) = (268.0, 290.0);
    pub const CLOSING_TITLE: (f32, f32) = (206.0, 226.0);
    /// The share of the width a title slide's words leave free on the right.
    pub const COVER_RIGHT: f32 = 0.2;
    pub const LEADING: f32 = 1.35;
    pub const INK: u32 = 0x0F172A;
    pub const INK_ITEM: u32 = 0x1E293B;
    pub const INK_HEAD: u32 = 0x334155;
    pub const INK_SUB: u32 = 0x475569;
    pub const INK_FOOT: u32 = 0x64748B;
    pub const INK_GHOST: u32 = 0x94A3B8;
    pub const LINE: u32 = 0xE2E8F0;
    pub const LINE_HEAD: u32 = 0xCBD5E1;
    pub const FILL_HEAD: u32 = 0xF1F5F9;
    pub const FILL_CARD: u32 = 0xF8FAFC;
    pub const GREEN: u32 = 0x15803D;
    pub const AMBER: u32 = 0xB45309;
    pub const RED: u32 = 0xB91C1C;
    /// rgba(15,23,42,.06) over white: the watermark.
    pub const WATERMARK: u32 = 0xF1F1F2;
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SlideSize {
    #[default]
    Wide,
    Narrow,
}

impl SlideSize {
    pub const ALL: [SlideSize; 2] = [SlideSize::Wide, SlideSize::Narrow];

    pub fn label(self) -> &'static str {
        match self {
            SlideSize::Wide => "16:9",
            SlideSize::Narrow => "4:3",
        }
    }

    /// Width and height in points.
    pub fn points(self) -> (f32, f32) {
        (if self == SlideSize::Wide { spec::W_WIDE } else { spec::W_NARROW }, spec::H)
    }
}

/// The colours of a deck: the first one is the deck's own colour, all eight are the charts'.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Look {
    pub name: String,
    pub colours: [HexColour; 8],
}

impl Look {
    pub fn main(&self) -> u32 {
        self.colours[0].0
    }

    pub fn palette(&self) -> [u32; 8] {
        self.colours.map(|c| c.0)
    }

    fn of(name: &str, c: [u32; 8]) -> Look {
        Look { name: name.to_string(), colours: c.map(HexColour) }
    }

    /// The three looks of the design.
    pub fn built_in() -> [Look; 3] {
        [
            Look::of("Royal blue", [0x1F5FAD, 0x5B93D6, 0x174A87, 0x8DB6E8, 0x3E7CC4, 0x0E3A6E, 0xA9C8EC, 0x0E7490]),
            Look::of("Teal", [0x0F766E, 0x14B8A6, 0x0D9488, 0x2DD4BF, 0x115E59, 0x0E7490, 0x5EEAD4, 0x134E4A]),
            Look::of("Slate", [0x334155, 0x64748B, 0x0F172A, 0x94A3B8, 0x475569, 0x1E293B, 0xB6C2D1, 0x0E7490]),
        ]
    }
}

impl Default for Look {
    fn default() -> Self {
        let [blue, _, _] = Look::built_in();
        blue
    }
}

/// How title and section slides are drawn.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Cover {
    #[default]
    Colour,
    White,
}

/// The fonts every office computer has. A font read from a PowerPoint file is added to the list of the deck that uses it.
pub const FONTS: [&str; 3] = ["Segoe UI", "Calibri", "Arial"];

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LayoutKind {
    Title,
    #[default]
    One,
    Two,
    Cards1,
    Cards2,
    Three,
    Four,
    Closing,
}

/// A space of a layout, in parts of the room under the title. A small one holds a KPI card only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub small: bool,
}

/// A space on the slide, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotRect {
    pub rect: Rect,
    pub small: bool,
}

impl LayoutKind {
    pub const ALL: [LayoutKind; 8] = [LayoutKind::Title, LayoutKind::One, LayoutKind::Two, LayoutKind::Cards1, LayoutKind::Cards2, LayoutKind::Three, LayoutKind::Four, LayoutKind::Closing];

    pub fn label(self) -> &'static str {
        match self {
            LayoutKind::Title => "Title slide",
            LayoutKind::One => "One item",
            LayoutKind::Two => "Two items",
            LayoutKind::Cards1 => "4 cards + 1",
            LayoutKind::Cards2 => "4 cards + 2",
            LayoutKind::Three => "1 large + 2",
            LayoutKind::Four => "Four items",
            LayoutKind::Closing => "Section or end",
        }
    }

    /// Words only: a title slide or a section slide.
    pub fn is_plain(self) -> bool {
        matches!(self, LayoutKind::Title | LayoutKind::Closing)
    }

    /// The layout's spaces; `split` is the width of the left side of "Two items", in percent.
    pub fn spaces(self, split: u8) -> Vec<Space> {
        let s = |x: f32, y: f32, w: f32, h: f32| Space { x, y, w, h, small: false };
        let cards = || (0..4).map(|i| Space { x: i as f32 / 4.0, y: 0.0, w: 0.25, h: 0.24, small: true });
        match self {
            LayoutKind::Title | LayoutKind::Closing => Vec::new(),
            LayoutKind::One => vec![s(0.0, 0.0, 1.0, 1.0)],
            LayoutKind::Two => {
                let k = split.clamp(SPLIT_MIN, SPLIT_MAX) as f32 / 100.0;
                vec![s(0.0, 0.0, k, 1.0), s(k, 0.0, 1.0 - k, 1.0)]
            }
            LayoutKind::Cards1 => cards().chain([s(0.0, 0.24, 1.0, 0.76)]).collect(),
            LayoutKind::Cards2 => cards().chain([s(0.0, 0.24, 0.5, 0.76), s(0.5, 0.24, 0.5, 0.76)]).collect(),
            LayoutKind::Three => vec![s(0.0, 0.0, 0.6, 1.0), s(0.6, 0.0, 0.4, 0.5), s(0.6, 0.5, 0.4, 0.5)],
            LayoutKind::Four => vec![s(0.0, 0.0, 0.5, 0.5), s(0.5, 0.0, 0.5, 0.5), s(0.0, 0.5, 0.5, 0.5), s(0.5, 0.5, 0.5, 0.5)],
        }
    }
}

pub const SPLIT_MIN: u8 = 30;
pub const SPLIT_MAX: u8 = 70;
pub const SPLIT_NEW: u8 = 55;

/// What happens to a table with more rows than its space holds.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LongTable {
    /// The largest rows, and one line with the rest added up.
    #[default]
    Top,
    /// The table goes on over the next slides.
    Next,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum WordSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl WordSize {
    pub const ALL: [WordSize; 3] = [WordSize::Small, WordSize::Medium, WordSize::Large];

    pub fn label(self) -> &'static str {
        match self {
            WordSize::Small => "Small",
            WordSize::Medium => "Medium",
            WordSize::Large => "Large",
        }
    }

    pub fn points(self) -> f32 {
        match self {
            WordSize::Small => 13.0,
            WordSize::Medium => 15.0,
            WordSize::Large => 18.0,
        }
    }
}

/// What an item of a slide shows.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum What {
    /// A chart, a table, a KPI card or a picture: the same kinds as on a dashboard, so the numbers come from the same place.
    Item(DashItemKind),
    /// A text box: "- " starts a bullet, `**bold**`, `{{measure}}` a live number.
    Words { text: String, size: WordSize },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SlideItem {
    pub id: String,
    pub what: What,
    /// Show the item's name above it (charts and tables).
    pub head: bool,
    /// The name on the slide; `None` is the item's own.
    pub name: Option<String>,
    pub long: LongTable,
    /// The unit a table shows money in; `None` is the app's usual one.
    pub unit: Option<crate::dashboard::ItemUnit>,
}

impl SlideItem {
    pub fn is_kpi(&self) -> bool {
        matches!(self.what, What::Item(DashItemKind::Kpi(_)))
    }

    pub fn is_words(&self) -> bool {
        matches!(self.what, What::Words { .. })
    }

    pub fn is_table(&self) -> bool {
        matches!(self.what, What::Item(DashItemKind::Pivot(_)))
    }

    /// The `{{names}}` in a text box, each once, in order.
    pub fn live_names(&self) -> Vec<String> {
        match &self.what {
            What::Words { text, .. } => live_names(text),
            What::Item(_) => Vec::new(),
        }
    }

    /// The key of the rest of a long table ("Other") among a deck's numbers.
    pub fn rest_key(&self) -> String {
        format!("{}.rest", self.id)
    }

    /// The key of the `k`-th live number of a text box.
    pub fn live_key(&self, k: usize) -> String {
        format!("{}.t{k}", self.id)
    }
}

/// The `{{names}}` of a text, each once, in order.
pub fn live_names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find("{{") {
        let after = &rest[a + 2..];
        let Some(b) = after.find("}}") else { break };
        let name = after[..b].trim().to_string();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
        rest = &after[b + 2..];
    }
    out
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleFrom {
    /// The typed title.
    Own,
    /// One of the three titles written from the numbers (0, 1, 2).
    Idea(u8),
}

/// The slide shows only the rows with these values of one field.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ShowOnly {
    pub field: PageFilter,
    pub values: Vec<String>,
}

impl ShowOnly {
    /// "Corporate", "Corporate, SME".
    pub fn words(&self) -> String {
        self.values.join(", ")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Slide {
    pub id: String,
    pub layout: LayoutKind,
    pub title: String,
    /// The line under the title; a section slide's words, one line each.
    pub sub: String,
    /// One entry per space of the layout.
    pub items: Vec<Option<SlideItem>>,
    pub notes: String,
    pub filter: Option<ShowOnly>,
    pub split: u8,
    pub title_from: TitleFrom,
    /// Not in the file.
    pub left_out: bool,
}

impl Slide {
    /// Where the spaces of this slide are, in points.
    pub fn rects(&self, size: SlideSize) -> Vec<SlotRect> {
        slot_rects(self.layout, self.split, !self.sub.trim().is_empty(), size)
    }

    pub fn items(&self) -> impl Iterator<Item = (usize, &SlideItem)> {
        self.items.iter().enumerate().filter_map(|(i, x)| x.as_ref().map(|x| (i, x)))
    }

    pub fn item(&self, i: usize) -> Option<&SlideItem> {
        self.items.get(i).and_then(|x| x.as_ref())
    }

    pub fn item_mut(&mut self, i: usize) -> Option<&mut SlideItem> {
        self.items.get_mut(i).and_then(|x| x.as_mut())
    }
}

/// The spaces of a layout on a slide of `size`, in points (SD.rects of the design).
pub fn slot_rects(layout: LayoutKind, split: u8, has_sub: bool, size: SlideSize) -> Vec<SlotRect> {
    let (w, h) = size.points();
    let top = if has_sub { spec::BOX_TOP_SUB } else { spec::BOX_TOP };
    let (bw, bh) = (w - 2.0 * spec::EDGE, h - spec::BOX_BOTTOM - top);
    layout
        .spaces(split)
        .into_iter()
        .map(|s| {
            let gap = |on: bool| if on { spec::GAP } else { 0.0 };
            let (l, t) = (gap(s.x > 0.001), gap(s.y > 0.001));
            let (r, b) = (gap(s.x + s.w < 0.999), gap(s.y + s.h < 0.999));
            let min = egui::pos2(spec::EDGE + s.x * bw + l, top + s.y * bh + t);
            SlotRect { rect: Rect::from_min_size(min, egui::vec2(s.w * bw - l - r, s.h * bh - t - b)), small: s.small }
        })
        .collect()
}

/// The numbers of a frozen deck, as they were.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FrozenDeck {
    /// When it was frozen, as written ("25 Dec 2026 23:20").
    pub at: String,
    /// The as-of date the footer shows.
    pub as_of: String,
    /// By item id (see `SlideItem::rest_key` and `live_key`).
    pub items: BTreeMap<String, SlideData>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Deck {
    pub id: String,
    pub name: String,
    pub size: SlideSize,
    pub look: Look,
    pub cover: Cover,
    pub font: String,
    pub logo: Option<ImageSpec>,
    pub show_logo: bool,
    pub footer: String,
    pub number: bool,
    pub as_of: bool,
    pub watermark: crate::report_studio::Watermark,
    pub frozen: Option<FrozenDeck>,
    pub slides: Vec<Slide>,
}

impl Deck {
    pub fn slide(&self, id: &str) -> Option<(usize, &Slide)> {
        self.slides.iter().enumerate().find(|(_, s)| s.id == id)
    }
}

/// Every deck of a project.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct SlideBook {
    pub decks: Vec<Deck>,
    /// The deck that is open, by position.
    pub open: usize,
    /// The number the next slide, item or deck is named by; never used twice.
    pub next_id: u64,
}

pub mod words {
    pub const NEW_DECK: &str = "New deck";
    pub const FROM_DASHBOARD: &str = "Deck from the dashboard";
    pub const FULL: &str = "This slide is full, so a new slide was added";
    pub const SLIDE_GONE: &str = "Slide deleted. Ctrl+Z brings it back";
    pub const DECK_GONE: &str = "Deck deleted. Ctrl+Z brings it back";
    pub const KPI_SPACE: &str = "This space is for a KPI card. Drop the item in the larger space below";
    pub const PLAIN_SLIDE: &str = "This slide has words only. Pick another layout to put things on it";

    /// "2 items do not fit this layout and were taken off. Ctrl+Z brings them back"
    pub fn taken_off(n: usize) -> String {
        if n == 1 {
            "1 item does not fit this layout and was taken off. Ctrl+Z brings it back".to_string()
        } else {
            format!("{n} items do not fit this layout and were taken off. Ctrl+Z brings them back")
        }
    }
}

/// What `SlideBook::add_item` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    /// Into this space of the slide.
    Space(usize),
    /// The slide was full: on a new slide at this position.
    NewSlide(usize),
}

impl SlideBook {
    pub fn new_id(&mut self) -> String {
        self.next_id += 1;
        format!("s{}", self.next_id)
    }

    /// The open deck; `None` in a project that has no deck yet.
    pub fn deck(&self) -> Option<&Deck> {
        self.decks.get(self.open).or_else(|| self.decks.first())
    }

    pub fn deck_mut(&mut self) -> Option<&mut Deck> {
        let i = if self.open < self.decks.len() { self.open } else { 0 };
        self.decks.get_mut(i)
    }

    pub fn new_slide(&mut self, layout: LayoutKind, title: &str) -> Slide {
        Slide {
            id: self.new_id(),
            layout,
            title: title.to_string(),
            sub: String::new(),
            items: vec![None; layout.spaces(SPLIT_NEW).len()],
            notes: String::new(),
            filter: None,
            split: SPLIT_NEW,
            title_from: TitleFrom::Own,
            left_out: false,
        }
    }

    pub fn new_item(&mut self, what: What) -> SlideItem {
        let head = !matches!(&what, What::Words { .. } | What::Item(DashItemKind::Kpi(_)) | What::Item(DashItemKind::Image(_)));
        SlideItem { id: self.new_id(), what, head, name: None, long: LongTable::Top, unit: None }
    }

    /// Adds a deck and opens it. `like` gives the look, the logo and the footer of a deck there already is.
    pub fn add_deck(&mut self, name: &str) -> usize {
        let like = self.deck().cloned();
        let id = self.new_id();
        let new = match like {
            Some(d) => Deck { id, name: name.to_string(), frozen: None, slides: Vec::new(), ..d },
            None => Deck {
                id,
                name: name.to_string(),
                size: SlideSize::Wide,
                look: Look::default(),
                cover: Cover::Colour,
                font: FONTS[0].to_string(),
                logo: None,
                show_logo: true,
                footer: String::new(),
                number: true,
                as_of: true,
                watermark: Default::default(),
                frozen: None,
                slides: Vec::new(),
            },
        };
        self.decks.push(new);
        self.open = self.decks.len() - 1;
        self.open
    }

    /// Gives a copied slide and its items names of their own.
    fn renamed(&mut self, mut s: Slide) -> (Slide, Vec<(String, String)>) {
        s.id = self.new_id();
        let mut names = Vec::new();
        for it in s.items.iter_mut().flatten() {
            let new = self.new_id();
            names.push((std::mem::replace(&mut it.id, new.clone()), new));
        }
        (s, names)
    }

    /// A copy of the open deck (its frozen numbers too), opened.
    pub fn copy_deck(&mut self) -> Option<usize> {
        let mut d = self.deck()?.clone();
        d.id = self.new_id();
        d.name = format!("{} (copy)", d.name);
        d.slides = std::mem::take(&mut d.slides)
            .into_iter()
            .map(|s| {
                let (s, names) = self.renamed(s);
                carry_frozen(&mut d.frozen, &names);
                s
            })
            .collect();
        self.decks.push(d);
        self.open = self.decks.len() - 1;
        Some(self.open)
    }

    /// The slides of deck `from` put into the open deck, with names of their own.
    pub fn copy_slides_from(&mut self, from: usize) -> Option<()> {
        let slides = self.decks.get(from)?.slides.clone();
        let slides: Vec<Slide> = slides.into_iter().map(|s| self.renamed(s).0).collect();
        self.deck_mut()?.slides.extend(slides);
        Some(())
    }

    pub fn delete_deck(&mut self) {
        let i = self.open;
        if i < self.decks.len() {
            self.decks.remove(i);
        }
        self.open = 0;
    }

    /// Puts slides after position `at` (`None`: at the end) of the open deck; the position of the first of them.
    pub fn insert(&mut self, at: Option<usize>, slides: Vec<Slide>) -> Option<usize> {
        let d = self.deck_mut()?;
        let i = at.map_or(d.slides.len(), |a| (a + 1).min(d.slides.len()));
        d.slides.splice(i..i, slides);
        Some(i)
    }

    pub fn duplicate(&mut self, i: usize) -> Option<usize> {
        let s = self.deck()?.slides.get(i)?.clone();
        let (s, names) = self.renamed(s);
        let d = self.deck_mut()?;
        carry_frozen(&mut d.frozen, &names);
        self.insert(Some(i), vec![s])
    }

    /// Moves slide `from` so that it is at position `to`.
    pub fn move_slide(&mut self, from: usize, to: usize) -> bool {
        let Some(d) = self.deck_mut() else { return false };
        if from == to || from >= d.slides.len() || to >= d.slides.len() {
            return false;
        }
        let s = d.slides.remove(from);
        d.slides.insert(to, s);
        true
    }

    /// Puts `what` on slide `at`: into the picked empty space, else the first that fits, else on a new slide after it.
    pub fn add_item(&mut self, at: usize, picked: Option<usize>, what: What, title: &str) -> Option<Added> {
        let mut item = self.new_item(what);
        let d = self.deck_mut()?;
        let spaces = d.slides.get(at).map(|s| s.layout.spaces(s.split)).unwrap_or_default();
        if let Some(s) = d.slides.get_mut(at) {
            s.items.resize(spaces.len(), None);
            let free = |i: usize| s.items.get(i).is_some_and(|x| x.is_none()) && (!spaces[i].small || item.is_kpi());
            if let Some(i) = picked.filter(|i| free(*i)).or_else(|| (0..spaces.len()).find(|i| free(*i))) {
                s.items[i] = Some(item);
                return Some(Added::Space(i));
            }
        }
        // on a slide of its own the title says its name
        let words = item.is_words();
        item.head = false;
        let mut s = self.new_slide(LayoutKind::One, if words { "" } else { title });
        s.items = vec![Some(item)];
        let i = self.insert(if at < self.deck()?.slides.len() { Some(at) } else { None }, vec![s])?;
        Some(Added::NewSlide(i))
    }
}

/// A copied item of a frozen deck keeps the numbers of the one it was copied from.
fn carry_frozen(frozen: &mut Option<FrozenDeck>, names: &[(String, String)]) {
    let Some(f) = frozen else { return };
    for (old, new) in names {
        let mine: Vec<(String, SlideData)> = f.items.iter().filter(|(k, _)| k.strip_prefix(old.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('.'))).map(|(k, v)| (format!("{new}{}", &k[old.len()..]), v.clone())).collect();
        f.items.extend(mine);
    }
}

/// Writes a finished file through a temporary one, so a failure leaves no half-written file. `reader` is the program that may hold it open.
fn write_file(path: &std::path::Path, bytes: &[u8], reader: &str) -> anyhow::Result<()> {
    use anyhow::Context;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".part");
    let tmp = std::path::PathBuf::from(tmp);
    crate::whole_file::write_through(&tmp, bytes).with_context(|| format!("The file {} could not be written. Check that the folder can be written to and has room.", path.display()))?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e).with_context(|| format!("The file {} could not be replaced. Close it in {reader} and try again.", path.display()));
    }
    Ok(())
}

/// Why `item` can't go into space `i` of `slide`; `None` when it can.
pub fn refuse(slide: &Slide, item: &SlideItem, i: usize) -> Option<&'static str> {
    let spaces = slide.layout.spaces(slide.split);
    match spaces.get(i) {
        None => Some(words::PLAIN_SLIDE),
        Some(s) if s.small && !item.is_kpi() => Some(words::KPI_SPACE),
        Some(_) => None,
    }
}

/// Swaps two spaces of a slide, or says why not.
pub fn swap(slide: &mut Slide, a: usize, b: usize) -> Result<(), &'static str> {
    let (Some(x), y) = (slide.item(a), slide.item(b)) else { return Ok(()) };
    if let Some(why) = refuse(slide, x, b).or_else(|| y.and_then(|y| refuse(slide, y, a))) {
        return Err(why);
    }
    if a < slide.items.len() && b < slide.items.len() {
        slide.items.swap(a, b);
    }
    Ok(())
}

/// Gives a slide another layout: its items go into the first space that takes them, in order; how many did not fit and were taken off.
pub fn set_layout(slide: &mut Slide, layout: LayoutKind) -> usize {
    let spaces = layout.spaces(slide.split);
    let mut next: Vec<Option<SlideItem>> = vec![None; spaces.len()];
    let mut lost = 0;
    for it in std::mem::take(&mut slide.items).into_iter().flatten() {
        match (0..spaces.len()).find(|j| next[*j].is_none() && (it.is_kpi() || !spaces[*j].small)) {
            Some(j) => next[j] = Some(it),
            None => lost += 1,
        }
    }
    slide.items = next;
    slide.layout = layout;
    lost
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kpi() -> What {
        What::Item(DashItemKind::Kpi(Default::default()))
    }

    fn chart() -> What {
        What::Item(DashItemKind::Chart("c1".into()))
    }

    fn book() -> SlideBook {
        let mut b = SlideBook::default();
        b.add_deck("ALCO");
        let s = b.new_slide(LayoutKind::Cards1, "Overview");
        b.insert(None, vec![s]);
        b
    }

    #[test]
    fn the_spaces_are_where_the_design_puts_them() {
        let r = slot_rects(LayoutKind::Cards2, SPLIT_NEW, false, SlideSize::Wide);
        assert_eq!(r.len(), 6);
        // SD.rects: the first card at 44, 84, 872/4 less half a gap wide, 408 * .24 less half a gap high
        assert_eq!((r[0].rect.min.x, r[0].rect.min.y, r[0].rect.width()), (44.0, 84.0, 209.0));
        assert!((r[0].rect.height() - 88.92).abs() < 0.01 && r[0].small);
        assert_eq!((r[5].rect.min.x, r[5].rect.max.x, r[5].rect.max.y, r[5].small), (489.0, 916.0, 492.0, false));
        // a line under the title moves the room down
        assert_eq!(slot_rects(LayoutKind::One, 55, true, SlideSize::Narrow)[0].rect, Rect::from_min_max(egui::pos2(44.0, 104.0), egui::pos2(676.0, 492.0)));
    }

    #[test]
    fn an_item_goes_into_the_picked_space_then_the_first_that_takes_it_then_a_new_slide() {
        let mut b = book();
        assert_eq!(b.add_item(0, Some(2), kpi(), "K"), Some(Added::Space(2)));
        assert_eq!(b.add_item(0, Some(0), chart(), "C"), Some(Added::Space(4)), "a card's space takes no chart");
        assert_eq!(b.add_item(0, None, chart(), "Second chart"), Some(Added::NewSlide(1)));
        let d = b.deck().unwrap();
        assert_eq!((d.slides[1].title.as_str(), d.slides[1].item(0).unwrap().head), ("Second chart", false));
        assert_eq!(refuse(&d.slides[0], d.slides[0].item(4).unwrap(), 0), Some(words::KPI_SPACE));
    }

    #[test]
    fn another_layout_keeps_what_fits_and_counts_what_does_not() {
        let mut b = book();
        for _ in 0..4 {
            b.add_item(0, None, kpi(), "K");
        }
        b.add_item(0, None, chart(), "C");
        let mut s = b.deck().unwrap().slides[0].clone();
        assert_eq!(set_layout(&mut s, LayoutKind::Two), 3);
        assert_eq!(s.items().count(), 2);
        assert_eq!(words::taken_off(3), "3 items do not fit this layout and were taken off. Ctrl+Z brings them back");
        assert_eq!(set_layout(&mut s, LayoutKind::Closing), 2);
    }

    #[test]
    fn a_copy_has_names_of_its_own_and_keeps_its_frozen_numbers() {
        let mut b = book();
        b.add_item(0, None, chart(), "C");
        let id = b.deck().unwrap().slides[0].item(4).unwrap().id.clone();
        let old = SlideData::Problem("x".into());
        b.deck_mut().unwrap().frozen = Some(FrozenDeck { at: "now".into(), as_of: "then".into(), items: [(id.clone(), old.clone()), (format!("{id}.rest"), old.clone()), (format!("{id}9"), old)].into() });
        b.duplicate(0);
        let d = b.deck().unwrap();
        let new = d.slides[1].item(4).unwrap().id.clone();
        assert_ne!(id, new);
        let f = d.frozen.as_ref().unwrap();
        assert!(f.items.contains_key(&new) && f.items.contains_key(&format!("{new}.rest")));
        assert_eq!(f.items.len(), 5, "another item whose name starts the same is not copied");
    }

    #[test]
    fn live_names_are_read_once_each() {
        assert_eq!(live_names("{{Total}} and {{ Rate }} and {{Total}} {{}} {{open"), vec!["Total".to_string(), "Rate".into()]);
    }
}
