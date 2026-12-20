# v6 M3: Pivots page: decisions

Session M3 of the Pivotry v6 build plan. Both editions. Checked against `Pivotry-v6.html` (`renderPivotStudio`, `renderPivotInspector`,
`renderInlineWell`), measured with `getBoundingClientRect` in a Tailwind 3 build at 1536 × 864 (html 12.5 px). Pictures:
`pivotry/v6-shots/m3/` (prototype_*.png, app_microparquet_*.png, compare_*.png).

## What changed
- **The page** (`src/ui/v6/pivots.rs`, `pivots_inspector.rs`, sizes in `theme_pivots.rs`, each with the prototype's class): the 40 px
  toolbar, the card with the pivot's name and the matrix, the 32 px tab bar with "+ New Pivot", and the 305 px inspector (Author
  mode) with the fields and the four wells. The old list of pivots (S1) is deleted with its wording.
- **Compact and Tabular** are the engine's two layouts: Compact (Nested) is `PivotLayout::Nested`, Tabular (Side by side) is
  `PivotLayout::SideBySide`. The switch uses the existing `set_pivot_layout` (undo, log, no rebuild of the table).
- **Totals: On / Off** switches row and column totals together (the engine has two flags, the prototype one button).
- **Inspector**: R, C and V add a field with the pivot builder's own rules (`add_pivot_field`: Rows or Columns, never both; a rate
  field gets the balance-weighted average, the owner's rule; date parts keep their calendar). A change is written with
  `replace_step_in_active_tab`, the one change path, so undo and the step log agree. A change that would leave no Rows and Columns,
  or no Values, is refused in words. F opens the pivot dialog on that filter (the values are picked there). A Values or Filters chip
  opens the dialog too (aggregation, weight and filter values are not edited in the page).
- **Sort lists…** opens the existing custom sort lists (`CommandId::SortLists`); the order of a Rows field is picked in the pivot dialog.
- **Export ▾** lists the five existing exports (Excel, CSV, Parquet, PDF, PowerPoint); **Copy Table**, **Send to Dashboard**,
  **Send to Report** and **Promote to Chart** call the existing commands for the active pivot (`VisualRef::Pivot`, `ChartThis`).
- The page always shows a pivot: with another tab active it moves to the first pivot. Clicking a tab stays on Pivots (the old page
  jumped to Data).

## Not matched (told to the owner)
- **Outline layout, Totals at Top, Expand / Collapse All, Repeat Labels, Data Bars, Heatmap, Sparklines**: the engine has none of
  them, so the buttons are not drawn (a dead button would be worse). "Totals: On / Off" replaces "Totals: Bottom / Top".
- **The matrix** is the app's own grid (row numbers, its cell look and font sizes, hover and Show rows menu); the prototype's table
  (sticky first column, sparkline column, 29 px rows) is not redrawn. Selecting cells for live Sum / Avg is not built.
- **Drag and drop** from the field list to a well and between chips: egui in this app has no drag source for these; R C F V buttons
  do the same. Chips are not reordered.
- **Fields of linked tables** are not in the field list (the prototype lists every table); add them in the pivot dialog.
- The prototype's tab bar can rename and reorder nothing either; a long tab title is cut at 220 px with "…".
- The measure format settings (M2: format, decimals, scale) are not applied to pivot cells yet; values use the status bar's unit.
