# v6 Q2: pivots built in the side panel, pivots off the Data page, rename

Owner's report (22 Dec): "+ New Pivot" opened the old pivot builder; a new pivot also showed as a Data page table and closing it
there deleted it; a visual (and a pivot) could not be renamed.

## What was chosen

- **"+ New Pivot" makes the pivot on the page** (the prototype's `addNewPivotTab`): a tab "Pivot N" (the first free number) from the
  active table, or the table the active pivot was made from, or the first table. Like the prototype it starts with one field in Rows
  and one in Values, so the page has a matrix at once: the label with the fewest values on screen (at least two, so never an ID
  column), and the first number that is not a rate (a count when there is none). The fields go in by the pivot rules, so a rate is
  still a balance-weighted average. Logged as "New pivot 'Pivot 1' from 'Deposits'" (not undoable, as closing a tab is not).
- **Every way into the old dialog comes here in the new shell**: the Pivots page button, Data ▸ Group By, Ctrl+K "Pivot table", the
  hint cards (all run `CommandId::Pivot`). The Classic layout (MicroParquet's "Switch to Classic layout", kept by the owner) still
  opens the dialog; its value list and time options are now shared code (`src/ui/pivot_value_ui.rs`), not a copy.
- **What only the dialog could do is now in the side panel, in the prototype's look**:
  - a Values chip opens **Value Settings** (`openPivotValuePopover`, 255 px): Calculation (every aggregation the field can have,
    and the time aggregations on a date-linked table), Weighted by (for a weighted average), the Time options, Show Values As, Scale
    Unit;
  - a Filters chip, or F, opens the **filter checklist** (`openPivotFilterPopover`, 248 px) with Select All and Clear;
  - a Rows or Columns chip opens its **order** (Natural, the sort lists, Tenor, the built-in orders, by a value high/low) and Move to
    Columns / Rows (the dialog's "Order" menu; the prototype has no box here);
  - an **Options** well under Filters: Row totals, Column totals, Subtotals, Blank line after each group (Compact layout);
  - **Date parts** under each date column (R C F), the **linked tables** of the Model as their own groups in the field list (the
    prototype's multi-table tree), and the **Measures** (V).
  - The dialog's preview is not moved: the page's matrix is the live result of every change.
- **A pivot is not a Data page table** in the new shell (`tab_visible_in`): it is listed, renamed and deleted on the Pivots page
  only. Visuals and Python charts were already kept off the Data page (they are chart tabs). The Classic layout is unchanged.
- **Every pivot tab has its ✕** (the prototype hides it when there is one pivot): with the Data page no longer listing pivots, the
  tab bar is the only place to delete one.
- **Rename**: double-click a pivot's tab, or right-click ▸ Rename (the menu also has Delete). The box is in the tab; Enter or a click
  elsewhere keeps the name, Esc the old one. It goes through `rename_tab` (undo, step log). Dashboard cards and report blocks name
  a pivot by its project key, so a renamed pivot is still found, also after saving and reopening (tested). The shared code is
  `src/ui/v6/page_tabs.rs` (`tab_menu`, `tab_rename_box`, `start_tab_rename`) for the Visuals tab bar to use next.
- **The data tab of a pivot** is found again by its source and steps (`pivot_origin_tab`), so the pivot's model links, date link,
  measures and "Treat as" are used while it is edited (also in the Classic dialog's Edit, which before saw only the pivot tab).
- **Promote to Chart** (broken: it ran "Chart this result", which wants a tool's result tab) now makes a visual "<pivot> Chart"
  from the table the pivot was made from: the first Rows field on the X axis, the first Columns field as the series, the pivot's
  values with their own aggregation (a rate stays a weighted average; two values make a Combo), then shows Visuals, as the
  prototype does. A pivot with chosen filter values, a date part or linked field on the axis, or a value a chart can't show
  (Count distinct, a formula) is refused with the reason, never charted with other numbers.
- **Double-click a cell for its rows** (broken): in the v6 grid the second press of a double-click also counted as a click and
  picked the column instead. Fixed in the grid (so the Data page too); from the Pivots page the rows open as a table and the Data
  page shows it.
- **No project format change** (still 15): nothing new is saved.

## Not matched to the prototype (tell the owner)

- **Decimals** in Value Settings are left out: the pivot engine has no per-value decimals (the number formats come from the tab).
- **Show Values As and Scale apply to the whole pivot** (the engine's settings), not per value as the prototype's box suggests; the
  box says so in one line. The prototype's "% of Grand Total" is there with "% of Row total" and "% of Column total".
- The prototype's Scale list (None, Auto, K, L, M, Cr) is the app's: As in View, Plain, Thousand, Lakh, Million, Crore, Billion.
- Drag and drop of fields and chips (prototype) is still not built; R C F V and the boxes do the same.
- The lists inside the boxes are egui's own drop-downs (the restyle of shared controls comes with the egui upgrade).
- The filter checklist gets a search box when it has more than 12 values (the prototype has none).
- The rename box is at least 120 px wide (the prototype has no rename).
