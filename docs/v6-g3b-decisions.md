# v6 G3b: Pivots, Visuals and KPIs as written steps; budget tables, column kinds, column/ratio/plan measures

## What was built
- **Pivots, Visuals and KPIs follow G3a's pattern** (`write_state`, `diff`, `apply`; `apply(before, diff(before, after)) == after`;
  `write_state` read back gives the state). The three pages share one module, `steps_lang/record_page.rs`, and differ only by a
  `Kind` (`pivot_cmds.rs`, `visual_cmds.rs`, `kpi_cmds.rs`): `Pivot.Add/Edit/Delete`, `Visual.Add/Edit/Delete`, `Kpi.Add/Edit/Delete`.
- **Every saved setting is an argument under its saved name**, with the new item's value as its default. The guide entries are
  *built from the saved defaults* (`PivotSpec`, `ChartSpec`, `KpiSpec` read from `{}`), so the guide and the project file cannot
  drift apart; a test pins each default (`tests/v6_g3b_page_steps.rs`). The settings the page's notes name come first, the rest
  follow alphabetically (the project's own order for a record). A setting at its default is not written.
- **What an item is.** A pivot is a tab: `name` is the tab name, `table` the data table it was made on (its `data_tab`). A visual is
  a chart tab: `name` is the tab name, `table` the table it reads. A KPI card is a KPI item of the dashboard: `title` is the title it
  shows, `page` the dashboard page it is on. Tables are named by tab name, never by key; the key inside a column card's source
  (`source = {Value = {tab = "Deposits", …}}`) is written as the tab name too.
- **Check** reads the lines and checks as the pages do: the table is open, the settings are ones the app reads, every field is a
  column of the table (or a date part, a lookup field, a measure), a pivot has a value and a row or column, a visual has a category,
  a card's measure is in the model and its page is on the dashboard. **Apply** makes the page match: items gone are deleted,
  items that differ are changed, new ones are made. Order is not applied (tabs open at the end; a new card goes where the
  dashboard puts a new card).
- **Undo.** A pivot edit is one undoable change of its tab (logged on Pivots); the visuals' charts are one undoable change
  (`snap.visuals`); the cards are one undoable change of the dashboard (`settle_dashboard_edit`). A pivot or visual made or deleted
  is only written to the step log ("New pivot 'x'", "Delete visual 'x'"), as on the pages themselves.
- **G3a's leftovers.** `Model.Plan/EditPlan/RemovePlan` (budget tables, same shape as the links), `Model.ColumnKind(table, column,
  kind)` (`"Balance"`, `"Flow"`, `"YtdBalance"` or `none` to untag), and `Measure.Column`, `Measure.Ratio`, `Measure.Plan` (the
  model's own column, ratio and plan measures). The three measure commands *set* a measure (add it, or replace the one of that name
  in its place); `Measure.Delete` now deletes a formula or a model measure by name. A rename is a delete and an add in its place.
  Checks are the Measures dialog's own (`measures::check_measure`) and the plan dialog's.
- **No format change.** Nothing new is saved in the project; the commands are the editor's view of what was already saved. Format stays 13.
- **Names used inside `ModelState`/`MeasuresState`**: `ModelState` gained `plans` and `column_kinds` (kept sorted by table and
  column); `ModelUndoState` is a 5-tuple so one Undo takes plans and tags back with the links; `MeasuresState` gained `model`
  (column, ratio, plan measures, kept in that order).

## Choices
- **A rename is a delete and a new one for a pivot or visual** (the tab is made again), because a page is matched by name. The
  `Edit` command's `new_name` still reads and writes; Apply does the rename as delete + add, which opens the tab again.
- **Pivots kept in Visuals only** (made from the Visuals shelves, `visual_only_ids`) are not listed on the Pivots page, as on the page.
- **A pivot made on a file that is not a project table** has no table in the project: the page shows why as a note and Apply
  refuses to change it until the project is saved.
- **A project key left inside a setting** (a lookup field's `data_tab`/`lookup_tab`, a date part) is written as it is saved; only the
  table the item belongs to is named by tab name. Keys stay the same from month to month, so replay is not harmed.
- **The Pivots page's Undo.** Outside Data, Ctrl+Z goes to the pages' stack, so a pivot edit made here is taken back from the Data
  page (the tab's own history), exactly like a pivot edit made on the Pivots page. Not changed.

## Not done / does not match the prototype (tell the owner)
- The prototype's one-line forms (`Pivot.Add("name", rows = …)`) have no table argument; the app names the table too, so a line
  reads back exactly with one reader.
- A card's `title_override` (a name set on the Dashboard) is shown as the card's name; Edit keeps an override and sets it to the new
  name. The Dashboard and Report pages are G3c.
- Pivots and visuals are matched by name, so two with the same name cannot be written (the page says so as a note).
- The "Sources / next month" page can now replay every page but Dashboard and Report (G3c).
