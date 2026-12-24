//! v6 D6: sizes of the Data page's body (grid, Queries & Sources pane, Filter Bar, Steps cards), from the v6 prototype
//! (`renderDataStudio`, `renderDataRightInspector`). The prototype's root font is 12.5 px, so a Tailwind unit is 12.5 / 4 px.
//! Measured in Chromium from a Tailwind 3 build at 1920 x 1040, its styles placed after the page's own as the Tailwind CDN does.

use eframe::egui;

// ----------------------------------------------------------------------------- grid
/// The grid's canvas padding: `.pv-canvas p-2`.
pub const DP_CANVAS_PAD: f32 = 6.25;
/// Text of every cell: `table.text-[12px]`.
pub const DP_TEXT: f32 = 12.0;
/// Line height of the page: `html { line-height: 1.5 }`.
pub const DP_LINE: f32 = 1.5;
/// The heading row: `th.px-2.5 py-1.5` with the badge, the name and the quality line (34 px measured).
pub const DP_HEAD_H: f32 = 34.0;
/// The summary row: `tr.text-[11px] > td.py-1` (24.8 px measured).
pub const DP_SUM_H: f32 = 24.8;
/// The summary row's words ("Count ·") and value: `text-[11px]`.
pub const DP_SUM_TEXT: f32 = 11.0;
/// The ▾ after a summary value: `text-[9px]`.
pub const DP_SUM_CARET: f32 = 9.0;
/// Before that ▾: the space between the two spans plus `ml-0.5`.
pub const DP_SUM_CARET_GAP: f32 = 3.75;
/// The browser's ▾ (fallback font) inks a triangle 0.49 em wide and 0.49 em high (measured at 100 px).
pub const DP_CARET_W: f32 = 0.49;
pub const DP_CARET_H: f32 = 0.49;
/// The gap after "Count ·": `mr-1`.
pub const DP_SUM_GAP: f32 = 3.125;
/// A body row: `td.py-1` with 12 px text (25.3 px measured, its line included).
pub const DP_ROW_H: f32 = 25.3;
/// A cell's side padding: `px-2.5`.
pub const DP_CELL_PAD_X: f32 = 7.8125;
/// The # column: `th.w-9 px-2`, row numbers `text-[10.5px]`.
pub const DP_ROWNO_TEXT: f32 = 10.5;
pub const DP_ROWNO_PAD_X: f32 = 6.25;
/// The ▾ at a heading's right end: `text-[10px]`.
pub const DP_HEAD_CARET: f32 = 10.0;
/// Between the badge, the name and the ▾: `gap-1.5` and `gap-2`.
pub const DP_HEAD_GAP: f32 = 4.6875;
pub const DP_HEAD_CARET_GAP: f32 = 6.25;
/// The type badge's side padding: `px-1`.
pub const DP_BADGE_PAD_X: f32 = 3.125;
/// A column is never drawn narrower than this, nor (until the user drags it) wider than the layout's limit.
pub const DP_COL_MIN_W: f32 = 64.0;
/// The pager under the grid (only when the table has more rows than one page): `text-[11px]`, a 26 px row.
pub const DP_PAGER_H: f32 = 26.0;
pub const DP_PAGER_TEXT: f32 = 11.0;

// ----------------------------------------------------------------------------- Queries & Sources
/// `aside.w-[196px]`.
pub const DP_SRC_W: f32 = 196.0;
/// The head: `px-3 py-2 border-b`, `text-[10.5px] font-semibold uppercase` (34 px measured).
pub const DP_SRC_HEAD_H: f32 = 34.0;
pub const DP_SRC_HEAD_PAD_X: f32 = 9.375;
pub const DP_SRC_HEAD_TEXT: f32 = 10.5;
/// `tracking-wider`: 0.05 em between letters.
pub const DP_SRC_HEAD_TRACKING: f32 = 0.525;
/// The list: `p-1.5 space-y-0.5`.
pub const DP_SRC_LIST_PAD: f32 = 4.6875;
pub const DP_SRC_ITEM_GAP: f32 = 1.5625;
/// One table: `px-2.5 py-1.5 rounded-lg`, name `text-[12px]`, line under it `text-[10px]` (42.4 px measured).
pub const DP_SRC_ITEM_H: f32 = 42.4;
pub const DP_SRC_ITEM_PAD_X: f32 = 7.8125;
pub const DP_SRC_ITEM_RADIUS: f32 = 6.25;
pub const DP_SRC_NAME_TEXT: f32 = 12.0;
pub const DP_SRC_SUB_TEXT: f32 = 10.0;
/// The ＋ at the head's right end: `pv-btn-ghost pv-btn-xs`.
pub const DP_SRC_PLUS_W: f32 = 18.0;

// ----------------------------------------------------------------------------- Formula Bar, Quality, Distribution
/// Formula Bar: `h-[28px] px-3 gap-2 text-[11.5px]`, the code `mono text-[11px]`.
pub const DP_FX_H: f32 = 28.0;
pub const DP_FX_PAD_X: f32 = 9.375;
pub const DP_FX_GAP: f32 = 6.25;
pub const DP_FX_TEXT: f32 = 11.5;
pub const DP_FX_CODE_TEXT: f32 = 11.0;
/// The quality line: `h-[2.5px] rounded-full mt-1`, the accent at 70%.
pub const DP_Q_GAP: f32 = 3.125;
pub const DP_Q_H: f32 = 2.5;
pub const DP_Q_ALPHA: f32 = 0.7;
/// The distinct count: `text-[9.5px] mt-0.5` at line height 1.5.
pub const DP_DIST_GAP: f32 = 1.5625;
pub const DP_DIST_TEXT: f32 = 9.5;
/// The heading row without either line (`DP_HEAD_H` is the prototype's height with the quality line).
pub const DP_HEAD_BASE_H: f32 = DP_HEAD_H - DP_Q_GAP - DP_Q_H;
/// The heading's `py-1.5`.
pub const DP_HEAD_PAD_Y: f32 = 4.6875;

// ----------------------------------------------------------------------------- Filter Bar
/// `h-[34px] px-3 gap-2 text-[11.5px]`, the text box `w-60`.
pub const DP_FILTER_H: f32 = 34.0;
pub const DP_FILTER_PAD_X: f32 = 9.375;
pub const DP_FILTER_GAP: f32 = 6.25;
pub const DP_FILTER_TEXT: f32 = 11.5;
pub const DP_FILTER_BOX_W: f32 = 187.5;
pub const DP_FILTER_COL_W: f32 = 140.0;

// ----------------------------------------------------------------------------- Steps cards
/// The list: `p-2.5 space-y-1.5`.
pub const DP_STEPS_PAD: f32 = 7.8125;
pub const DP_STEPS_GAP: f32 = 4.6875;
/// A card: `p-2 rounded-lg pv-elevated border` (48.3 px tall with one code line).
pub const DP_CARD_PAD: f32 = 6.25;
pub const DP_CARD_RADIUS: f32 = 6.25;
/// Title `text-[11.5px] font-medium`, its number `mono text-[10px]`, `gap-1.5`; the code line `mono text-[10px] mt-0.5`.
pub const DP_CARD_TITLE: f32 = 11.5;
pub const DP_CARD_NUM: f32 = 10.0;
pub const DP_CARD_NUM_GAP: f32 = 4.6875;
pub const DP_CARD_CODE_GAP: f32 = 1.5625;
/// The ✕ shown on a hovered card: `text-[11px]`.
pub const DP_CARD_X: f32 = 11.0;
/// The foot: `p-2.5 border-t`, one `pv-btn pv-btn-xs w-full` (22.5 px measured).
pub const DP_FOOT_PAD: f32 = 7.8125;
pub const DP_FOOT_BTN_H: f32 = 22.5;

// ----------------------------------------------------------------------------- colours
/// `--accent-subtle`: the accent at 5% (light) or 7% (dark) over the surface (the summary row, the selected column's cells).
pub const DP_SUBTLE_LIGHT: f32 = 0.05;
pub const DP_SUBTLE_DARK: f32 = 0.07;

/// `--accent-subtle` as an opaque colour over `surface`.
pub fn dp_subtle(surface: egui::Color32, accent: egui::Color32, dark: bool) -> egui::Color32 {
    let a = if dark { DP_SUBTLE_DARK } else { DP_SUBTLE_LIGHT };
    let mix = |s: u8, t: u8| (s as f32 + (t as f32 - s as f32) * a).round() as u8;
    egui::Color32::from_rgb(mix(surface.r(), accent.r()), mix(surface.g(), accent.g()), mix(surface.b(), accent.b()))
}

// ----------------------------------------------------------------------------- the side panel's switch
/// The head: `p-2 border-b`; the switch `.pv-seg` (2 px padding and gap, 7 px corners), its buttons `.pv-seg-btn` (2 px 8 px, 5 px
/// corners, 11 px medium).
pub const DP_SEG_HEAD_PAD: f32 = 6.25;
pub const DP_SEG_PAD: f32 = 2.0;
pub const DP_SEG_RADIUS: f32 = 7.0;
pub const DP_SEG_BTN_PAD_Y: f32 = 2.0;
pub const DP_SEG_BTN_RADIUS: f32 = 5.0;
pub const DP_SEG_TEXT: f32 = 11.0;

// ----------------------------------------------------------------------------- Add Column window (`#semi-dialog`)
/// `w-[78vw] max-w-[1180px] h-[76vh] max-h-[820px]`.
pub const AC_VW: f32 = 0.78;
pub const AC_VH: f32 = 0.76;
pub const AC_MAX_W: f32 = 1180.0;
pub const AC_MAX_H: f32 = 820.0;
/// Header `h-[46px]`, footer `h-[52px]`, both `px-5`; the two halves `p-5`.
pub const AC_HEAD_H: f32 = 46.0;
pub const AC_FOOT_H: f32 = 52.0;
pub const AC_PAD: f32 = 15.625;
/// `gap-2.5`, `space-y-4`, `mb-1`, `mb-2.5`, `gap-3`, `gap-2`.
pub const AC_HEAD_GAP: f32 = 7.8125;
pub const AC_FIELD_GAP: f32 = 12.5;
pub const AC_LABEL_GAP: f32 = 3.125;
pub const AC_PREVIEW_GAP: f32 = 7.8125;
pub const AC_GRID_GAP: f32 = 9.375;
pub const AC_BTN_GAP: f32 = 6.25;
/// Text: chip, label and table title `11px`; window title `14px`; fields `12.5px`; table and note `11.5px`.
pub const AC_SMALL: f32 = 11.0;
pub const AC_TITLE: f32 = 14.0;
pub const AC_TEXT: f32 = 12.5;
pub const AC_TABLE_TEXT: f32 = 11.5;
/// The header chip: `px-2 py-0.5 rounded`.
pub const AC_CHIP_PAD: egui::Vec2 = egui::Vec2::new(6.25, 1.5625);
pub const AC_CHIP_RADIUS: f32 = 3.125;
/// A field's inner margin: `px-2.5 py-1.5`.
pub const AC_INPUT_PAD: egui::Vec2 = egui::Vec2::new(7.8125, 4.6875);
/// Calculated Column's field buttons (`pv-btn-xs`, `gap-1.5`), and the parts of a Conditional Column rule (`grid-cols-12 gap-1.5`: the
/// word, the column, the comparison, the app's own "value or column", the value, the output).
pub const AC_CHIP_GAP: f32 = 4.6875;
pub const AC_FIELD_BTN_PAD: egui::Vec2 = egui::Vec2::new(6.25, 1.5625);
pub const AC_RULE_WORD_W: f32 = 30.0;
pub const AC_RULE_COL_W: f32 = 128.0;
pub const AC_RULE_OP_W: f32 = 84.0;
pub const AC_RULE_KIND_W: f32 = 66.0;
pub const AC_RULE_VALUE_W: f32 = 96.0;
pub const AC_RULE_WORD: f32 = 10.5;
/// A preset card: `p-2.5 rounded-lg`; a table cell: `p-2`; the table box `rounded-lg`.
pub const AC_CARD_PAD: f32 = 7.8125;
pub const AC_CARD_RADIUS: f32 = 6.25;
pub const AC_CELL_PAD: f32 = 6.25;

// v6 T5: the blueprint window (`openBlueprintImporter`): a slot line is `p-2.5 rounded-lg` with `space-y-2` between, its
// name `mono text-[11px]`, its second line `text-[10px]`, the JSON `mono text-[11.5px]`; the line is split 6 / 1 / 5.
pub const BP_SLOT_PAD: f32 = 7.8125;
pub const BP_SLOT_GAP: f32 = 6.25;
pub const BP_SLOT_SUB: f32 = 10.0;
pub const BP_CODE: f32 = 11.5;
pub const BP_NAME_SHARE: f32 = 0.5;
pub const BP_ARROW_SHARE: f32 = 1.0 / 12.0;
