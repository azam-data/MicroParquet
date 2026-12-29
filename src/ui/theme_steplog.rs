//! v6 E2: sizes and colours of the step log editor, from the v6 prototype (`openIdeEditor('steps')`, `renderIdeModal`,
//! `renderStepLogSidebar`, the `.ide-*` and `.tok-*` styles). The prototype's root font is 12.5 px, so a Tailwind unit is
//! 3.125 px (`px-4` = 12.5).

use eframe::egui::{self, Color32};

/// `#full-dialog`: `w-[96vw] h-[94vh]`, inside the scrim's 16 px padding.
pub const SLOG_W_FRAC: f32 = 0.96;
pub const SLOG_H_FRAC: f32 = 0.94;
pub const SLOG_SCRIM_PAD: f32 = 16.0;
/// `rounded-xl`.
pub const SLOG_RADIUS: f32 = 9.375;
/// The editors' own window (not in the prototype): its first size, and the smallest that holds every button of the bar.
pub const SLOG_POPOUT_SIZE: [f32; 2] = [1200.0, 760.0];
pub const SLOG_POPOUT_MIN: [f32; 2] = [980.0, 480.0];

/// The toolbar: `h-[46px] px-4 gap-2`, left `gap-2.5`, buttons `gap-1.5`.
pub const SLOG_BAR_H: f32 = 46.0;
pub const SLOG_BAR_PAD_X: f32 = 12.5;
pub const SLOG_BAR_GAP: f32 = 6.25;
pub const SLOG_TITLE_GAP: f32 = 7.8125;
pub const SLOG_BTN_GAP: f32 = 4.6875;
/// The badge: `px-2 py-0.5 rounded pv-bg-accent-soft text-[11px] font-semibold`.
pub const SLOG_BADGE_TEXT: f32 = 11.0;
pub const SLOG_BADGE_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
pub const SLOG_BADGE_RADIUS: f32 = 3.125;
/// The title: `font-semibold text-[13.5px]`.
pub const SLOG_TITLE_TEXT: f32 = 13.5;
/// A title with less room than this is left out.
pub const SLOG_TITLE_MIN_W: f32 = 40.0;
/// The divider between button groups: `h-4 border-l mx-0.5`.
pub const SLOG_DIVIDER_H: f32 = 12.5;
pub const SLOG_DIVIDER_MX: f32 = 1.5625;
/// The close button: `ml-1`.
pub const SLOG_CLOSE_ML: f32 = 3.125;

/// The pages list: `w-[150px] py-2 text-[12px]`; the label `px-3 pb-1.5 text-[10px] uppercase`; a row `mx-1.5 px-2 py-1
/// rounded`, its count `text-[11px]`; the note at the foot `px-3 pt-3 text-[10.5px] leading-snug`.
pub const SLOG_SIDE_W: f32 = 150.0;
pub const SLOG_SIDE_PAD_Y: f32 = 6.25;
pub const SLOG_SIDE_TEXT: f32 = 12.0;
pub const SLOG_SIDE_LABEL: f32 = 10.0;
pub const SLOG_SIDE_LABEL_PAD: egui::Vec2 = egui::vec2(9.375, 4.6875);
pub const SLOG_ROW_MX: f32 = 4.6875;
pub const SLOG_ROW_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const SLOG_ROW_RADIUS: f32 = 3.125;
pub const SLOG_COUNT_TEXT: f32 = 11.0;
pub const SLOG_SIDE_NOTE: f32 = 10.5;
pub const SLOG_SIDE_NOTE_PAD: f32 = 9.375;
/// `leading-snug`.
pub const SLOG_SNUG: f32 = 1.375;

/// The line numbers: `w-11 px-2 mono text-[12px] leading-[1.6]`.
pub const SLOG_GUTTER_W: f32 = 34.375;
pub const SLOG_GUTTER_PAD_X: f32 = 6.25;
pub const SLOG_GUTTER_TEXT: f32 = 12.0;
/// The step numbers beside the line numbers (the owner's wish, not in the prototype): "Step 12", 10.5 px, in the accent.
pub const SLOG_STEPNO_W: f32 = 50.0;
pub const SLOG_STEPNO_TEXT: f32 = 10.5;
/// `.ide-editor-wrap`: JetBrains Mono 12.5 px, line height 1.6; `.ide-textarea`: padding 12 px 14 px.
pub const SLOG_CODE_TEXT: f32 = 12.5;
pub const SLOG_CODE_LINE: f32 = 1.6;
pub const SLOG_CODE_PAD: egui::Vec2 = egui::vec2(14.0, 12.0);

/// `.ide-split-col` / `.ide-split-row`: 5 px, the border colour, the accent while pointed at or dragged.
pub const SLOG_SPLIT: f32 = 5.0;
/// `IDE_STATE.resW` (440, 260 to 70% of the body) and `refH` (190, 90 to 60%).
/// The least width the text keeps when panels stand on both sides.
pub const SLOG_CODE_MIN_W: f32 = 200.0;
pub const SLOG_RES_W: f32 = 440.0;
pub const SLOG_RES_MIN_W: f32 = 260.0;
pub const SLOG_RES_MAX_FRAC: f32 = 0.7;
pub const SLOG_REF_H: f32 = 190.0;
pub const SLOG_REF_MIN_H: f32 = 90.0;
pub const SLOG_REF_MAX_FRAC: f32 = 0.6;

/// The helper's header: `px-3.5 py-1.5 text-[11px]`; its body `grid-cols-2 gap-4 p-3 text-[11.5px]`; a heading
/// `text-[10px] uppercase mb-1.5`; a snippet `p-2 rounded-lg`, title 11.5 semibold, code `mono text-[10px] mt-0.5`; a table
/// `mono text-[11px]`, a column chip `mono text-[10px] px-1.5 py-0.5 rounded gap-1 mt-1`, `mb-2` between tables.
pub const SLOG_PANE_HEAD_PAD: egui::Vec2 = egui::vec2(10.9375, 4.6875);
pub const SLOG_PANE_HEAD_TEXT: f32 = 11.0;
pub const SLOG_REF_GAP: f32 = 12.5;
pub const SLOG_REF_PAD: f32 = 9.375;
pub const SLOG_REF_TEXT: f32 = 11.5;
pub const SLOG_REF_HEADING: f32 = 10.0;
pub const SLOG_REF_HEADING_MB: f32 = 4.6875;
pub const SLOG_SNIP_PAD: f32 = 6.25;
pub const SLOG_SNIP_RADIUS: f32 = 7.8125;
pub const SLOG_SNIP_GAP: f32 = 4.6875;
pub const SLOG_SNIP_CODE: f32 = 10.0;
pub const SLOG_SNIP_CODE_MT: f32 = 1.5625;
pub const SLOG_TABLE_NAME: f32 = 11.0;
pub const SLOG_CHIP_TEXT: f32 = 10.0;
pub const SLOG_CHIP_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const SLOG_CHIP_RADIUS: f32 = 3.125;
pub const SLOG_CHIP_GAP: f32 = 3.125;
pub const SLOG_TABLE_MB: f32 = 6.25;

/// The result pane: header `px-3.5 py-2 text-[11px]`; body `p-3 text-[11.5px]`; the green line `p-2.5 rounded-lg mb-3`,
/// the table `text-[11px]` with rows `py-1`, `leading-relaxed` for the intro.
pub const SLOG_RES_HEAD_PAD: egui::Vec2 = egui::vec2(10.9375, 6.25);
pub const SLOG_RES_PAD: f32 = 9.375;
pub const SLOG_RES_TEXT: f32 = 11.5;
pub const SLOG_RES_TABLE_TEXT: f32 = 11.0;
pub const SLOG_RES_ROW_PAD: f32 = 3.125;
pub const SLOG_OK_PAD: f32 = 7.8125;
pub const SLOG_OK_MB: f32 = 9.375;
pub const SLOG_RELAXED: f32 = 1.625;

/// E4, the SQL result table: `text-[11.5px]`, cells `p-2` (6.25), header on the elevated colour.
pub const SQL_TABLE_TEXT: f32 = 11.5;
pub const SQL_CELL_PAD: f32 = 6.25;
pub const SQL_CELL_MAX_W: f32 = 360.0;
pub const SQL_CELL_MIN_W: f32 = 56.0;

/// `.tok-fn`, light then dark.
pub const SLOG_TOK_FN: (Color32, Color32) = (Color32::from_rgb(0x03, 0x69, 0xA1), Color32::from_rgb(0x7D, 0xD3, 0xFC));

/// `.tok-kw` (600), `.tok-str`, `.tok-num`, `.tok-cmt` (italic), light then dark.
pub const SLOG_TOK_KW: (Color32, Color32) = (Color32::from_rgb(0x0F, 0x76, 0x6E), Color32::from_rgb(0x2D, 0xD4, 0xBF));
pub const SLOG_TOK_STR: (Color32, Color32) = (Color32::from_rgb(0x15, 0x80, 0x3D), Color32::from_rgb(0x86, 0xEF, 0xAC));
pub const SLOG_TOK_NUM: (Color32, Color32) = (Color32::from_rgb(0xB4, 0x53, 0x09), Color32::from_rgb(0xFC, 0xD3, 0x4D));
pub const SLOG_TOK_CMT: (Color32, Color32) = (Color32::from_rgb(0x94, 0xA3, 0xB8), Color32::from_rgb(0x64, 0x74, 0x8B));

/// E3, the suggestions pop-up (`#ide-ac`): `absolute left-14 top-10 w-64 pv-surface border rounded-lg shadow-lg p-1`; its
/// label `px-2 py-0.5 text-[9.5px] uppercase`; a row `px-2 py-1 rounded mono text-[11.5px]`, accent-soft and accent while
/// pointed at.
pub const SLOG_AC_W: f32 = 200.0;
/// Gap between the typed word and the suggestions box (the prototype puts the box right under the line).
pub const SLOG_AC_GAP: f32 = 2.0;
pub const SLOG_AC_PAD: f32 = 3.125;
pub const SLOG_AC_RADIUS: f32 = 7.8125;
pub const SLOG_AC_LABEL: f32 = 9.5;
pub const SLOG_AC_LABEL_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
pub const SLOG_AC_ROW_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
pub const SLOG_AC_ROW_RADIUS: f32 = 3.125;
pub const SLOG_AC_TEXT: f32 = 11.5;
/// The tip over a command in the text: the width of its guide.
pub const SLOG_TIP_W: f32 = 420.0;

// v6 P2: the Python editor's printed-output box under the result (not in the prototype, which has no output panel; made
// from the pane's own sizes: label `text-[11px]` semibold, box `rounded-lg` with `p-2`, `mt-3` above it)
/// Share of the result pane the printed output takes after a good run.
/// The Python help panel at the right (not in the prototype).
pub const PY_HELP_W: f32 = 300.0;
pub const PY_OUT_FRAC: f32 = 0.35;
pub const PY_OUT_MIN_H: f32 = 90.0;
/// `mt-3` (12.5 px units).
pub const PY_OUT_GAP: f32 = 9.375;
/// `mb-1`.
pub const PY_OUT_LABEL_GAP: f32 = 3.125;
/// `p-2`.
pub const PY_OUT_PAD: f32 = 6.25;

// v6 P3: a Python chart's picture in the Python editor's result pane (not in the prototype, which has no Python charts)
/// Share of the result (above the printed output) the picture takes; the numbers behind it are under it.
pub const PY_CHART_FRAC: f32 = 0.6;

// The saved code list and the notebook's cells (not in the prototype, which has neither; made from the pages list, the
// buttons and the panes above: `px-3` = 9.375, `py-1` = 3.125, `rounded-lg` = 7.8125)
/// The list beside the SQL and Python editors, a third wider than the pages list: it holds names.
pub const CODE_SIDE_W: f32 = 200.0;
/// Between the list's groups.
pub const CODE_GROUP_GAP: f32 = 12.5;
/// Between the New, Save, Rename and Delete buttons.
pub const CODE_BTN_GAP: f32 = 4.0;
/// The bar over the cells: its height and side padding.
pub const NB_BAR_H: f32 = 34.0;
pub const NB_BAR_PAD_X: f32 = 9.375;
/// The column that says "In [3]", and the text in it.
pub const NB_PROMPT_W: f32 = 56.0;
pub const NB_PROMPT_TEXT: f32 = 10.5;
/// Around the list of cells, and between two cells.
pub const NB_PAD: f32 = 9.375;
pub const NB_CELL_GAP: f32 = 9.375;
/// A cell: its corners, its padding, and the room of its line numbers.
pub const NB_RADIUS: f32 = 4.6875;
pub const NB_CELL_PAD: egui::Vec2 = egui::vec2(9.375, 6.25);
pub const NB_LINENO_W: f32 = 25.0;
/// The bar at the left of the cell that is chosen.
pub const NB_MARK_W: f32 = 3.0;
/// The small buttons at a cell's top right.
pub const NB_TOOL: f32 = 20.0;
pub const NB_TOOL_TEXT: f32 = 13.0;
/// Between a cell and what it shows, and between two results.
pub const NB_OUT_GAP: f32 = 6.25;
/// The tallest printed text and table before they scroll.
pub const NB_TEXT_MAX_H: f32 = 260.0;
pub const NB_TABLE_ROWS: usize = 10;
/// Headings of a text cell (levels 1, 2, 3 and below) and its text.
pub const NB_HEADINGS: [f32; 3] = [18.0, 15.0, 13.0];
pub const NB_NOTE_TEXT: f32 = 12.5;
