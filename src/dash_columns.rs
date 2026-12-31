//! v6 B1: the 12-column grid of a dashboard page, as the prototype lays it out (`grid grid-cols-12 items-start`, `colSpan`,
//! `heightPx`): items flow in their order, each takes 3 to 12 columns and its own height, an item that does not fit the rest of a
//! row starts the next row, and a row is as tall as its tallest item. The page grows downwards instead of shrinking its items.
//!
//! Also the page shapes of the Dashboard's 16:9 / 16:10 / 4:3 switch and the four starter templates of its Templates menu.

use crate::dashboard::{DashItem, DashItemKind, DashPage, DashRect, PageLayout, TextSize, TextSpec, GRID_GAP, PAGE_H, PAGE_H_WIDE, PAGE_W};
use crate::kpi::KpiSpec;
use serde::{Deserialize, Serialize};

/// The grid has 12 columns; a card takes 3 to 12 of them (the inspector's slider and the corner drag).
pub const COLUMNS: u8 = 12;
pub const MIN_COLS: u8 = 3;
/// A card is 96 to 520 px tall; the corner drag snaps to 8 px, the inspector's slider goes to 500 in steps of 10.
pub const MIN_HEIGHT: u16 = 96;
pub const MAX_HEIGHT: u16 = 520;
pub const DRAG_SNAP: f64 = 8.0;
pub const SLIDER_MAX_HEIGHT: u16 = 500;
pub const SLIDER_STEP: u16 = 10;

/// The columns and height of a card on a 12-column page.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardSpan {
    pub cols: u8,
    pub height: u16,
}

impl CardSpan {
    /// Inside the limits: 3 to 12 columns, 96 to 520 px.
    pub fn clamped(self) -> CardSpan {
        CardSpan { cols: self.cols.clamp(MIN_COLS, COLUMNS), height: self.height.clamp(MIN_HEIGHT, MAX_HEIGHT) }
    }
}

/// What a card of this kind takes when it is added (the prototype's `addDashCard`: a KPI 3 × 108, a bar chart 6 × 250, a narrative
/// 6 × 180; its table 7 × 215).
pub fn default_span(kind: &DashItemKind) -> CardSpan {
    let (cols, height) = match kind {
        DashItemKind::Kpi(_) => (3, 108),
        DashItemKind::Pivot(_) => (7, 215),
        DashItemKind::Text(_) => (6, 180),
        DashItemKind::Slicer(_) => (3, 180),
        DashItemKind::Image(_) => (4, 180),
        // a ready-made design has a drawing with more in it
        DashItemKind::Extended(c) if crate::charts::extended::is_design(&c.kind) => (7, 380),
        DashItemKind::Chart(_) | DashItemKind::TableChart(_) | DashItemKind::Extended(_) => (6, 250),
    };
    CardSpan { cols, height }
}

/// The item's span: its own, else the default of its kind, always inside the limits.
pub fn span_of(item: &DashItem) -> CardSpan {
    item.span.unwrap_or_else(|| default_span(&item.kind)).clamped()
}

/// The width of one column when the grid is `width` wide with `gap` between columns.
pub fn column_width(width: f64, gap: f64) -> f64 {
    ((width - gap * (COLUMNS as f64 - 1.0)) / COLUMNS as f64).max(0.0)
}

/// Where each card goes, in the grid's own units (x from the grid's left, y from its top): CSS grid's row-by-row placement with no
/// back-filling, `gap` between columns and between rows.
pub fn places(spans: &[CardSpan], width: f64, gap: f64) -> Vec<DashRect> {
    let col_w = column_width(width, gap);
    let mut out = Vec::with_capacity(spans.len());
    let (mut col, mut row_top, mut row_h) = (0u8, 0.0_f64, 0.0_f64);
    for s in spans {
        let s = s.clamped();
        if col > 0 && col + s.cols > COLUMNS {
            row_top += row_h + gap;
            row_h = 0.0;
            col = 0;
        }
        let x = col as f64 * (col_w + gap);
        let w = s.cols as f64 * col_w + (s.cols as f64 - 1.0) * gap;
        out.push(DashRect { x, y: row_top, w, h: s.height as f64 });
        row_h = row_h.max(s.height as f64);
        col += s.cols;
    }
    out
}

/// How tall the grid is: the bottom of its lowest card (0 when it has none).
pub fn grid_height(rects: &[DashRect]) -> f64 {
    rects.iter().map(|r| r.bottom()).fold(0.0, f64::max)
}

/// The places of a page's items on a grid `width` wide, with the export gap (`GRID_GAP`).
pub fn page_places(page: &DashPage, width: f64) -> Vec<DashRect> {
    let spans: Vec<CardSpan> = page.items.iter().map(span_of).collect();
    places(&spans, width, GRID_GAP)
}

/// The span after dragging the card's corner by (`dx`, `dy`) px from `start`: whole columns, heights in 8 px steps, inside the limits.
pub fn drag_span(start: CardSpan, dx: f64, dy: f64, col_w: f64) -> CardSpan {
    let d_cols = if col_w > 0.0 { (dx / col_w).round() as i32 } else { 0 };
    let cols = (start.cols as i32 + d_cols).clamp(MIN_COLS as i32, COLUMNS as i32) as u8;
    // no move up or down keeps the height as it is (a 250 px card is not pulled to 248 by a sideways drag)
    let h = if dy == 0.0 { start.height as f64 } else { ((start.height as f64 + dy) / DRAG_SNAP).round() * DRAG_SNAP };
    let height = h.clamp(MIN_HEIGHT as f64, MAX_HEIGHT as f64) as u16;
    CardSpan { cols, height }
}

/// A card dropped on another: it takes that card's place and the cards between move along one (the prototype's `splice`).
/// Returns false when nothing moved.
pub fn move_item(items: &mut Vec<DashItem>, from: usize, to: usize) -> bool {
    if from == to || from >= items.len() || to >= items.len() {
        return false;
    }
    let moved = items.remove(from);
    items.insert(to, moved);
    true
}

impl DashPage {
    /// Grid or Free to the 12-column grid: each item keeps its order and gets the span of its kind (or the one it had).
    pub fn to_columns(&mut self) {
        if let PageLayout::Grid { per_row } = self.layout {
            self.grid_per_row = Some(per_row);
        }
        for i in &mut self.items {
            i.rect = None;
            i.slot = None;
        }
        self.slots.clear();
        self.background = None;
        self.layout = PageLayout::Columns;
    }

    /// The 12-column grid to Free: each item keeps the place the grid gives it on a 1000-wide page; a grid taller than the page is
    /// shrunk to fit it, so no item is left off the page.
    pub fn columns_to_free(&mut self) {
        let rects = page_places(self, PAGE_W);
        let tall = grid_height(&rects);
        let k = if tall > self.height() { self.height() / tall } else { 1.0 };
        for (i, r) in self.items.iter_mut().zip(rects) {
            i.rect = Some(DashRect { x: r.x, y: r.y * k, w: r.w, h: r.h * k });
        }
        self.layout = PageLayout::Free;
    }
}

/// The page shape of the 16:9 / 16:10 / 4:3 switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    Wide,
    Standard,
    Classic,
}

/// The height of a 4:3 page (the width is always 1000).
pub const PAGE_H_CLASSIC: f64 = 750.0;

impl Aspect {
    pub const ALL: [Aspect; 3] = [Aspect::Wide, Aspect::Standard, Aspect::Classic];

    pub fn label(self) -> &'static str {
        match self {
            Aspect::Wide => "16:9",
            Aspect::Standard => "16:10",
            Aspect::Classic => "4:3",
        }
    }

    pub fn page_height(self) -> f64 {
        match self {
            Aspect::Wide => PAGE_H_WIDE,
            Aspect::Standard => PAGE_H,
            Aspect::Classic => PAGE_H_CLASSIC,
        }
    }

    /// The page's shape; a design picture of another shape is none of the three.
    pub fn of(page: &DashPage) -> Option<Aspect> {
        Aspect::ALL.into_iter().find(|a| (a.page_height() - page.height()).abs() < 0.01)
    }
}

/// The starter pages of the Templates menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starter {
    Executive,
    Scorecard,
    Trend,
    Blank,
}

/// The words of the starter pages, in one place.
pub mod words {
    pub const EXECUTIVE: &str = "Executive summary (4 KPIs + 2 charts)";
    pub const SCORECARD: &str = "Branch scorecard";
    pub const TREND: &str = "Trend and variance";
    pub const BLANK: &str = "Blank 12-column page";
    pub const KPI: &str = "KPI";
    pub const CHART_HINT: &str = "Chart: send a visual here from the Visuals page (Send to Dashboard), then delete this card.";
    pub const TABLE_HINT: &str = "Table: send a pivot here from the Pivots page (Send to Dashboard), then delete this card.";
}

impl Starter {
    pub const ALL: [Starter; 4] = [Starter::Executive, Starter::Scorecard, Starter::Trend, Starter::Blank];

    pub fn label(self) -> &'static str {
        match self {
            Starter::Executive => words::EXECUTIVE,
            Starter::Scorecard => words::SCORECARD,
            Starter::Trend => words::TREND,
            Starter::Blank => words::BLANK,
        }
    }

    /// The page's own title (the menu's words without the part in brackets).
    pub fn title(self) -> &'static str {
        match self {
            Starter::Executive => "Executive summary",
            Starter::Scorecard => words::SCORECARD,
            Starter::Trend => words::TREND,
            Starter::Blank => "Page",
        }
    }

    /// A 12-column page with this starter's cards: KPI cards that wait for a measure (picked in the Card Inspector) and placeholder
    /// notes that say where the charts and tables come from. Nothing here is a number. `next_id` gives each item an id that is free
    /// on the whole dashboard.
    pub fn page(self, page_id: &str, title: &str, next_id: &mut dyn FnMut() -> String) -> DashPage {
        let kpi = |n: usize, cols: u8, id: String| DashItem { id, kind: DashItemKind::Kpi(KpiSpec { title: format!("{} {}", words::KPI, n), ..Default::default() }), span: Some(CardSpan { cols, height: 108 }), ..Default::default() };
        let note = |text: &str, cols: u8, height: u16, id: String| DashItem { id, kind: DashItemKind::Text(TextSpec { text: text.to_string(), size: TextSize::Small, ..Default::default() }), span: Some(CardSpan { cols, height }), ..Default::default() };
        let mut items = Vec::new();
        match self {
            Starter::Executive => {
                for n in 1..=4 {
                    items.push(kpi(n, 3, next_id()));
                }
                items.push(note(words::CHART_HINT, 6, 270, next_id()));
                items.push(note(words::CHART_HINT, 6, 270, next_id()));
            }
            Starter::Scorecard => {
                for n in 1..=3 {
                    items.push(kpi(n, 4, next_id()));
                }
                items.push(note(words::TABLE_HINT, 7, 270, next_id()));
                items.push(note(words::CHART_HINT, 5, 270, next_id()));
            }
            Starter::Trend => {
                items.push(note(words::CHART_HINT, 12, 270, next_id()));
                items.push(note(words::CHART_HINT, 6, 250, next_id()));
                items.push(note(words::TABLE_HINT, 6, 250, next_id()));
            }
            Starter::Blank => {}
        }
        DashPage { id: page_id.to_string(), title: title.to_string(), layout: PageLayout::Columns, items, ..Default::default() }
    }
}
