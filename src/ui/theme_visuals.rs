//! v6 V1: the sizes of the Visuals page, from the prototype (`renderVisualsStudio`, `renderVisualsInspector`). Tailwind units are
//! 12.5 px (`p-5` = 15.625); `h-[40px]`, `w-[308px]`, `h-[155px]` and `text-[11px]` are literal pixels. The tab bar under the chart
//! is the same as the Pivots page's (`PIV_TABS_*`, `PIV_TAB_*`).

use eframe::egui;

/// The toolbar: `h-[40px] px-3 gap-2`, the right group `gap-1.5`.
pub const VIS_TOOLBAR_H: f32 = 40.0;
pub const VIS_TOOLBAR_PAD_X: f32 = 9.375;
pub const VIS_TOOLBAR_GAP: f32 = 6.25;
pub const VIS_RIGHT_GAP: f32 = 4.6875;
/// The drill buttons: `inline-flex pv-elevated border rounded-md p-0.5 gap-0.5`, each a bold `pv-btn-xs` (11 px, 2 × 7).
pub const VIS_DRILL_PAD: f32 = 1.5625;
pub const VIS_DRILL_GAP: f32 = 1.5625;
pub const VIS_DRILL_RADIUS: f32 = 4.6875;
pub const VIS_DRILL_ICON: f32 = 11.0;
/// "Level: Region" `text-[11px]`; the divider `h-4 border-l`.
pub const VIS_LEVEL_TEXT: f32 = 11.0;
pub const VIS_DIVIDER_H: f32 = 12.5;
/// The Top N select: `px-2 py-0.5 text-[11px]`, 6 px corners; its arrow takes 16 px.
pub const VIS_SELECT_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
pub const VIS_SELECT_TEXT: f32 = 11.0;
pub const VIS_SELECT_RADIUS: f32 = 6.0;
pub const VIS_SELECT_ARROW_W: f32 = 16.0;
/// The canvas `p-5`; the card `rounded-xl shadow-sm p-5`; its title `text-[14.5px] font-semibold`, the line under it `text-[11px]`,
/// `mb-2` before the chart.
pub const VIS_CANVAS_PAD: f32 = 15.625;
pub const VIS_CARD_RADIUS: f32 = 9.375;
pub const VIS_CARD_PAD: f32 = 15.625;
pub const VIS_TITLE: f32 = 14.5;
pub const VIS_SUBTITLE: f32 = 11.0;
pub const VIS_HEAD_GAP: f32 = 6.25;
/// v6 T6: a column picker of "More charts and maps", and the box a gauge's target is typed in.
pub const MORE_CHARTS_WELL_W: f32 = 150.0;
pub const MORE_CHARTS_TARGET_W: f32 = 110.0;
pub const MORE_CHARTS_H: f32 = 300.0;
/// The forms with a row, a ring or a map to show need more height.
pub const MORE_CHARTS_TALL_H: f32 = 440.0;
/// The data table drawer: `h-[155px] mt-3 rounded-xl p-2.5`, `text-[11.5px]`, cells `p-1.5`.
pub const VIS_TABLE_H: f32 = 155.0;
pub const VIS_TABLE_TOP: f32 = 9.375;
pub const VIS_TABLE_PAD: f32 = 7.8125;
pub const VIS_TABLE_TEXT: f32 = 11.5;
pub const VIS_TABLE_CELL_PAD: f32 = 4.6875;
/// The inspector: `aside w-[308px] border-l`; the Build / Format / Analytics switch in `p-2`.
pub const VIS_INSPECTOR_W: f32 = 308.0;
pub const VIS_SEG_PAD: f32 = 6.25;
/// Build: the field list takes `h-[44%]`; its head `px-3 py-1.5 text-[10px] uppercase tracking-wider`; the list `p-2 space-y-1`; a
/// table's line `px-1.5 py-0.5 text-[11px] font-semibold` with its kind `text-[9.5px]`; the fields `pl-2 mt-0.5 space-y-0.5`, a field
/// `px-1.5 py-0.5 text-[11px]` with its `text-[9.5px] mr-1` mono sign.
pub const VIS_TREE_FRACTION: f32 = 0.44;
pub const VIS_TREE_HEAD_PAD: egui::Vec2 = egui::vec2(9.375, 4.6875);
pub const VIS_TREE_HEAD: f32 = 10.0;
pub const VIS_TREE_LIST_PAD: f32 = 6.25;
pub const VIS_TREE_GAP: f32 = 3.125;
pub const VIS_TREE_LINE_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const VIS_TREE_TEXT: f32 = 11.0;
pub const VIS_TREE_KIND: f32 = 9.5;
pub const VIS_TREE_INDENT: f32 = 6.25;
pub const VIS_FIELD_GAP: f32 = 1.5625;
pub const VIS_FIELD_SIGN: f32 = 9.5;
pub const VIS_FIELD_SIGN_GAP: f32 = 3.125;
/// The lower half: `p-3 space-y-3`; "Chart Type" `text-[10px] uppercase mb-1.5`; the grid `grid-cols-4 gap-1.5`, a type
/// `py-1.5 px-1 rounded-lg border text-[10.5px]` with its icon over the word (`mt-0.5`); Table / More charts `grid-cols-2 mt-1.5`.
pub const VIS_BUILD_PAD: f32 = 9.375;
pub const VIS_BUILD_GAP: f32 = 9.375;
pub const VIS_LABEL: f32 = 10.0;
pub const VIS_LABEL_GAP: f32 = 4.6875;
pub const VIS_TYPE_GAP: f32 = 4.6875;
pub const VIS_TYPE_PAD_Y: f32 = 4.6875;
pub const VIS_TYPE_TEXT: f32 = 10.5;
pub const VIS_TYPE_ICON: f32 = 12.5;
pub const VIS_TYPE_ICON_GAP: f32 = 1.5625;
pub const VIS_TYPE_RADIUS: f32 = 6.25;
/// The wells: `p-2 rounded-lg border`, the label `text-[10px] uppercase mb-1`; chips `px-1.5 py-0.5 rounded text-[11px]
/// font-medium gap-1` with the `text-[9px]` number and the `text-[10px]` ×; the select `px-1.5 py-0.5 text-[11px]`.
pub const VIS_WELL_PAD: f32 = 6.25;
pub const VIS_WELL_RADIUS: f32 = 6.25;
pub const VIS_WELL_LABEL_GAP: f32 = 3.125;
pub const VIS_CHIP_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const VIS_CHIP_TEXT: f32 = 11.0;
pub const VIS_CHIP_NUM: f32 = 9.0;
pub const VIS_CHIP_GAP: f32 = 3.125;
pub const VIS_CHIP_RADIUS: f32 = 3.125;
pub const VIS_CHIP_X: f32 = 10.0;
pub const VIS_WELL_SELECT_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
/// The Right Y well when the chart is not a combo: `opacity-70`.
pub const VIS_WELL_DIM: f32 = 0.7;
/// Format and Analytics: `p-3.5 space-y-4 text-[12px]`; labels `text-[10.5px] font-semibold uppercase mb-1`; selects `px-2.5 py-1.5`;
/// the Analytics cards `p-3 rounded-lg pv-elevated border space-y-2.5`, their hint `text-[10.5px]`; a colour line `p-1.5 rounded-lg
/// pv-elevated border` with `text-[11.5px]`, its hex `text-[10px]` mono and its swatch `w-7 h-6`.
pub const VIS_FORM_PAD: f32 = 10.9375;
pub const VIS_FORM_GAP: f32 = 12.5;
pub const VIS_FORM_TEXT: f32 = 12.0;
pub const VIS_FORM_LABEL: f32 = 10.5;
pub const VIS_FORM_LABEL_GAP: f32 = 3.125;
pub const VIS_FORM_SELECT_PAD: egui::Vec2 = egui::vec2(7.8125, 4.6875);
pub const VIS_CARD_IN_PAD: f32 = 9.375;
pub const VIS_CARD_IN_GAP: f32 = 7.8125;
pub const VIS_CARD_IN_RADIUS: f32 = 6.25;
pub const VIS_HINT: f32 = 10.5;
pub const VIS_COLOUR_PAD: f32 = 4.6875;
pub const VIS_COLOUR_GAP: f32 = 4.6875;
pub const VIS_COLOUR_TEXT: f32 = 11.5;
pub const VIS_COLOUR_HEX: f32 = 10.0;
pub const VIS_SWATCH: egui::Vec2 = egui::vec2(21.875, 18.75);
/// The pop-out window of a visual.
pub const VIS_POPOUT_SIZE: egui::Vec2 = egui::vec2(960.0, 620.0);
pub const VIS_POPOUT_MIN: egui::Vec2 = egui::vec2(420.0, 300.0);
/// The heading of a chart's right-click menu (the prototype's `popMenu` title, `text-[10px] font-semibold uppercase`).
pub const CHART_MENU_HEAD: f32 = 10.0;
/// The Export menu's least width (`popMenu(..., 250)`).
pub const VIS_EXPORT_MENU_W: f32 = 250.0;

/// `input[type="checkbox"]` and `input[type="radio"]` of the prototype: 14 px, 1.5 px border, 3 px corners, the tick 1.8 px, the
/// radio's dot 7 px.
pub const VIS_CHECK: f32 = 14.0;
pub const VIS_CHECK_BORDER: f32 = 1.5;
pub const VIS_CHECK_RADIUS: f32 = 3.0;
pub const VIS_CHECK_TICK: f32 = 1.8;
pub const VIS_RADIO_DOT: f32 = 7.0;
/// `gap-2` between a checkbox and its label, `gap-1.5` between a radio and its label, `gap-3` between the radios (12.5 px units).
pub const VIS_CHECK_GAP: f32 = 6.25;
pub const VIS_RADIO_GAP: f32 = 4.6875;
pub const VIS_RADIO_ROW_GAP: f32 = 9.375;
/// "Data Labels" beside the units select: `text-[11.5px]`.
pub const VIS_LABELS_TEXT: f32 = 11.5;

/// v6 V2: the prototype draws the Visuals chart as `renderChartSvg(vis, items, 780, 380)`, an SVG scaled to its card, so the
/// chart's text grows with the card; the app sizes the chart's text for a drawing this wide (see `tokens::with_view_box`).
pub const VIS_CHART_VIEW_BOX_W: f32 = 780.0;

// v6 P3: the inspector of a Python chart (not in the prototype, which has no Python chart; made from the inspector's own sizes:
// labels `text-[10px]` caps, text `text-xs`, the code box as the editor's `rounded-lg` with `p-2`)
pub const VIS_PY_GAP: f32 = 6.25;
pub const VIS_PY_TEXT: f32 = 11.5;
pub const VIS_PY_CODE: f32 = 10.5;
pub const VIS_PY_RADIUS: f32 = 6.25;
pub const VIS_PY_PAD: f32 = 6.25;

/// The least height a visual is drawn in.
pub const VIS_CHART_MIN_H: f32 = 40.0;
/// The rows the notes under a visual may take before they end in "…" (the whole text is on hover).
pub const VIS_NOTE_ROWS: usize = 2;

/// The box of a visual's filter (not in the prototype; the look of the Pivots page's filter box, `PIV_POP_*`): its width, its gap to
/// the inspector, the list of fields, and the funnel on a field's chip.
pub const VIS_FILTER_W: f32 = 290.0;
pub const VIS_FILTER_GAP: f32 = 6.25;
pub const VIS_FILTER_LIST_H: f32 = 260.0;
pub const VIS_FILTER_ICON: f32 = 10.0;
/// The Order menu of a field (not in the prototype; on the Pivots page's boxes): the height of its list, the gap between its lines and
/// above each group.
pub const ORDER_LIST_H: f32 = 260.0;
pub const ORDER_ROW_GAP: f32 = 0.0;
pub const ORDER_GROUP_GAP: f32 = 6.25;
