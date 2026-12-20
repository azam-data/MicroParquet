//! v6 M2: the sizes of the Measures page, from the prototype (`renderMeasuresWorkspace`; Tailwind units are 12.5 px).

use eframe::egui;

/// v6 M2: the Measures page (`renderMeasuresWorkspace`). The list: `aside w-[290px] border-r`; its head `p-3 border-b space-y-2`, title
/// `text-[13px] font-semibold`, search `px-2.5 py-1 text-[12px]`; the list `p-2 space-y-1`, an item `p-2.5 rounded-lg border`, its name
/// `text-[12px] font-semibold`, value `mono text-[11px] font-semibold`, line `text-[10.5px] mt-0.5`; picked: accent-soft, `border-accent/40`.
pub const MEAS_LIST_W: f32 = 290.0;
pub const MEAS_HEAD_PAD: f32 = 9.375;
pub const MEAS_HEAD_GAP: f32 = 6.25;
pub const MEAS_TITLE: f32 = 13.0;
pub const MEAS_SEARCH_TEXT: f32 = 12.0;
pub const MEAS_SEARCH_PAD: egui::Vec2 = egui::vec2(7.8125, 3.125);
pub const MEAS_LIST_PAD: f32 = 6.25;
pub const MEAS_ITEM_GAP: f32 = 3.125;
pub const MEAS_ITEM_PAD: f32 = 7.8125;
pub const MEAS_ITEM_NAME: f32 = 12.0;
pub const MEAS_ITEM_VALUE: f32 = 11.0;
pub const MEAS_ITEM_SUB: f32 = 10.5;
pub const MEAS_ITEM_SUB_GAP: f32 = 1.5625;
pub const MEAS_RADIUS_LG: f32 = 6.25;
pub const MEAS_PICKED_BORDER_ALPHA: f32 = 0.4;
/// The editor: `flex-1 p-6` around `max-w-[780px] rounded-xl p-6 shadow-sm space-y-5`; labels `text-[11px] font-semibold mb-1`;
/// inputs 12.5 px (`px-3 py-1.5` for the name and folder, `px-2.5 py-1.5` the others; 6 px corners); grids `gap-3`, top row `gap-4`.
pub const MEAS_PAGE_PAD: f32 = 18.75;
pub const MEAS_CARD_MAX_W: f32 = 780.0;
pub const MEAS_CARD_PAD: f32 = 18.75;
pub const MEAS_CARD_RADIUS: f32 = 9.375;
pub const MEAS_SECTION_GAP: f32 = 15.625;
pub const MEAS_LABEL: f32 = 11.0;
pub const MEAS_LABEL_GAP: f32 = 3.125;
pub const MEAS_INPUT_TEXT: f32 = 12.5;
pub const MEAS_NAME_PAD: egui::Vec2 = egui::vec2(9.375, 4.6875);
pub const MEAS_SELECT_PAD: egui::Vec2 = egui::vec2(7.8125, 4.6875);
pub const MEAS_GRID_GAP: f32 = 9.375;
pub const MEAS_TOP_GAP: f32 = 12.5;
/// --shadow-sm: `0 1px 2px rgba(15,23,42,.05)`.
pub const MEAS_SHADOW_SM: (f32, f32, u8) = (1.0, 2.0, 13);
/// "Live Evaluated Value" `text-[10.5px] uppercase tracking-wider`; the value `text-[22px] font-bold mono`.
pub const MEAS_LIVE_LABEL: f32 = 10.5;
pub const MEAS_LIVE_VALUE: f32 = 22.0;
/// The formula: `textarea rows=4 p-3 mono text-[12.5px] leading-relaxed`, its head `mb-1.5`, buttons `gap-2`; "? Syntax" box `mt-2 p-3
/// rounded-lg text-[11px] mono space-y-1`.
pub const MEAS_FORMULA_ROWS: f32 = 4.0;
pub const MEAS_FORMULA_PAD: f32 = 9.375;
pub const MEAS_FORMULA_LEADING: f32 = 1.625;
pub const MEAS_FORMULA_HEAD_GAP: f32 = 4.6875;
pub const MEAS_BTN_GAP: f32 = 6.25;
pub const MEAS_SYNTAX_TOP: f32 = 6.25;
pub const MEAS_SYNTAX_TEXT: f32 = 11.0;
pub const MEAS_SYNTAX_GAP: f32 = 3.125;
/// "Kind of value": `p-3 rounded-lg pv-elevated border`, title `mb-2`, row `gap-4 text-[12px]`, 14 px radios `gap-1.5`, "Across dates:"
/// `ml-2`, its select `px-2 py-1 text-[12px]`, note `text-[10.5px] mt-1.5`. Ticks: 1.5 px `border-strong` box, 3 px corners.
pub const MEAS_BOX_PAD: f32 = 9.375;
pub const MEAS_BOX_TITLE_GAP: f32 = 6.25;
pub const MEAS_ROW_TEXT: f32 = 12.0;
pub const MEAS_ROW_GAP: f32 = 12.5;
pub const MEAS_TICK: f32 = 14.0;
pub const MEAS_TICK_STROKE: f32 = 1.5;
pub const MEAS_TICK_RADIUS: f32 = 3.0;
pub const MEAS_TICK_DOT: f32 = 7.0;
pub const MEAS_TICK_GAP: f32 = 6.25;
pub const MEAS_ACROSS_GAP: f32 = 6.25;
pub const MEAS_SMALL_SELECT_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const MEAS_NOTE: f32 = 10.5;
pub const MEAS_NOTE_GAP: f32 = 4.6875;
/// Presets: `gap-3` chips `px-2.5 py-1.5 rounded-lg pv-elevated border text-[11.5px] gap-2`. Targets: `p-3.5 space-y-2.5`, title
/// `text-[12px] font-semibold gap-2`, grid `pt-1 gap-3`, labels `text-[10.5px] mb-1`, inputs `px-2.5 py-1 mono`.
pub const MEAS_CHIP_PAD: egui::Vec2 = egui::vec2(7.8125, 4.6875);
pub const MEAS_CHIP_TEXT: f32 = 11.5;
pub const MEAS_CHIP_INNER_GAP: f32 = 6.25;
pub const MEAS_CHIP_GAP: f32 = 9.375;
pub const MEAS_RAG_PAD: f32 = 10.9375;
pub const MEAS_RAG_GAP: f32 = 7.8125;
pub const MEAS_RAG_GRID_TOP: f32 = 3.125;
pub const MEAS_RAG_INPUT_PAD: egui::Vec2 = egui::vec2(7.8125, 3.125);
