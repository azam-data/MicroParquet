# v6 D3: Column inspector and the Quick Analytics (data checks) drawer: decisions

Session D3 of the Pivotry v6 build plan. Checked against `Pivotry-v6.html` (`renderDataRightInspector`, `renderQuickAnalyticsDrawer`),
measured from a Tailwind 3 build at 1536 x 864. Pictures: `pivotry/v6-shots/d3/`.

## What changed
- **Column tab** (`src/ui/v6/column_inspector.rs`, replaces the old `render_column_tab` in `steps.rs`): "SELECTED COLUMN", the name (14 px
  semibold), the type badge (Int64, Float64, String, Date ... as the prototype says it), the "Treat this column as" card (numbers only),
  the Distinct and Nulls tiles ("0 (0%)" = count and share of the rows), the Numeric Profile card (Sum, Mean, Min, Max) and Quick Actions
  (Sort Ascending, Sort Descending, Remove Column). Sizes are `INSP_*` / `QA_*` in the theme, with the prototype's class in each comment.
- **Treat this column as** is the same choice as "Treat as" in Columns and types (D2): picking Plain, Balance or Rate % sets the column's
  summary (rate = weighted average, by the control column or the column picked in the list; never a sum) in one undoable step, and, for a
  single-file tab, stores the pick in the file's schema only when it differs from the name guess. Same limit as D2: pivots, KPIs and measures
  still guess "rate" from the name (M2/M3).
- **Remove Column** adds a "keep the other columns" step (undoable, in the step log). It refuses, in words, to remove the tab's control
  column (the prototype does the same for Balance) and the last column.
- **Quick Analytics drawer** (`src/ui/v6/quick_analytics.rs`, numbers in `src/quick_analytics.rs`): 460 px slide-over with the scrim;
  Esc, the cross or a click on the scrim closes it. New command "Open Quick Analytics drawer" (Ctrl+K and the View tab's lightning button, both
  editions; Pivotry's Quick Analytics menu lists it first). Three tiles (Nulls / Dupes, Skew, Outliers), the Data checks card, Top 5
  Contributors and the Benford first-digit check.
- **Numbers come from the engine, over the whole result of the tab** (worker job, never the rows on screen):
  - Nulls = empty cells in the whole table; Dupes = rows that repeat an earlier row exactly.
  - Skew = population skewness of the number column; Outliers = values above the mean plus two standard deviations (the prototype's
    definition, one side only).
  - Number column = the column selected in the grid, else the control column, else the first number column. A table with no number
    column says so in words; it never shows 0.
  - Top 5 = the biggest contributors, **added up per name** (the first text column that is not an ID), each as a share of the column's total.
    The prototype lists single rows; a bank's table has many rows per counterparty, so a single row would understate the concentration.
    Without a text column each row is its own contributor. Values show in the units chosen for the column (Crore etc.).
  - Benford = the first significant digit of every non-zero value (also for amounts below 1); the share is of those values; the marker is
    log10(1 + 1/d).
- The side panel is **290 px** wide (was 316), as the prototype. Its switch reads "Steps (n)" and shows only Steps and Column; SQL, Chart and
  Analytics join it while one of them is open (each is opened by its own button).
- Column statistics now also say how many values are distinct for dates (`ColumnStats::distinct`).

## Not matched, told to the owner
1. **The three data checks do not show a made-up result.** The prototype shows "96 / 100" and "2 issues" on the Data-quality scorecard and
   Dirty-data auditor buttons. Those checks need a rule set and a run, so here the buttons say "Run" and open the real tool (the drawer
   steps aside). The Month-on-month button shows the real number of open tabs. **The Dirty-data auditor is a banking tool: it is in
   MicroParquet only**, not in Pivotry.
2. **Numbers follow the Units setting** (Crore in the bank edition), where the prototype's Numeric Profile shows full plain numbers.
   Small test amounts therefore show as 0.00 Cr; change Units in the status bar to Plain to see them in full.
3. Kept from the old inspector, in the new card style, because they are real features the prototype does not list: the Distribution /
   Values per month charts (Log scale), the most frequent texts, the parse-failure line, Filter this column, Split date, Number format,
   Column type and the Summary row choice (Count, Distinct, Max ...).
4. **No letter spacing** on the uppercase small headings (egui has none). Radio buttons and the weight list are drawn to look like the
   prototype's native ones, not pixel copies. The segmented switch's text is a little larger than the prototype's 11 px.
5. The side panel keeps its "hide the panel" arrow row above the switch, and the SQL / Chart / Analytics tabs as described above.
6. The drawer's shadow is drawn as stacked tints (egui has no one-sided blur); the prototype's backdrop blur is not possible.
