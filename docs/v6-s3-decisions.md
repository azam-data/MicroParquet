# v6 S3: Settings and Viewer mode: decisions

Session S3 of the Pivotry v6 build plan. Both editions. Checked against `Pivotry-v6.html` (`openSettingsModal`, `openViewerShare`,
`setAppMode`). Pictures: `pivotry/v6-shots/s3/` (prototype_*.png and app_microparquet_*.png).

## What changed
- **Settings dialog** moved to `src/ui/v6/settings.rs` (the old `ui/settings_dialog.rs` is deleted). Nine entries in the prototype's
  order and words: Display, Units, Calendar, As-of date, House colours, Sort lists, Toolbar & panels, Edition, About. Sizes are in the
  theme (`SET_*`, each with the prototype's class in the comment): list 190 px, 12 px text, body at most 560 px, rows with the label on the
  left and the control on the right, dialog 78 vw (at most 1180) and tall.
- **Display** has the prototype's rows: Theme (Light / Dark), Default app zoom (100, 125 "office laptop", 150 %), Rail starts folded,
  Open the window maximised, Design kit…, and Classic layout (MicroParquet). Two new saved choices in `settings.json`:
  `rail_starts_open` (default off = folded) and `open_maximised` (none = as the window was left, as before).
- **Units** uses the prototype's list and wording (Plain numbers, Thousands (K), Lakh (L), Millions (M), Crore (Cr), Billions (B)) and a
  number box for decimal places (0 to 6).
- **Calendar** is two lists (fiscal year starts, week starts) that apply at once. The "Save calendar" / "Defaults" buttons and the month grid
  are gone. Steps keep the calendar they were made with, as before.
- **House colours** shows the house colours as squares, "Edit colours…", "Import Power BI theme…", and (moved here from Display) the colour
  theme chips and their preview.
- **Sort lists** shows the saved lists as cards and "New list". **Toolbar & panels** keeps its two columns of boxes and gets the prototype's
  "Show the summary strip" (moved from Display).
- **Edition** shows which program this is. **About** shows name, version and "works fully offline".
- **Viewer mode** now has the prototype's **Share ▾** button (accent colour, in the place of Projects / Save / Undo / Redo). Its menu:
  PDF, PowerPoint, HTML (open the Dashboard's export dialog), the numbers to Excel (the tab Excel export), Save a viewer copy, Show the
  saved file in its folder. Code: `src/ui/v6/viewer_share.rs`, wording in `ui::v6::words::viewer`. Viewer mode's pages (KPIs, Dashboard,
  Report) and its read-only refusals were done in S1 and R9.
- **Change path:** every edit made in Settings that changes numbers or tables (units, decimals, summary row, calendar, toolbar buttons) is
  written to the step log through `MicroParquetApp::apply` (`Change::no_undo`), one line per setting, as S1 set up; the dialog is wrapped by
  `log_settings_changes`. The new choices (zoom, rail, maximised, theme) are how one person likes the app, so they are not logged, like the
  theme and the zoom before.

## Not matched, told to the owner
1. **Edition cannot be switched.** The prototype's two buttons are a preview. Here the edition is chosen when the program is built (the
   banking code is not in Pivotry), so both buttons are shown, the other one is greyed with a hint, and a note says so.
2. ~~Viewer copy~~ (done in this PR, owner chose the exact match): the project file is **format version 6** with a `viewer_only` flag
   (always written; fixtures and tests regenerated, CLAUDE.md and the guide say 6). "Save a viewer copy" writes the saved project with the flag
   on; opening it starts Viewer mode. Switching to Author mode clears the flag, so an author who opens a copy can edit and save it normally.
   The toggle is not locked: Viewer is "read-only" by the app's refusals, not by a password.
3. ~~Dialog frame~~ (done for Settings): `Dialog::show_prototype` in `ui/theme.rs` is the shared frame helper: centred in the work area, a
   `rounded-xl` box, header row with a 14 px semibold title and a ghost ✕, a rule under it. Only Settings uses it now. **Every other dialog still
   uses the old frame** (top-placed, egui title bar); moving them is listed for a later session (about 120 dialogs).
4. **Dim background.** A plain dimmed tint, not a blur (egui can't blur): already in the egui list.
5. **Checkboxes** in the Settings rows are egui's checkboxes (tick on a rounded box); the prototype's are filled accent boxes.
6. **Rows the app has and the prototype does not:** Reduce motion, Density (Comfortable / Compact), Raw numbers in the unit list. Kept so
   no setting is lost.
7. **Rows the prototype has and the app does not:** "Dates in files are D/M/Y / Y-M-D" (Calendar): dates are read per column in the
   Columns and types dialog, there is no one global switch; "Take the as-of date from the file's snapshot column" (As-of date): the as-of
   date is set in the Model set-up. The As-of section shows the date and opens that step.
8. **Default zoom** offers the prototype's three values; Ctrl + / Ctrl − and the status bar still set any zoom from 50 to 200 %, and
   "Make this the default" is reached through those. The dialog shows the stored value (for example "105%") when it is not one of the three.

## Tests (`src/ui/v6_s3_tests.rs`)
The nine entries and their order; every section draws inside the window at 1229 × 820 and 800 × 560 with the list buttons 177.5 px wide;
Display has the prototype's rows; rail and maximised choices are saved and read back; Edition shows both buttons and cannot change the
edition; Viewer has "Share ▾" and no Projects / Save / Undo / Redo and does not run into the search box; the viewer copy's name and its
refusals (no project, unsaved changes); units go through the change path. The old Settings test in `render_tests_ui.rs` follows the new
names. Stub proof: `viewer_copy_path` returning the project's own path fails `s3_the_viewer_copy_is_named_beside_the_project_and_never_overwrites`.
`S3_WRITE_SHOTS=1` writes the pictures.

## Another trap
A vertical `ScrollArea` inside `ui.horizontal_top` inherits the left-to-right layout: wrap its content in `with_layout(top_down)`.

## A trap found
`ui.set_min_height` inside the dialog body (a scroll area) made buttons in the body stop taking clicks; the dialog's `fill_height()` is
used for the height instead.
