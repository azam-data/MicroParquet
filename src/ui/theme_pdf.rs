//! v6 D4: the sizes of the PDF import page (`PDF_*`), in their own file so theme.rs stays under the size limit. The page's
//! sizes are the v6 prototype's (Pivotry-v6.html, renderPdfImportModal), measured at 1536 x 864; its spacing is in the
//! prototype's 12.5 px units (p-2 = 6.25, p-3 = 9.375, px-4 = 12.5). Names of the prototype's classes are in the comments.

use egui::Color32;

/// The width of the wizard's list of matched tables, left of the page picture.
pub const PDF_TABLE_LIST_W: f32 = 300.0;
/// The nominal size of a text box on the page picture, in PDF points (scaled with the page).
pub const PDF_PREVIEW_TEXT_PT: f32 = 7.0;
/// The smallest a text box's text is drawn on the page picture, in pixels.
pub const PDF_PREVIEW_TEXT_MIN: f32 = 3.0;
/// A piece of text is drawn smaller when it would be this much wider than on the PDF.
pub const PDF_TEXT_FIT_SLACK: f32 = 1.02;
/// Where the baseline sits in a line of text when the font does not say (share of its height).
pub const PDF_BASELINE_SHARE: f32 = 0.8;
/// Text this far (px) above or below the visible part of the page is not laid out.
pub const PDF_TEXT_CULL_PX: f32 = 40.0;
/// The marked band reaches this far above the top row's baseline, in PDF points (a line of text).
pub const PDF_ROW_ABOVE_PT: f64 = 9.0;
/// ... and this far below the bottom row's baseline.
pub const PDF_ROW_BELOW_PT: f64 = 3.0;
/// The outline of the marked band.
pub const PDF_PREVIEW_STROKE: f32 = 1.5;
/// The page's outline and the column dividers on the page picture.
pub const PDF_PREVIEW_LINE: f32 = 1.0;
/// The rows the preview step lists (all are imported).
pub const PDF_PREVIEW_ROWS: usize = 200;
/// v6 D4: rows shown in the page's live preview, so the checks and settings below stay in reach (all rows are imported).
pub const PDF_PAGE_PREVIEW_ROWS: usize = 12;
/// R22: the most cells the check after reading lists by name (all are marked in the table).
pub const PDF_CHECK_LIST_MAX: usize = 12;
/// R16b "Mark a table": the most heading lines a box may have.
pub const PDF_MAX_HEADING_LINES: usize = 12;
/// How close (pixels) the pointer must be to a column line to drag it.
pub const PDF_DIVIDER_GRAB_PX: f32 = 6.0;
/// The smallest box that counts as drawn (PDF points); a click is not a box.
pub const PDF_MIN_BOX_PT: f64 = 6.0;
/// The width of the section-heading words box.
pub const PDF_MAKER_FIELD_W: f32 = 120.0;
/// The tallest the marked table's preview is drawn.
pub const PDF_MAKER_GRID_H: f32 = 320.0;
/// How often the wizard looks for the finished read of a file, in milliseconds.
pub const PDF_WIZARD_POLL_MS: u64 = 100;
/// R16c: the height of the page window and of the controls beside it in "Mark a table" (each scrolls
/// on its own, so the dialog fits 1536 × 864 at 125 % without scrolling to reach the page).
pub const PDF_MARK_VIEW_H: f32 = 440.0;
/// S1: the page's own window: its opening and smallest size, the table strip under the page, the least page height.
pub const PDF_POPOUT_SIZE: [f32; 2] = [1100.0, 760.0];
pub const PDF_POPOUT_MIN_SIZE: [f32; 2] = [600.0, 420.0];
pub const PDF_POPOUT_TABLE_H: f32 = 180.0;
pub const PDF_POPOUT_MIN_PAGE_H: f32 = 200.0;
/// R16c: the square handles on the middle of the box's edges (px).
pub const PDF_EDGE_HANDLE_PX: f32 = 7.0;
/// R21: the size of the name over another table's outline on the page in "Mark a table".
pub const PDF_OTHER_TABLE_LABEL_PX: f32 = 11.0;
/// R16c: the width of a column-name box in the editor.
pub const PDF_RENAME_W: f32 = 170.0;
/// S3: the most page lines offered as the line that names a sentence's period.
pub const PDF_PERIOD_LINES_MAX: usize = 12;
/// S3: the height of the list of lines that name a period, and the least height of the list of sentences.
pub const PDF_PERIOD_LINES_H: f32 = 96.0;
pub const PDF_SENTENCE_LIST_MIN_H: f32 = 120.0;
/// S3: the box for a value's name typed beside its sentence.
pub const PDF_SENTENCE_NAME_W: f32 = 255.0;
/// R20: the PDF table editor's rows: the row-gap setting's range and step (points), the row numbers beside the box.
pub const PDF_ROW_TOL_MIN: f64 = 0.5;
pub const PDF_ROW_TOL_MAX: f64 = 12.0;
pub const PDF_ROW_TOL_STEP: f64 = 0.1;
pub const PDF_ROW_NUMBER_PX: f32 = 10.0;
pub const PDF_ROW_NUMBER_GAP: f32 = 3.0;
/// How strongly a row left out is tinted red on the page picture.
pub const PDF_LEFT_OUT_ALPHA: f32 = 0.18;
/// R20: a row change made again on the same printed line takes the first back (points).
pub const PDF_ROW_EDIT_NEAR_PT: f64 = 1.0;

// ------------------------------------------------------------------------------------------------ v6 D4: the page
/// #full-dialog: w-[96vw] h-[94vh], rounded-xl (9.375 px).
pub const PDF_PAGE_VW: f32 = 0.96;
pub const PDF_PAGE_VH: f32 = 0.94;
pub const PDF_DIALOG_RADIUS: f32 = 9.375;
/// The header: h-[44px] px-4, items gap-2.5 on the left and gap-2 on the right; the switch has ml-2 more.
pub const PDF_HEAD_H: f32 = 44.0;
pub const PDF_HEAD_PAD_X: f32 = 12.5;
pub const PDF_HEAD_GAP_L: f32 = 7.8125;
pub const PDF_HEAD_GAP_R: f32 = 6.25;
pub const PDF_SEG_LEAD: f32 = 6.25;
/// "PDF Import": text-[11px] font-semibold, px-2 py-0.5, rounded (3.125).
pub const PDF_BADGE_TEXT: f32 = 11.0;
pub const PDF_BADGE_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
pub const PDF_BADGE_RADIUS: f32 = 3.125;
/// The file's name (font-semibold text-[13px]) and "Page 14 of 42" (text-[11px], muted).
pub const PDF_FILE_TEXT: f32 = 13.0;
pub const PDF_PAGE_TEXT: f32 = 11.0;
/// The zoom group: pv-elevated border rounded-md (4.6875) px-1.5 py-0.5, gap-1; the % is mono text-[11px] w-10.
pub const PDF_ZOOM_RADIUS: f32 = 4.6875;
pub const PDF_ZOOM_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const PDF_ZOOM_GAP: f32 = 3.125;
pub const PDF_ZOOM_LABEL_W: f32 = 31.25;
/// The page's zoom (percent): 100 = one PDF point to one point on screen; 70 to 150, 15 at a time.
pub const PDF_ZOOM_DEFAULT: u32 = 100;
pub const PDF_ZOOM_MIN: u32 = 70;
pub const PDF_ZOOM_MAX: u32 = 150;
pub const PDF_ZOOM_STEP: u32 = 15;
/// The body: grid-cols-12; the recipes are col-span-2, the page col-span-6, the table col-span-4.
pub const PDF_COLS: f32 = 12.0;
pub const PDF_SIDE_COLS: f32 = 2.0;
pub const PDF_PAGE_COLS: f32 = 6.0;
/// The recipes: p-2.5, text-[11.5px], items space-y-1; the heading text-[10.5px] semibold uppercase px-1 pb-1.
pub const PDF_SIDE_PAD: f32 = 7.8125;
pub const PDF_SIDE_GAP: f32 = 3.125;
pub const PDF_SIDE_HEAD_TEXT: f32 = 10.5;
pub const PDF_SIDE_HEAD_PAD: f32 = 3.125;
/// A recipe: p-2 rounded-lg (6.25), its name font-medium 11.5, what it reads text-[10px] muted.
pub const PDF_RECIPE_PAD: f32 = 6.25;
pub const PDF_RECIPE_RADIUS: f32 = 6.25;
pub const PDF_RECIPE_TEXT: f32 = 11.5;
pub const PDF_RECIPE_SUB_TEXT: f32 = 10.0;
/// "This recipe makes": p-2 rounded-lg pv-elevated border, text-[10.5px].
pub const PDF_MAKES_TEXT: f32 = 10.5;
/// The page pane: pv-canvas p-6 (18.75).
pub const PDF_PANE_PAD: f32 = 18.75;
/// The box round the table: rounded (3.125), border-teal-700/40.
pub const PDF_BOX_RADIUS: f32 = 3.125;
pub const PDF_BOX_BORDER_ALPHA: f32 = 0.4;
/// A column guide: w-0.5 line; its number in a w-4 h-4 circle, text-[9px] bold.
pub const PDF_GUIDE_W: f32 = 1.5625;
pub const PDF_GUIDE_DOT: f32 = 12.5;
pub const PDF_GUIDE_NUM: f32 = 9.0;
/// The table pane's header: px-4 py-2.5; its title font-semibold text-[12.5px], the line under it text-[11px] muted; the
/// count pill text-[10.5px] semibold, px-2 py-0.5, rounded-full.
pub const PDF_PREV_HEAD_PAD: egui::Vec2 = egui::vec2(12.5, 7.8125);
pub const PDF_PREV_TITLE: f32 = 12.5;
pub const PDF_PREV_SUB: f32 = 11.0;
pub const PDF_PILL_TEXT: f32 = 10.5;
pub const PDF_PILL_PAD: egui::Vec2 = egui::vec2(6.25, 1.5625);
/// The table: in p-3; text-[11.5px], cells p-2, the heading row pv-elevated.
pub const PDF_PREV_BODY_PAD: f32 = 9.375;
pub const PDF_CELL_TEXT: f32 = 11.5;
pub const PDF_CELL_PAD: f32 = 6.25;
/// The most of the table's width a column of words takes (the rest is the numbers').
pub const PDF_TEXT_COL_SHARE: f32 = 0.45;
/// v6 D4: the most all the columns of words take together, so a number column stays in view.
pub const PDF_TEXT_COLS_SHARE: f32 = 0.7;
/// The checks: mt-4 p-3 rounded-lg pv-elevated border, text-[11.5px], lines space-y-1.5.
pub const PDF_CHECKS_GAP: f32 = 12.5;
pub const PDF_CHECKS_PAD: f32 = 9.375;
pub const PDF_CHECKS_LINE_GAP: f32 = 4.6875;
/// The recipes dialog ("Edit recipes…"): the prototype's small dialog (max-w-[540px], max-h-[86vh]).
pub const PDF_RECIPES_DIALOG: egui::Vec2 = egui::vec2(540.0, 600.0);
/// The width a recipe's name is typed in, in that dialog.
pub const PDF_RECIPES_FIELD_W: f32 = 300.0;

/// The page's border: border-slate-300 (the page is paper in both themes).
pub fn pdf_page_border() -> Color32 {
    Color32::from_rgb(0xCB, 0xD5, 0xE1)
}

/// shadow-lg under the page (0 10px 15px -3px rgb(0 0 0 / 0.1)).
pub fn pdf_page_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: egui::vec2(0.0, 10.0), blur: 15.0, spread: 0.0, color: Color32::from_black_alpha(26) }
}
