# v6 G3a: Model and Measures as written steps; Upper, Trim, formula column, Check total

## What was built
- **A pattern every page follows** (`src/steps_lang/pages.rs`): a page keeps its state as before and has `write_state`
  (the whole page as commands), `diff` (the commands of one change: the commands between the page before and after) and
  `apply` (one command run on a state). Tested both ways: `apply(before, diff(before, after)) == after`, and reading
  `write_state(s)` from an empty page gives `s`. `list_diff` is shared: kept items edited in place, gone ones removed, new
  ones added `at` their place, a rename in place is an edit; when items were moved, all are removed and added again, so
  the result is always exact. Arguments, defaults and errors come from the guide entry (`guide_pages.rs`), as for Data.
  G3b/G3c add Pivots, Visuals, KPIs, Dashboard and Report as `<page>_cmds.rs` + guide entries + a branch in
  `ui/v6/step_editor_pages.rs`.
- **Model** (`model_cmds.rs`): `Model.Link`, `Model.EditLink`, `Model.RemoveLink`, `Model.AsOf("31/12/2026" | "latest")`,
  `Model.Calendar(year_starts = "July", week_starts = "Saturday")`. The state is what the Model page changes and Undo keeps.
- **Measures** (`measure_cmds.rs`): `Measure.Add`, `Measure.Edit` (with `new_name` for a rename), `Measure.Delete`,
  `Measure.Meta` (folder, target, format of a column/ratio/plan measure). Every `MeasureMeta` field is an argument under
  its saved name, with the new measure's value as default (a test pins them). `check` refuses what the Measures page
  refuses (bad name, syntax error, unknown measure, a measure that uses itself, settings for a measure that isn't there).
- **Step log editor**: Model and Measures now show the page as it is (commands), then the notes. ✓ Check reads and checks
  them; Apply changes makes the page match them: one undoable change per page through the one change path, logged as
  "Change the model / the measures in the step log editor". Links are checked with the Edit Relationship dialog's rules;
  a measure a pivot or KPI card uses can't be deleted or renamed here. Tidy and Export write them in the app's form.
- **Data steps** (`src/text_steps.rs`, format 13): `Text.Upper` / `Text.Lower` (ChangeCase), `Table.Trim` (TrimText: ends
  cut, runs of spaces made one, as the prototype's Trim & Clean), `Table.AddColumn(Prev, "name", "formula")` (FormulaColumn,
  an SQL expression read by Polars), `Check.Total(Prev, "Balance", 2099558191.43, tolerance = 0.005)` (CheckTotal: stops
  the steps and says by how much). Python export writes each. Ribbon: Trim & Clean, UPPERCASE and Check total… now work on
  the selected column (they were "not built yet"); Check total takes the engine's total of every row (Column inspector).

## Choices
- **The page's state, not each history line, is what replays.** The project's change history stays plain notes; the
  pages are written as commands from their state. A future "Sources / next month" page replays the Data sections and the
  page commands on new files; tables are named by tab name, never by path or project key (a table without a key gets one
  when Apply needs it). Storing the commands on each history line would need another format change; not needed for replay.
- **Apply only changes the pages the list shows** (All, or that page). A page command on another page's view is refused,
  so a Model view can't empty the measures. A page that can't be written (a link to a table that isn't open) shows why as a
  note, and Apply refuses to change it.
- **Format 13**: the four new step kinds would be skipped by a version 12 build, a silently wrong number, so the version
  went up. Fixtures and replay hashes regenerated (only the project-bytes hashes changed).
- **Check total… adds the step at once** with the current total (the prototype's button has no dialog behind it). The
  number can be changed in the step editor. Default tolerance 0.005 (half a paisa).
- **Calendar on/off is not a command**: turning it on builds a table; it stays in Model ▸ Set up. `Model.Calendar` only
  sets the fiscal year and week start, and is refused when there is no calendar.
- `models.rs` and `engine.rs` are at their size caps: `impl SqlJoinKind` moved to `sql_run.rs`, one arm compacted; caps
  lowered to the new sizes. Delete-measure's "used by" code moved to `formula_measure_users` (shared with the editor).

## Not done / does not match the prototype (tell the owner)
- The prototype writes `Model.Link("alco_deposits"[Product_Code] -> "product_master"[Product_Code])` and
  `Measure.Add("Closing balance", SUM([Balance]), kind = "stock")`, and `Table.AddColumn(…, (Rate_Pct - Cost) * 100)`:
  the app writes keys as a list of records and formulas in double quotes, so every line reads back exactly with one reader.
- The prototype's `Table.TransformColumns(Prev, {"col", Text.Upper})` is `Text.Upper(Prev, ["col"])` (with `Text.Lower`).
- `Model.Calendar` takes `year_starts` / `week_starts`, not the prototype's `column` / `order` (the calendar's date links
  are set in its dialog).
- Model measures themselves (column, ratio, plan measures) are still made in Model ▸ Set up; only their folder, target and
  display are commands. Plans (budget tables) and column kinds are not commands yet.
- A rename from the step editor does not carry pivots and KPI cards along (the Measures page does), so it is refused when
  the measure is used.
- Pivots, Visuals, KPIs, Dashboard and Report are still notes (G3b, G3c).
