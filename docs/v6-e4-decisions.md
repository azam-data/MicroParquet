# v6 E4: the full-screen SQL editor

## What was built
- **Data ▸ View ▸ SQL Editor** (and Ctrl+K "Full-screen SQL editor…", new command `SqlEditor`) opens the prototype's SQL IDE
  (`openIdeEditor('sql')`). It is the step editor's dialog (E2/E3/E5) with a SQL toolbar, so the line numbers, both
  splitters, the helper and the colours are shared (`src/ui/v6/sql_editor.rs`, branches in `step_editor.rs`).
- **Toolbar** as the prototype: Import .sql, Export .sql | Tidy / Format, Copy, Paste (greyed, as in E2), ? Helper |
  ▶ Run Query, Save as Step, Open Result in New Tab, ✕. Ctrl+Enter runs.
- **Run Query** runs on **Polars SQL** (already in the app, no DuckDB). The engine is `src/sql_run.rs`
  (`run_sql_preview`): it builds the open table with its steps, runs the query as `TransformStep::SqlQuery` does, and gives
  back the first 200 rows as text, the count of all rows and the time. The live result pane (right) shows the table and
  "Executed in N ms · N rows returned".
- **Save as Step** and **Open Result in New Tab** use the SQL tab's own check, then `push_step_to_active_tab` (the same
  path as before). The pane says what happened. A bad query is never added.
- **Snippets** are made from the open table's own columns (First 100 rows, Row count, Total <number> by <text>, Top 5 by
  <number>), and the "Tables and columns" list shows the table as `self` with its columns (a click inserts `"Column"`).
- **Tidy** uppercases SELECT, FROM, JOIN, WHERE, GROUP BY, ORDER BY, LIMIT only outside 'text', "column names" and `--` notes,
  trims line ends and blank runs (`sql_run::tidy`).
- The query is kept in the table's SQL tab text when the editor closes, so nothing typed is lost.

## Choices
- **Title says "Polars Local SQL Editor"**, the prototype says DuckDB (the app does not use DuckDB; plan decision).
- **One table, `self`.** Polars SQL here sees the open table only. The prototype joins several tables
  (`alco_deposits d JOIN branch_master`); that needs the model's tables registered with the SQL context (not done).
- **No "Reconciled" in the result line.** The prototype always prints it; a query changes the columns and rows, so a
  control total match cannot be claimed. Not invented.
- **A snippet is inserted at the cursor**, the prototype replaces the whole text (it would throw away a query).
- **Tidy never changes text inside quotes or notes** (the prototype's regex does).
- **Numbers are never shown as 0.00 when they are not zero** (a value under 0.005 shows in full); NaN and inf are named; blank
  cells are missing values.
- The old right-panel **SQL tab is kept**, reached from Data ▸ View ▸ "SQL panel" (next to "Chart panel", the other old panel kept there; Ctrl+K "SQL editor"; Phase 6 U2 tests). The full-screen editor replaces its
  job, but removing it means rewriting about ten Phase 6 render tests: owner to decide.

## Not matched (tell the owner)
- No suggestions box in SQL (the prototype offers keywords and columns); Tab types a tab, the prototype inserts two spaces.
- Result table numbers are in the app's mono face, left aligned as the prototype; column widths come from the first 40 rows.
- Joins with other tables, and DuckDB-only syntax, do not run.
- Paste stays greyed (egui cannot read the clipboard from a button; use Ctrl+V).
