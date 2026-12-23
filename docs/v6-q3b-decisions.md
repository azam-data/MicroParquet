# v6 Q3b: buttons that were there but broken

Owner's report (22 Dec): the ▾ beside a Data column name "shows far less than the prototype". The controls audit of 22 Dec
(pivotry/audit/prototype-controls-check.html) added the other broken and partial rows. PRs 127 to 130 had already fixed: Promote
to Chart, double-click a pivot cell (Q2); + New Visual's table, Export ▸ HTML, the Highlight list, charts and Units, the wrapped
select lists (Q3). This session fixed the rest that are bugs, not unbuilt tools.

## What was chosen

- **Text → number never blanks a value** (`src/to_number.rs`, moved out of `engine.rs`): a value that is not a number under the
  number-column rules stops the step with the column, the value and its row ("column 'Branch' has 'Gulshan' in row 1, which is
  not a number, so no value was turned blank. Undo this step…"). Blank, NA, N/A and NULL stay blank, as in Columns and types.
  The step stays in the list with its error (like any failing step) so Ctrl+Z takes it away. The Python code made from the step
  raises the same way (`_mp_to_number`).
- **The Data heading menu is the prototype's** (`openColContextMenu`, `src/ui/v6/column_menu.rs`): 198 px card at the ▾ (or at
  the pointer on a right-click), the column's name, Filter Column…, Sort Ascending ▲, Sort Descending ▼, Change Type ▸, Fill
  Down, Unpivot Other Columns, a line, Remove Column in red. The frame, title and lines use popMenu's values already in the theme;
  the width, the screen-edge margin and the red are new theme values (`COL_MENU_*`).
  - Change Type ▸ opens a list at its right: "Number (read the text as numbers)" (the Set to Number step on this column) and
    "Columns and types…" (the file's types dialog). The prototype's line runs "detect types", which the app does not have yet.
  - Fill Down and Unpivot Other Columns are dimmed with "Not in the app yet…" (they come with the Data tools session).
  - The app's extras are kept under a second line (owner, 22 Dec): Add as next sort level (lowest / highest first), Remove sort,
    Copy, Copy as shown, Copy raw. The summary choices stay on the summary cell ("Count · 4 ▾"), unchanged.
  - The old menu was egui's `popup_below_widget` sized to the small ▾, which panicked debug builds (negative width). The new
    menu is its own area, so that cannot happen.
- **A dimmed ribbon button says why when pressed** (status line), not only on hover. That covers Trim & Clean, UPPERCASE,
  Text → number and Check total with no column picked ("pick a column") and every other dimmed ribbon item.
- **Formula measures that name their table** (`SUM(alco_deposits[Balance])`, as the prototype writes them) read that table's own
  column (`formula_measures::with_own_table_columns`). A name is the table's own when it is its title, its title without a file
  extension, or its project key (case ignored). An unknown name is still refused; another table's name is still a linked lookup.
  The worker learns the titles the same way it learns the model (`table_titles_scope`, taken by each job).
- **Where a formula measure is worked out** (`src/ui/v6/measures_home.rs`, replaces `measure_tab_for` in `app.rs`): the table the
  formula names; else (R11) the table linked to the lookups it names; else the open table, or the table a visual, pivot or chart
  on screen is drawn from, when it has the columns; else the one open table that has them. Any table other than the open one is
  said in a note. Before, a measure on a visual tab said "Column 'Balance' not found".
- **KPI cards of formula measures**: a card whose Measure is a formula measure is worked out as the measure on every row of its
  table (`kpi_formula_spec`, the same spec as Measures ▸ Send to ▸ KPI card), keeping the card's own title, format and target.
  Used by the Dashboard's resolve, which the KPIs page cards also go through. The report picks the table its measures name for
  "Measures worked out on" (automatic), so the KPI strip and as-of line are not empty.
- **Chart this result** on a plain table (new shell): makes a new visual of it (as + New Visual). On a tool's result tab it still
  charts by template.
- **Send to report** (new shell): the tab goes to the Report page as a block (a table as a Live Table, a pivot as its table, a
  visual as its chart) and the Report page opens. It used to open the Visuals page with "already in the Report view".
- **Pivots ▸ Copy Table** copies in place; it used to take the window to the Data page (the command's home view).
- **Status bar "Model: 1 link" and the as-of date** open the Model page (they set the old view only, which the new shell
  does not show).
- **Column panel, Rate % weighted by**: with no control column, the balance-like column is offered (the prototype shows Balance).

## Not changed (not bugs, or other sessions)

- Rate columns not named "Rate" shown as money (Cost_Of_Funds): needs a rule for spotting rates, a design choice; left for the
  owner. Treat as ▸ Rate % fixes it per column.
- Dashboard pivot card cut off (no scroll): left for the restyle of dashboard cards.
- Heading ▾ on the Pivots grid: the pivot grid has its own menu; the prototype's pivot menu differs, left for the Pivots tools.
- Everything greyed or missing in the audit (Fill Down, Unpivot, Detect Types, …): the Data tools session.

## Not matched to the prototype (egui)

- The card's shadow is the app's popMenu shadow (egui's single blurred shadow), not CSS `--shadow-lg`'s two layers.
- The ▸ and ▲ ▼ are text glyphs of the app's fonts.
