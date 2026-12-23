//! v6 R1: the sizes and the paper colours of the Report page, from the prototype (`renderReportStudio`, `.a4-page`, `.rep-block`,
//! `.rep-watermark`, `openSlashCommandMenu`). Tailwind units are 3.125 px here, because the prototype's root font is 12.5 px;
//! `h-[42px]`, `w-[280px]`, `text-[22px]` and the page's `794px` are literal pixels.

use eframe::egui;

/// The toolbar: `h-[42px] px-3 flex items-center justify-between gap-2`; the left group `gap-2`, the right group `gap-1.5`.
pub const REP_BAR_H: f32 = 42.0;
pub const REP_BAR_PAD_X: f32 = 9.375;
pub const REP_BAR_GAP: f32 = 6.25;
pub const REP_BAR_RIGHT_GAP: f32 = 4.6875;
/// The watermark list: `select px-2 py-0.5 text-[11px]`.
pub const REP_SELECT_TEXT: f32 = 11.0;
pub const REP_SELECT_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
/// The canvas: `p-7 flex flex-col items-center gap-7`.
pub const REP_CANVAS_PAD: f32 = 21.875;
pub const REP_PAGE_GAP: f32 = 21.875;
/// The page (`.a4-page`): 794 × 1123 px for A4 portrait is the paper at 96 pixels an inch, so every paper size is its mm × this.
pub const REP_PX_PER_MM: f32 = micro_parquet::report_text::PX_PER_MM;
/// `px-12 py-10 rounded-sm`, `border: 1px solid #E2E8F0`, `box-shadow: 0 8px 32px rgba(15,23,42,0.14)`.
pub const REP_PAGE_PAD: egui::Vec2 = egui::vec2(37.5, 31.25);
pub const REP_PAGE_RADIUS: f32 = 1.5625;
pub const REP_PAGE_SHADOW_Y: f32 = 8.0;
pub const REP_PAGE_SHADOW_BLUR: f32 = 32.0;
pub const REP_PAGE_SHADOW_ALPHA: u8 = 36;
/// The running header: `text-[10px] uppercase tracking-wider border-b pb-2 mb-6`; the footer `border-t pt-2 mt-6`.
pub const REP_HEAD_TEXT: f32 = 10.0;
pub const REP_TRACKING_WIDER: f32 = 0.05;
pub const REP_HEAD_PAD: f32 = 6.25;
pub const REP_HEAD_GAP: f32 = 18.75;
/// The logo at the left of the running header (the prototype names it only: "shown at the top of every page").
pub const REP_LOGO_H: f32 = 16.0;
pub const REP_LOGO_MAX_W: f32 = 80.0;
pub const REP_LOGO_GAP: f32 = 6.25;
/// The blocks: `space-y-4`; a block `pl-7 pr-2 py-1.5`, `border-radius: 6px`; hover `rgba(15,118,110,0.03)`; selected `ring-1
/// ring-teal-600/30`.
pub const REP_BLOCK_GAP: f32 = 12.5;
pub const REP_BLOCK_PAD_L: f32 = 21.875;
pub const REP_BLOCK_PAD_R: f32 = 6.25;
pub const REP_BLOCK_PAD_Y: f32 = 4.6875;
pub const REP_BLOCK_RADIUS: f32 = 6.0;
pub const REP_BLOCK_HOVER_ALPHA: f32 = 0.03;
pub const REP_BLOCK_RING_ALPHA: f32 = 0.30;
/// The grip `absolute left-0.5 top-2`, `font-bold text-[13px] px-0.5`.
pub const REP_GRIP_X: f32 = 1.5625;
pub const REP_GRIP_Y: f32 = 6.25;
pub const REP_GRIP_TEXT: f32 = 13.0;
pub const REP_GRIP_W: f32 = 16.0;
/// The hover toolbar `absolute right-1 top-1 gap-1 rounded px-1 py-0.5 shadow-sm`, its buttons `text-[10px] px-1`.
pub const REP_TOOLS_INSET: f32 = 3.125;
pub const REP_TOOLS_GAP: f32 = 3.125;
pub const REP_TOOLS_PAD: egui::Vec2 = egui::vec2(3.125, 1.5625);
pub const REP_TOOLS_RADIUS: f32 = 3.125;
pub const REP_TOOLS_TEXT: f32 = 10.0;
pub const REP_TOOLS_BTN_PAD: f32 = 3.125;
/// Drop line while a block is dragged (`.rep-block.drop-before::before`: 3 px, radius 2).
pub const REP_DROP_LINE: f32 = 3.0;
/// The grab strips on a block's right and bottom edges (the U4/U5 freeform layout; the prototype has none).
pub const REP_EDGE_GRAB: f32 = 6.0;
/// The gap between blocks on one line (freeform layout).
pub const REP_ROW_GAP: f32 = 12.5;

/// The words of an empty block (`text-[13px]`). The text blocks' own sizes and colours are `report_text::TextLook`.
pub const REP_TEXT_TEXT: f32 = 13.0;
/// Callout: `p-3.5 rounded-lg border-l-4 text-[12.5px]`.
pub const REP_CALLOUT_PAD: f32 = 10.9375;
pub const REP_CALLOUT_BAR: f32 = 4.0;
pub const REP_ROUNDED_LG: f32 = 6.25;
/// The callout's fill: the brand colour on white at this strength (the prototype's `bg-teal-50/90`).
pub const REP_CALLOUT_TINT: f32 = 0.06;
/// KPI strip: `grid grid-cols-4 gap-3`, a card `p-3 rounded-lg border`, its name `text-[10px] uppercase tracking-wider font-semibold`,
/// its number `text-[16px] font-bold mono mt-1`.
pub const REP_KPI_COLS: usize = 4;
pub const REP_KPI_GAP: f32 = 9.375;
pub const REP_KPI_PAD: f32 = 9.375;
pub const REP_KPI_LABEL: f32 = 10.0;
pub const REP_KPI_VALUE: f32 = 16.0;
pub const REP_KPI_VALUE_TOP: f32 = 3.125;
/// 2 Columns: `grid grid-cols-2 gap-4`, each `p-3 rounded-lg border text-[12px] leading-relaxed`.
pub const REP_COLS_GAP: f32 = 12.5;
pub const REP_COLS_PAD: f32 = 9.375;
/// Table: its title `font-semibold text-[12.5px] mb-1.5`, the table `text-[11.5px]`, cells `p-2`.
pub const REP_TABLE_TITLE: f32 = 12.5;
pub const REP_TABLE_TITLE_GAP: f32 = 4.6875;
pub const REP_TABLE_TEXT: f32 = 11.5;
pub const REP_TABLE_CELL_PAD: f32 = 6.25;
/// The rows of a data table the page shows (the PDF prints them all).
pub const REP_TABLE_PREVIEW_ROWS: usize = 12;
/// The rows of a pivot table the page shows.
pub const REP_PIVOT_PREVIEW_ROWS: usize = 300;
/// Sign-off: `grid grid-cols-2 gap-8 pt-6 mt-2 border-t text-[11.5px]`; the signature line `border-b h-8 mb-1.5`.
pub const REP_SIGN_GAP: f32 = 25.0;
pub const REP_SIGN_PAD_TOP: f32 = 18.75;
pub const REP_SIGN_TOP: f32 = 6.25;
pub const REP_SIGN_TEXT: f32 = 11.5;
pub const REP_SIGN_LINE_H: f32 = 25.0;
pub const REP_SIGN_LINE_GAP: f32 = 4.6875;
/// A chart block's height on the page: its width × this, between the two limits (as R12 drew it).
pub const REP_CHART_MIN_H: f32 = 180.0;
pub const REP_CHART_MAX_H: f32 = 420.0;
/// `.rep-watermark`: `font-size: 86px; font-weight: 800; letter-spacing: 0.14em; color: rgba(15,23,42,0.055); rotate(-32deg)`.
pub const REP_WATERMARK_TEXT: f32 = 86.0;
pub const REP_WATERMARK_TRACKING: f32 = 0.14;
pub const REP_WATERMARK_ALPHA: f32 = 0.055;
pub const REP_WATERMARK_DEG: f32 = -32.0;

/// The inspector: `w-[280px] border-l p-3.5 space-y-4 text-[12px]`; the note box `p-2.5 rounded-lg border text-[11px]`; section heads
/// `text-[10.5px] font-semibold uppercase tracking-wider mb-2`; sections after the first `pt-3 border-t`.
pub const REP_INSP_W: f32 = 280.0;
pub const REP_INSP_PAD: f32 = 10.9375;
pub const REP_INSP_GAP: f32 = 12.5;
pub const REP_INSP_TEXT: f32 = 12.0;
pub const REP_INSP_SMALL: f32 = 11.0;
pub const REP_INSP_NOTE_PAD: f32 = 7.8125;
pub const REP_INSP_HEAD: f32 = 10.5;
pub const REP_INSP_HEAD_GAP: f32 = 6.25;
pub const REP_INSP_RULE_PAD: f32 = 9.375;
/// Slash command cards: `grid grid-cols-2 gap-1.5`, a card `p-2 rounded-lg border`, `mono text-[10.5px] font-semibold` over `text-[11px]`.
pub const REP_SLASH_GAP: f32 = 4.6875;
pub const REP_SLASH_PAD: f32 = 6.25;
pub const REP_SLASH_CMD: f32 = 10.5;
/// Token chips: `flex flex-wrap gap-1`, a chip `mono text-[10px] px-1.5 py-0.5 rounded`.
pub const REP_CHIP_GAP: f32 = 3.125;
pub const REP_CHIP_TEXT: f32 = 10.0;
pub const REP_CHIP_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const REP_CHIP_RADIUS: f32 = 3.125;
/// The header and footer boxes: `w-full px-2 py-1 text-[11px]`, `space-y-2`.
pub const REP_FIELD_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const REP_FIELD_GAP: f32 = 6.25;
/// The insert menu (`openSlashCommandMenu`): `w-[215px] rounded-xl p-1.5 text-[11.5px]`, its title `px-2 py-1 text-[10px] border-b mb-1`,
/// a line `px-2 py-1.5 rounded`, the command `mono text-[10.5px]`; placed 12 px under the pointer, kept 230 × 280 px from the edges.
pub const REP_MENU_W: f32 = 215.0;
pub const REP_MENU_PAD: f32 = 4.6875;
pub const REP_MENU_RADIUS: f32 = 9.375;
pub const REP_MENU_TEXT: f32 = 11.5;
pub const REP_MENU_TITLE: f32 = 10.0;
pub const REP_MENU_TITLE_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const REP_MENU_ITEM_PAD: egui::Vec2 = egui::vec2(6.25, 4.6875);
pub const REP_MENU_DROP: f32 = 12.0;
pub const REP_MENU_KEEP: egui::Vec2 = egui::vec2(230.0, 280.0);

/// The paper is always white with the prototype's slate inks, in the dark theme too (`.a4-page { background: #FFFFFF; color: #0F172A }`).
pub const REP_PAPER: egui::Color32 = egui::Color32::WHITE;
/// slate-900, slate-800, slate-700, slate-600, slate-500, slate-400, slate-200, slate-100, slate-50.
pub const REP_SLATE_900: egui::Color32 = egui::Color32::from_rgb(0x0F, 0x17, 0x2A);
pub const REP_SLATE_800: egui::Color32 = egui::Color32::from_rgb(0x1E, 0x29, 0x3B);
pub const REP_SLATE_700: egui::Color32 = egui::Color32::from_rgb(0x33, 0x41, 0x55);
pub const REP_SLATE_600: egui::Color32 = egui::Color32::from_rgb(0x47, 0x55, 0x69);
pub const REP_SLATE_500: egui::Color32 = egui::Color32::from_rgb(0x64, 0x74, 0x8B);
pub const REP_SLATE_400: egui::Color32 = egui::Color32::from_rgb(0x94, 0xA3, 0xB8);
pub const REP_SLATE_200: egui::Color32 = egui::Color32::from_rgb(0xE2, 0xE8, 0xF0);
pub const REP_SLATE_100: egui::Color32 = egui::Color32::from_rgb(0xF1, 0xF5, 0xF9);
pub const REP_SLATE_50: egui::Color32 = egui::Color32::from_rgb(0xF8, 0xFA, 0xFC);
/// red-600 (the hover toolbar's ✕).
pub const REP_RED_600: egui::Color32 = egui::Color32::from_rgb(0xDC, 0x26, 0x26);

/// v6 U3: the format bar (the owner's request; the prototype has none): 22 px buttons, as the prototype's `icon-btn`.
pub const REP_FMT_FONT_W: f32 = 118.0;
pub const REP_FMT_SIZE_W: f32 = 48.0;
pub const REP_FMT_BTN: f32 = 22.0;
pub const REP_FMT_ICON: f32 = 14.0;
pub const REP_FMT_RADIUS: f32 = 3.125;
pub const REP_FMT_GAP: f32 = 1.5625;
pub const REP_FMT_GROUP: f32 = 7.0;
pub const REP_FMT_BAR_INSET: f32 = 3.0;
/// How strong a button's icon is while no text block is selected.
pub const REP_FMT_OFF: f32 = 0.6;
/// The row the bar takes under the toolbar when the toolbar has no room for it.
pub const REP_FMT_ROW_H: f32 = 32.0;
pub const REP_FMT_SWATCH: f32 = 20.0;
pub const REP_FMT_SWATCH_GAP: f32 = 4.0;
pub const REP_FMT_SWATCH_COLS: usize = 6;
use micro_parquet::report_text::Ink;
/// The text colours the bar offers: slates, then the prototype's status and accent inks and the bank's royal blue.
pub const REP_FMT_INKS: [Ink; 12] = [
    Ink([0x0F, 0x17, 0x2A]), Ink([0x33, 0x41, 0x55]), Ink([0x64, 0x74, 0x8B]), Ink([0x94, 0xA3, 0xB8]), Ink([0xFF, 0xFF, 0xFF]), Ink([0x0F, 0x76, 0x6E]),
    Ink([0x1D, 0x4E, 0xD8]), Ink([0x7C, 0x3A, 0xED]), Ink([0xDC, 0x26, 0x26]), Ink([0xEA, 0x58, 0x0C]), Ink([0xB4, 0x53, 0x09]), Ink([0x15, 0x80, 0x3D]),
];
/// The highlights the bar offers.
pub const REP_FMT_MARKERS: [Ink; 6] = [Ink([0xFE, 0xF0, 0x8A]), Ink([0xBB, 0xF7, 0xD0]), Ink([0xBF, 0xDB, 0xFE]), Ink([0xFB, 0xCF, 0xE8]), Ink([0xFE, 0xD7, 0xAA]), Ink([0xE2, 0xE8, 0xF0])];
