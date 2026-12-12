# R20: fixes from the owner's app check of 10 Dec 2026 (decisions)

Six points the owner found while checking Pivotry on the office laptop (1366 × 768 at 125%). Both editions get the shared fixes;
nothing banking-only changed.

## 1. The window opens maximised
- `with_maximized(true)` on the main window. `WINDOW_SIZE` stays the size the window takes when it is restored.
- Maximised, not full screen: the title bar and the Windows taskbar stay, so the app can still be moved, snapped and closed as
  usual. Both editions.

## 2. PDF table editor: the rows, like the columns
- The page picture now shows the rows the app read: a thin line between rows and a number beside each (the table under the
  page has a matching "#" column). Rows left out have a red band.
- New tool "Rows" beside "Draw the box" and "Lines and edges": a click on the line between two rows joins them; a click
  between two printed lines read as one row splits it there; a right-click leaves a row out (a note, a repeated heading) or
  puts it back. A change made again on the same line takes the first back (a split undoes a join, and the reverse).
- "Lines this close are one row" (0.5 to 12 pt) sets the recipe's row gap for the whole table, for when many rows were read
  together or apart.
- The changes are listed under "Row changes" with a cross to take each back. Drawing the box again or "Suggest again" clears
  them (as it clears the column lines).
- Saved with the recipe (`BoxTable::row_edits`, `#[serde(default)]`, so older recipes load). Each change names its printed
  line by its place on the page (it moves with the box on a later issue) and the line's words that do not change between
  issues. On a later issue a line that is gone, or reads differently, refuses the table ("Layout changed …"): a row is never
  joined or dropped silently.

## 3. Type to search in column lists
- Every list of columns gets a search box at its top once it has 6 or more columns (`PICK_SEARCH_MIN`): the shelves' "+ Add"
  menus, the chart studio (category, series, value, weight, small multiples, extra measures, drill levels, bubble size), the
  chart filters, the filter dialog, the old pivot dialog, the pivot builder's weight, the dashboard filter field and quick KPI
  column, the balance-date picker, and the tool dialogs that pick columns (all of `col_combo` and the others listed in the PR).
  The pivot builder's field list already had a search.
- The box has the focus when the list opens, so the user types at once; the search is cleared each time it opens; case does
  not matter. "(none)" is hidden while searching. Lookup columns and date parts under a list are not filtered (they are short).
- egui 0.29's combo box closes on any click inside it, so a box in it could not be clicked. `colpick::SearchCombo` is drawn and
  sized like egui's combo box but stays open while the box is clicked or typed in, and closes on a choice or a click outside.

## 4. A pivot built from the shelves stays in Visuals; "+" gives a new shelf view
- "Build Pivot from Shelves" opens the builder with a tick box in its footer: "Also add to Data as a data source", off by
  default. Off: the pivot tab is listed in Visuals only (Data does not list it). On: it is listed in Data too, as before.
- Kept per project (`Project::visual_only_tabs`, by tab key; not written when empty, so older projects are unchanged and older
  apps show the tabs in Data too). In the Saved visuals list, Open keeps such a pivot in Visuals, and "Send to ▸ Data (as a data
  source)" makes it a data source later.
- Pivots made from Data's own Pivot button are unchanged (listed in Data and Visuals).
- The cause of "+ does not make a shelf view again": once Visuals listed any chart or pivot, the shelf view on the data tab
  handed the page to the last of them every frame. The shelf view now keeps its data tab (a view with nothing in it yet still
  shows its hint cards), and Visuals' "+" menu has "New view from the shelves" first: it goes to the data tab the visual comes
  from (a chart's source tab, a pivot's own table, else the last data tab) with empty shelves. Undo puts the shelves back.

## 5. Room for the chart in Visuals
- Saved visuals start folded (owner's choice); the heading opens the list and egui keeps it open or shut from then on.
- The line "Add a field to Rows or Columns…" is shown only on the shelf view, not above a chart or pivot tab.
- The Visuals page scrolls. The tab's own chart or pivot always gets at least `VISUALS_MIN_CONTENT_H` (300 pt), however much
  the shelves, their chart and the list above take. "More charts and maps" is drawn straight onto the page (it had its own
  scroll area).

## 6. Many categories on a short chart
- Cause: the category names are angled, and on the short Visuals panel they left no room for the plot, so the chart said it
  was too small; the dashboard tile was taller, so it drew.
- Now, only when the plot would be shorter than `MIN_PLOT_PX` (60 pt), the angled names are shortened with "…" so they take at
  most 40% of the chart's height. Every bar is still drawn, the tooltip keeps the full name, and the chart says "Labels don't
  fit; try horizontal bars" with the one-click switch. This changes the Phase 7 rule "a label is never cut" for this one case
  (horizontal bars already cut as a last resort); a chart with room writes every name in full, as before.

## Checks
- Engine: `tests/r20_pdf_rows.rs` (join, split, leave out, saved and read back, follows the box 40 pt lower, refuses a changed
  line, an R16 recipe without row changes loads), `tests/r20_chart_labels.rs` (31 long names at 230–300 pt draw every bar).
- Screens: `src/ui/r20_tests.rs` at 1366 × 768 at 125% (the shelves' search narrows and adds; the combo stays open while typing;
  a shelf pivot is in Visuals only unless ticked; "+" gives empty shelves on the data tab; Saved visuals folded and a chart tab
  draws; the PDF editor joins, splits, leaves out and puts back).
