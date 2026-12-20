//! v6 M3: the sizes of the Pivots page, from the prototype (`renderPivotStudio`, `renderPivotInspector`, `renderInlineWell`;
//! Tailwind units are 12.5 px, `w-[305px]` and `h-[40px]` are literal pixels).

use eframe::egui;

/// The toolbar: `h-[40px] shrink-0 border-b px-3 flex items-center gap-2`. Its checkboxes are `text-[11px] gap-1 px-1`.
pub const PIV_TOOLBAR_H: f32 = 40.0;
pub const PIV_TOOLBAR_PAD_X: f32 = 9.375;
pub const PIV_TOOLBAR_GAP: f32 = 6.25;
pub const PIV_RIGHT_GAP: f32 = 4.6875;
/// The canvas: `flex-1 overflow-auto p-4`; the card `border rounded-xl shadow-sm`; its head `px-3.5 py-2 border-b`, the pivot's name
/// `text-[12.5px] font-semibold`, the hint `text-[11px]`.
pub const PIV_CANVAS_PAD: f32 = 12.5;
pub const PIV_CARD_RADIUS: f32 = 9.375;
pub const PIV_CARD_HEAD_PAD: egui::Vec2 = egui::vec2(10.9375, 6.25);
pub const PIV_CARD_NAME: f32 = 12.5;
pub const PIV_CARD_HINT: f32 = 11.0;
/// The tab bar under the matrix: `h-[32px] border-t px-2 gap-1`; a tab `px-3 h-[26px] rounded-md text-[11.5px] font-medium gap-2`.
pub const PIV_TABS_H: f32 = 32.0;
pub const PIV_TABS_PAD_X: f32 = 6.25;
pub const PIV_TABS_GAP: f32 = 3.125;
pub const PIV_TAB_H: f32 = 26.0;
pub const PIV_TAB_PAD_X: f32 = 9.375;
pub const PIV_TAB_GAP: f32 = 6.25;
pub const PIV_TAB_RADIUS: f32 = 4.6875;
pub const PIV_TAB_TEXT: f32 = 11.5;
pub const PIV_TAB_CLOSE: f32 = 10.0;
pub const PIV_TAB_ACTIVE_BORDER_ALPHA: f32 = 0.4;
/// The inspector: `aside w-[305px] border-l`; the field list's head `px-3 py-2 border-b` with `text-[10.5px] font-semibold uppercase`
/// and `text-[10px]`; the list `p-2 space-y-1.5`; a table's line `px-1.5 py-1 rounded text-[11.5px] font-semibold`, its kind `text-[9.5px]
/// uppercase`; the fields `pl-2 mt-0.5 space-y-0.5`, a field `px-2 py-1 rounded text-[11.5px]` with its mono `text-[9.5px]` sign.
pub const PIV_INSPECTOR_W: f32 = 305.0;
pub const PIV_FIELDS_HEAD_PAD: egui::Vec2 = egui::vec2(9.375, 6.25);
pub const PIV_FIELDS_HEAD: f32 = 10.5;
pub const PIV_FIELDS_HINT: f32 = 10.0;
pub const PIV_LIST_PAD: f32 = 6.25;
pub const PIV_LIST_GAP: f32 = 4.6875;
pub const PIV_TREE_PAD: egui::Vec2 = egui::vec2(4.6875, 3.125);
pub const PIV_TREE_TEXT: f32 = 11.5;
pub const PIV_TREE_KIND: f32 = 9.5;
pub const PIV_TREE_INDENT: f32 = 6.25;
pub const PIV_TREE_FIELDS_TOP: f32 = 1.5625;
pub const PIV_FIELD_GAP: f32 = 1.5625;
pub const PIV_FIELD_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const PIV_FIELD_SIGN: f32 = 9.5;
pub const PIV_FIELD_SIGN_GAP: f32 = 4.6875;
/// The R C F V buttons: `.rcfv-btn` 18 × 18, 4 px corners, 10 px bold; `gap-0.5`, `ml-1`.
pub const PIV_RCFV: f32 = 18.0;
pub const PIV_RCFV_RADIUS: f32 = 4.0;
pub const PIV_RCFV_TEXT: f32 = 10.0;
pub const PIV_RCFV_GAP: f32 = 1.5625;
pub const PIV_RCFV_LEFT: f32 = 3.125;
/// The wells: `h-[46%] p-3 space-y-2.5`; a well `p-2 rounded-lg border`, its label `text-[10px] font-semibold uppercase mb-1`; chips
/// `gap-1 min-h-[22px] text-[11px]`, a chip `px-1.5 py-0.5 rounded font-medium gap-1` with a `text-[10px]` ×.
pub const PIV_WELLS_FRACTION: f32 = 0.46;
pub const PIV_WELLS_PAD: f32 = 9.375;
pub const PIV_WELLS_GAP: f32 = 7.8125;
pub const PIV_WELL_PAD: f32 = 6.25;
pub const PIV_WELL_RADIUS: f32 = 6.25;
pub const PIV_WELL_LABEL: f32 = 10.0;
pub const PIV_WELL_LABEL_GAP: f32 = 3.125;
pub const PIV_CHIP_MIN_H: f32 = 22.0;
pub const PIV_CHIP_TEXT: f32 = 11.0;
pub const PIV_CHIP_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const PIV_CHIP_GAP: f32 = 3.125;
pub const PIV_CHIP_RADIUS: f32 = 3.125;
pub const PIV_CHIP_X: f32 = 10.0;
/// The Export menu's least width and the longest tab title (the prototype lets a tab grow; a tab here is cut with "\u{2026}").
pub const PIV_EXPORT_MENU_W: f32 = 190.0;
pub const PIV_TAB_MAX_TEXT_W: f32 = 220.0;
