# v6 E2: the step log editor

## What was built
- **Step log editor** (`src/ui/v6/step_editor.rs`, sizes in `src/ui/theme_steplog.rs`, wording in `v6::words::steplog`):
  Data ▸ View ▸ Advanced Step Editor, or Ctrl+K "Advanced step editor". The prototype's full-screen dialog
  (`openIdeEditor('steps')`): toolbar (✓ Check, Export log, Import log, Audit CSV · Tidy / Format, Copy, Paste, ? Helper ·
  Replay on another file…, Apply changes, ✕), the Pages list with counts, the editor with line numbers and colours
  (`.tok-*`), the helper (snippets and the open tables' columns, click to insert), and the Check and audit pane. Both
  splitters drag (result pane 260 px to 70%, helper 90 px to 60%).
- **The log as text** (`src/steps_lang/log.rs`): each open table's steps under a `Data.Table("name")` line, then every
  change of the project as a note: `// #n · Page · when · who` and `// what changed`. A page in the list shows only its
  changes (Data also shows the steps).
- **Check** (`src/step_replay.rs`, on the worker): reads the text, finds each table, runs every step on it, and stops at the
  first step that cannot run, naming its place, line and command ("Stopped at step 2 (line 3, Table.RenameColumn): Column
  'Nope' does not exist at this step."). When all run: rows and the control column's total before and after the steps,
  from the engine, and the changes per page.
- **Apply changes**: one change per table whose steps differ, through the one change path (Undo, the step log line
  "Change the steps in the step log editor (table 'X')"); the tab is rebuilt.
- **Export log** (.mplog in MicroParquet, .pivlog in Pivotry; both apps read both), **Import log** (a log or a recipe; one
  table whose name is not open goes on the open table), **Audit CSV** (`No,Page,When,Who,Step`, CSV-quoted).
- **Replay on another file**: the open table's steps (as edited) on a CSV or Parquet file; a CSV is read with the table's
  own file settings when the table is a CSV. Stops at the first step that cannot run and names it, and then opens no tab;
  otherwise opens the file as a new tab with the same steps.
- **Macros are replaced by recipe files**: a recipe is one `Data.Table(...)` section with `format = 10` and the recipe's
  saved fields (`control_column`, `enforce_balance_control`, `optional_ingestion_schema`, `summary`, `description`,
  `created_at`), so it reads back exactly. Data ▸ Share ▸ Macros saves and loads these; `--macro-file` in headless mode
  reads them. The JSON macro code (`save_macro_to_file`, `load_macro_from_file`, `macro_from_json`, `macro_file_version`,
  `MACRO_FORMAT_KEY`) is deleted; the 13 JSON macro fixtures were converted to `.pivlog` (each checked to read back to the
  same saved JSON) and the tests use them.
- **Batch takes recipe files**: the batch converter has "Recipe (optional)…". Its steps run on every file before it is
  written; a file where a step cannot run is an ERROR row that names the step, and nothing is written for it. The row
  check compares the file's lines with the rows read, before the steps.

## Choices
- **Only Data steps are commands.** The other pages still save their changes as before/after states with a plain label
  (F2), so their lines are notes. Giving every page commands (Model.Link, Measure.Add …) would need each page's edits
  rebuilt as commands and a format change; not in this session.
- **The section line is a command** (`Data.Table`), not a comment, so the reader can say which table a step is for and
  refuse a step that comes before any table.
- **No format change** (still 10). A recipe file carries `format = 10` and is refused, in the project's words, when it is
  older or newer. JSON macros are refused in plain words: they only existed since F1 (format 4 to 10), and every older one
  was already refused.
- **Undo** writes its own "Undo: …" line (F2), so the list's note says "Undo and Redo add their own line", not the
  prototype's "Undo removes the last line".
- **A click outside** closes the editor as in the prototype, but not while there are changes that are not applied
  (so a stray click does not lose them). Changing page with unapplied changes is refused with a message.

## Not done / does not match (tell the owner)
- **Paste** is greyed: egui cannot read the clipboard from a button. Ctrl+V in the editor pastes.
- **Replay** replays one table's steps, not the whole project: the prototype promises "a new project with the same model,
  measures, pivots, visuals, KPIs, dashboard and report". Those pages are not commands yet (see above).
- **Check total** (`Check.Total`) and the prototype's other snippets (`Table.AddColumn` with a formula, `Table.Trim`) have
  no step behind them; the snippets are three real commands from the guide instead (Keep some columns, Rename a column,
  Round a column).
- **No autocomplete** pop-up while typing (prototype `updateIdeAutocomplete`); the helper's column chips insert names.
- **Line numbers** sit level with the lines; the prototype's gutter (`py-3`) sits 2.6 px higher than its text.
- **✨** before Tidy / Format is left out (no colour emoji in egui); **✕** is the Phosphor X.
- **The dialog** has no backdrop blur and no open animation, like the other v6 dialogs.
- The project's step log still has no command for a setting or a tab closed on other pages: those lines are notes.
