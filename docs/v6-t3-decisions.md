# v6 T3: the missing pivot tools

Outline, total at top or bottom, Expand / Collapse, Repeat Labels, Data Bars, Heatmap, Sparklines, and Show Values As, Scale
Unit and Decimals for each value. Project format 19.

## What was chosen
- **One drawing for all three layouts** (`ui/nested_grid.rs`, numbers from `pivot_view`). A Tabular pivot with one Rows field
  and nothing switched on stays the flat grid, as before.
- **Outline** gives each Rows field its own column, the group on a line above its rows. The prototype draws Outline the same as
  Compact, which would have been a button that does nothing.
- **Totals: Top / Bottom** replaces "Totals: On / Off", as the prototype. Row totals and Column totals stay under Options.
- **New pivots** start as the prototype's: Outline, data bars on, labels once.
- **Sparklines** run across the first Columns field, else a date or text field with 2 to 24 values; "Sparkline across" under
  Options changes it. The prototype's is fixed to its own maturity buckets.
- **Folded groups** are saved with the pivot. Excel and PDF files and dashboard cards list every group open.
- **Data bars and heatmap** colour the first value, measured against the largest top-level line (with Columns fields, against
  the largest of its cells).
- **A sum added a second time** comes in as % of grand total, as the prototype's third value shows.
- **Exports and cards:** bars, heatmap, sparklines and Repeat Labels are screen only. A Tabular file is the flat table, with
  the total at the bottom.

## Not matched
- Dashboard and report cards draw an Outline pivot indented in one column, like Compact.
- No click-to-select Sum / Avg of pivot cells (the prototype's second hint).
- Scale and Decimals lists keep the app's choices (Lakh, Billion, "As in View"), not the prototype's K, L, M, Cr box.
