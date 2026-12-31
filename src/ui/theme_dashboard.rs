//! v6 B1: the sizes of the Dashboard studio, from the prototype (`renderDashboardStudio`, `openPresentMode`, `openAutoExplore`,
//! `popMenu`). Tailwind units are 3.125 px here, because the prototype's root font is 12.5 px; `h-[42px]`, `w-[120px]`,
//! `w-[280px]` and `text-[11px]` are literal pixels.

use eframe::egui;

/// The top bar: `h-[42px] border-b px-3 flex justify-between gap-2`, the slicers `gap-2`, the buttons on the right `gap-1.5`.
pub const DASH_BAR_H: f32 = 42.0;
pub const DASH_BAR_PAD_X: f32 = 9.375;
pub const DASH_BAR_GAP: f32 = 6.25;
pub const DASH_BAR_BTN_GAP: f32 = 4.6875;
/// A slicer pill: `inline-flex gap-1.5 border rounded-full px-2.5 py-0.5 text-[11px]`; its value `font-semibold text-[11px] pr-1`;
/// the clear `×` `text-[10.5px] font-bold`. The native select draws a chevron after the value.
pub const DASH_PILL_TEXT: f32 = 11.0;
pub const DASH_PILL_PAD: egui::Vec2 = egui::vec2(7.8125, 1.5625);
pub const DASH_PILL_GAP: f32 = 4.6875;
/// The widest a slicer pill's value may grow before it is cut with "…" (the prototype's values are short; app values can be long).
pub const DASH_PILL_MAX_VALUE_W: f32 = 160.0;
pub const DASH_PILL_VALUE_PAD_R: f32 = 3.125;
pub const DASH_PILL_CLEAR_TEXT: f32 = 10.5;
/// The select's chevron: Chrome's arrow area, 16 px wide, the arrow 8 × 4.5 px.
pub const DASH_CHEVRON_W: f32 = 16.0;
pub const DASH_CHEVRON: egui::Vec2 = egui::vec2(8.0, 4.5);
/// The Bookmarks and Layout selects: `px-2 py-0.5 text-[11px]`, 6 px corners, the select's own 1 px border.
pub const DASH_SELECT_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
pub const DASH_SELECT_RADIUS: f32 = 6.0;
pub const DASH_SELECT_TEXT: f32 = 11.0;
/// The pages column: `w-[120px] border-r p-2 space-y-1 text-[11.5px]`; its head `text-[10px] font-semibold uppercase tracking-wider
/// px-1 pb-1`; a page `px-2 py-1.5 rounded-lg`; `＋ Page` `w-full mt-1`; the hint `pt-2 mt-2 border-t text-[10px]`.
pub const DASH_PAGES_W: f32 = 120.0;
pub const DASH_PAGES_PAD: f32 = 6.25;
pub const DASH_PAGES_GAP: f32 = 3.125;
pub const DASH_PAGES_TEXT: f32 = 11.5;
pub const DASH_PAGES_HEAD: f32 = 10.0;
pub const DASH_PAGES_HEAD_PAD: egui::Vec2 = egui::vec2(3.125, 3.125);
pub const DASH_PAGE_ROW_PAD: egui::Vec2 = egui::vec2(6.25, 4.6875);
pub const DASH_PAGE_ROW_RADIUS: f32 = 6.25;
pub const DASH_PAGES_HINT: f32 = 10.0;
pub const DASH_PAGES_HINT_GAP: f32 = 6.25;
/// The canvas: `flex-1 overflow-auto p-5`; the grid `grid-cols-12 gap-3.5 mx-auto`, `max-w-[1380px]` (16:9), `max-w-[1220px]`
/// (16:10) or `max-w-[1040px]` (4:3).
pub const DASH_CANVAS_PAD: f32 = 15.625;
pub const DASH_GRID_GAP: f32 = 10.9375;
pub const DASH_MAX_W_WIDE: f32 = 1380.0;
pub const DASH_MAX_W_STANDARD: f32 = 1220.0;
pub const DASH_MAX_W_CLASSIC: f32 = 1040.0;
/// A card: `border rounded-xl p-3.5 shadow-sm`; selected (Author) `border-[var(--accent)] ring-1 ring-[var(--accent-ring)]`.
pub const DASH_CARD_PAD: f32 = 10.9375;
pub const DASH_CARD_RADIUS: f32 = 9.375;
/// Its head: `mb-1.5 gap-2`, the title `text-[12px] font-semibold leading-tight` with the grip `⋮⋮ text-[11px]` before it (`gap-1.5`),
/// the hover buttons `gap-1` (pv-btn-xs).
pub const DASH_CARD_HEAD_GAP: f32 = 4.6875;
pub const DASH_CARD_TITLE: f32 = 12.0;
pub const DASH_CARD_TITLE_LEADING: f32 = 1.25;
pub const DASH_CARD_GRIP: f32 = 11.0;
pub const DASH_CARD_GRIP_GAP: f32 = 4.6875;
pub const DASH_CARD_BTN_GAP: f32 = 3.125;
/// The corner handle: `w-4 h-4` (16 px, literal in the CSS) at 2 px from the corner, `padding: 3px`, an SVG of 10 × 10 with two
/// strokes of 1.5; `opacity: 0.35`, 1 on hover.
pub const DASH_HANDLE_BOX: f32 = 16.0;
pub const DASH_HANDLE_INSET: f32 = 2.0;
pub const DASH_HANDLE_PAD: f32 = 3.0;
pub const DASH_HANDLE_SVG: f32 = 10.0;
pub const DASH_HANDLE_STROKE: f32 = 1.5;
pub const DASH_HANDLE_REST: f32 = 0.35;
/// A dragged card `opacity: 0.45; border: 1.5px dashed`; the card under it `box-shadow: 0 0 0 2px var(--accent-ring)`.
pub const DASH_DRAG_FADE: f32 = 0.45;
pub const DASH_DRAG_RING: f32 = 2.0;
/// The selected card's outer ring (`ring-1`).
pub const DASH_RING_W: f32 = 1.0;
pub const DASH_DASH: f32 = 4.0;
/// A KPI card: the number `text-[24px] font-bold mono` (line 1.5), the line under it `text-[11px] mt-1 gap-2`, the chip
/// `px-1.5 rounded text-[10px]`.
pub const DASH_KPI_VALUE: f32 = 24.0;
/// The smallest the KPI number shrinks to when a narrow card can't hold it at full size (the prototype's cards are wider).
pub const DASH_KPI_VALUE_MIN: f32 = 13.0;
/// v6 U3: the number's size where the line under it needs the room, and the line height of a line that wraps.
pub const DASH_KPI_VALUE_SMALL: f32 = 18.0;
pub const DASH_KPI_LINE_WRAPPED: f32 = 1.25;
pub const DASH_KPI_LINE: f32 = 11.0;
pub const DASH_KPI_LINE_TOP: f32 = 3.125;
pub const DASH_KPI_LINE_GAP: f32 = 6.25;
pub const DASH_KPI_CHIP: f32 = 10.0;
pub const DASH_KPI_CHIP_PAD_X: f32 = 4.6875;
pub const DASH_KPI_CHIP_RADIUS: f32 = 3.125;
/// The inspector: `aside w-[280px] border-l p-3.5 space-y-4 text-[12px]`; the head `border-b pb-2`, its title `text-[12.5px]
/// font-semibold`, the size `mono text-[10.5px]`; a label `text-[10.5px] font-semibold uppercase mb-1`; the title box `px-2.5 py-1
/// text-[12px]`; a slider's line `text-[11px] mb-1`; the slider itself 16 px tall (Chrome's range).
pub const DASH_INSP_W: f32 = 280.0;
pub const DASH_INSP_PAD: f32 = 10.9375;
pub const DASH_INSP_GAP: f32 = 12.5;
pub const DASH_INSP_TEXT: f32 = 12.0;
pub const DASH_INSP_TITLE: f32 = 12.5;
pub const DASH_INSP_HEAD_PAD: f32 = 6.25;
pub const DASH_INSP_SIZE: f32 = 10.5;
pub const DASH_INSP_LABEL: f32 = 10.5;
pub const DASH_INSP_LABEL_GAP: f32 = 3.125;
pub const DASH_INSP_INPUT_PAD: egui::Vec2 = egui::vec2(7.8125, 3.125);
pub const DASH_INSP_INPUT_RADIUS: f32 = 6.0;
pub const DASH_INSP_SLIDER_TEXT: f32 = 11.0;
pub const DASH_SLIDER_H: f32 = 16.0;
/// Chrome's range: a 4 px track (rounded), a 16 px thumb in the accent colour.
pub const DASH_SLIDER_TRACK: f32 = 4.0;
pub const DASH_SLIDER_THUMB: f32 = 16.0;
/// The immune box: `p-2.5 rounded-lg border`, its label `gap-2 text-[11.5px] font-medium`, Chrome's checkbox 13 px.
pub const DASH_IMMUNE_PAD: f32 = 7.8125;
pub const DASH_IMMUNE_RADIUS: f32 = 6.25;
pub const DASH_IMMUNE_TEXT: f32 = 11.5;
pub const DASH_IMMUNE_GAP: f32 = 6.25;
pub const DASH_CHECK: f32 = 13.0;
/// Chrome's checkbox corner.
pub const DASH_CHECK_RADIUS: f32 = 2.0;
/// "Add Dashboard Card": `pt-3 border-t space-y-1.5`.
pub const DASH_ADD_PAD_TOP: f32 = 9.375;
pub const DASH_ADD_GAP: f32 = 4.6875;
/// A text card's words: the Small size is the prototype's narrative, `text-[12.5px] leading-relaxed` (1.625).
pub const DASH_TEXT_LEADING: f32 = 1.625;
/// The text box of a text card: `rows="5" p-2 mono text-[11px]`.
pub const DASH_TEXTAREA_ROWS: usize = 5;
pub const DASH_TEXTAREA_PAD: f32 = 6.25;
pub const DASH_TEXTAREA_TEXT: f32 = 11.0;
/// Focus mode: `rounded-xl p-5 shadow-md`, the head `pb-3 mb-4 border-b`, the title `text-[15px] font-semibold`, "Focus Mode"
/// `text-[11px] ml-2`; the card's body is 440 px tall.
pub const DASH_FOCUS_PAD: f32 = 15.625;
pub const DASH_FOCUS_HEAD_PAD: f32 = 9.375;
pub const DASH_FOCUS_HEAD_GAP: f32 = 12.5;
pub const DASH_FOCUS_TITLE: f32 = 15.0;
pub const DASH_FOCUS_TAG: f32 = 11.0;
pub const DASH_FOCUS_TAG_GAP: f32 = 6.25;
pub const DASH_FOCUS_BODY_H: f32 = 440.0;
/// Present mode: the bar `h-[42px] px-5 border-b`, its title `text-[13.5px] font-semibold`; the page `p-6`.
pub const DASH_PRESENT_BAR_PAD_X: f32 = 15.625;
pub const DASH_PRESENT_TITLE: f32 = 13.5;
pub const DASH_PRESENT_PAD: f32 = 18.75;
/// The menus (popMenu): Templates 270 px, Export 250 px, a page's menu 200 px, Layout as wide as its select.
pub const DASH_MENU_W_TEMPLATES: f32 = 270.0;
pub const DASH_MENU_W_EXPORT: f32 = 250.0;
pub const DASH_MENU_W_PAGE: f32 = 200.0;
pub const DASH_MENU_W_ADD: f32 = 257.0;
/// The Auto-Explore dialog: `w-[78vw] max-w-[1180px] h-[76vh] max-h-[820px] rounded-xl`; head `px-5 py-3` (title 14 px semibold,
/// note 11 px); body `p-5 grid grid-cols-4 gap-3 text-[12px]`; a number box `p-3 rounded-xl` (label 10.5 px uppercase, number 20 px
/// semibold mono `mt-1`); a chart box `col-span-2 p-3 h-[150px]` (title semibold, the chart `mt-3 h-[90px]`); foot `px-5 py-3`.
pub const DASH_AE_W_SHARE: f32 = 0.78;
pub const DASH_AE_MAX_W: f32 = 1180.0;
pub const DASH_AE_H_SHARE: f32 = 0.76;
pub const DASH_AE_MAX_H: f32 = 820.0;
pub const DASH_AE_PAD: egui::Vec2 = egui::vec2(15.625, 9.375);
pub const DASH_AE_TITLE: f32 = 14.0;
pub const DASH_AE_NOTE: f32 = 11.0;
pub const DASH_AE_BODY_PAD: f32 = 15.625;
pub const DASH_AE_GAP: f32 = 9.375;
pub const DASH_AE_BOX_PAD: f32 = 9.375;
pub const DASH_AE_LABEL: f32 = 10.5;
pub const DASH_AE_VALUE: f32 = 20.0;
pub const DASH_AE_VALUE_TOP: f32 = 3.125;
pub const DASH_AE_CHART_H: f32 = 150.0;
pub const DASH_AE_CHART_TOP: f32 = 9.375;
pub const DASH_AE_TEXT: f32 = 12.0;
/// Auto-Explore chart preview: the bar strip (`mt-3 flex items-end gap-2 h-[90px]`), each bar `rounded-t`, `opacity:.85`.
pub const DASH_AE_BARS_H: f32 = 90.0;
pub const DASH_AE_BAR_GAP: f32 = 6.25;
pub const DASH_AE_BAR_RADIUS: f32 = 3.125;
pub const DASH_AE_BAR_ALPHA: f32 = 0.85;
/// The Bookmark and Add filter cards (the prototype's `prompt` and the small dialog): `max-w-[540px]`, head `px-4 py-3`, body `p-4
/// space-y-3`, foot `px-4 py-2.5`.
pub const DASH_SMALL_W: f32 = 540.0;
pub const DASH_SMALL_PAD: egui::Vec2 = egui::vec2(12.5, 9.375);
pub const DASH_SMALL_BODY_PAD: f32 = 12.5;
pub const DASH_SMALL_FOOT_PAD: egui::Vec2 = egui::vec2(12.5, 7.8125);
pub const DASH_SMALL_TITLE: f32 = 13.0;
pub const DASH_SMALL_GAP: f32 = 9.375;

/// A pivot card's table (the prototype's `renderDashTable`): heading 10.5 px bold on `pv-elevated`, 25.6 px high; rows 11.5 px and
/// 27.6 px high with a line under each; `p-1.5` cells.
pub const DASH_TABLE_HEAD_TEXT: f32 = 10.5;
pub const DASH_TABLE_HEAD_H: f32 = 25.6;
pub const DASH_TABLE_TEXT: f32 = 11.5;
pub const DASH_TABLE_ROW_H: f32 = 27.6;
pub const DASH_TABLE_PAD: f32 = 5.625;

// Slicer cards (not in the prototype, which has slicers as pills only): rows and boxes take the inspector's sizes.
/// Above and below the words of a value, and the small gaps of a range.
pub const DASH_SLICER_ROW_PAD: f32 = 3.125;
/// Between the two ends of a range, and above its slider.
pub const DASH_SLICER_GAP: f32 = 9.375;
/// Between two buttons.
pub const DASH_SLICER_CHIP_GAP: f32 = 4.6875;
/// A list longer than this has a search box.
pub const DASH_SLICER_SEARCH_OVER: usize = 12;
/// The height a slicer card starts with, by its look.
pub const DASH_SLICER_H_LIST: u16 = 180;
pub const DASH_SLICER_H_DROPDOWN: u16 = 96;
pub const DASH_SLICER_H_BUTTONS: u16 = 110;
pub const DASH_SLICER_H_RANGE: u16 = 140;
