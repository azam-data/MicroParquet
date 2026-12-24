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
/// The least width of a tab's name while it is renamed (the prototype has no rename; a box narrower than this is hard to type in).
pub const PIV_TAB_RENAME_W: f32 = 120.0;
/// The boxes from the wells (`openPivotValuePopover`, `openPivotFilterPopover`): `w-[255px]` / `w-[248px]`, `rounded-xl p-3 space-y-2.5
/// text-[11.5px]`, shadow-lg; labels `text-[10.5px] mb-1`; the title `pb-1.5 border-b`; the checklist `max-h-[175px]`. Placed
/// `rect.left - 120`, `rect.top - 220`, at least 12 from the left and 48 from the top, at most 290 above the bottom.
pub const PIV_POP_W: f32 = 255.0;
pub const PIV_POP_FILTER_W: f32 = 248.0;
pub const PIV_POP_RADIUS: f32 = 9.375;
pub const PIV_POP_PAD: f32 = 9.375;
pub const PIV_POP_GAP: f32 = 7.8125;
pub const PIV_POP_TEXT: f32 = 11.5;
pub const PIV_POP_LABEL: f32 = 10.5;
pub const PIV_POP_TITLE_PAD: f32 = 4.6875;
pub const PIV_POP_LIST_H: f32 = 175.0;
pub const PIV_POP_LEFT: f32 = 120.0;
pub const PIV_POP_UP: f32 = 220.0;
pub const PIV_POP_EDGE: f32 = 12.0;
pub const PIV_POP_TOP: f32 = 48.0;
pub const PIV_POP_BOTTOM: f32 = 290.0;
/// A checklist longer than this gets a search box (the prototype has none; long lists need one).
pub const PIV_POP_SEARCH_FROM: usize = 12;
/// The Options well's lines (`text-[11px]`, the prototype's checkbox) and the "Date parts" line under a date field (`text-[10px]`).
pub const PIV_OPT_TEXT: f32 = 11.0;
pub const PIV_OPT_GAP: f32 = 4.6875;
pub const PIV_PARTS_TEXT: f32 = 10.0;

/// U2 (owner's request, not in the prototype): the field search of the Pivots and Visuals inspectors, sized as the Measures page's
/// `input px-2.5 py-1` in the list's own text; the border of a well a field is dragged over; where the dragged name stands from the
/// pointer.
pub const FIELD_SEARCH_TEXT: f32 = 11.5;
pub const FIELD_SEARCH_PAD: egui::Vec2 = egui::vec2(7.8125, 3.125);
pub const FIELD_SEARCH_SIDE: f32 = 9.375;
pub const FIELD_SEARCH_GAP: f32 = 4.6875;
pub const FIELD_DROP_BORDER: f32 = 1.0;
pub const FIELD_DRAG_OFFSET: egui::Vec2 = egui::vec2(10.0, 8.0);
/// The words in the middle of a blank pivot or visual: the heading in the card name's size, the line under it in the hint's.
pub const BLANK_GAP: f32 = 4.6875;
pub const BLANK_WRAP: f32 = 420.0;
// v6 T3: the pivot matrix (`renderPivotStudio`): group button `w-4`, data bar `top-1 bottom-1 bg-accent/15 rounded-r`, heatmap up to
// 0.24, sparkline `svg 62x22 stroke 1.6`, Grand total `bg-accent-subtle border-y-2 border-accent/40`.
pub const PIV_FOLD_W: f32 = 16.0;
pub const PIV_CHECK_TEXT: f32 = 11.0;
pub const PIV_BAR_INSET: f32 = 3.125;
pub const PIV_BAR_RADIUS: f32 = 3.125;
pub const PIV_BAR_FILL: f32 = 0.15;
pub const PIV_HEAT_MAX: f32 = 0.24;
pub const PIV_SPARK: egui::Vec2 = egui::vec2(62.0, 22.0);
pub const PIV_SPARK_PAD: f32 = 6.25;
pub const PIV_SPARK_STROKE: f32 = 1.6;
pub const PIV_TOTAL_FILL: f32 = 0.05;
pub const PIV_TOTAL_RULE: f32 = 2.0;
pub const PIV_TOTAL_RULE_ALPHA: f32 = 0.4;
/// Both heading lines: 27.9 px and 26.9 px in the prototype (`py-1.5`).
pub const PIV_HEAD_TWO_H: f32 = 55.0;
/// A row (the prototype's `py-1.5`: 29.4 px), its text (`text-[12px]`) and the lower heading line (`text-[11px]`).
pub const PIV_ROW_H: f32 = 29.0;
pub const PIV_TEXT: f32 = 12.0;
pub const PIV_HEAD_TEXT: f32 = 11.0;

/// The accent at `alpha` (0 to 1): the data bars, the heatmap and the Grand total's ground.
pub fn piv_tint(accent: egui::Color32, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}
/// The most values a field may have to be chosen for a sparkline on its own.
pub const PIV_SPARK_MAX_POINTS: usize = 24;
/// The matrix's cell padding (`px-3`), and what a heading needs beyond its text so it is never cut.
pub const PIV_CELL_PAD: f32 = 9.375;
pub const PIV_HEAD_SPARE: f32 = 12.0;
