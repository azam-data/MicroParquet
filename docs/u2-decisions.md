# U2: more room for charts and the pivot preview (decisions)

Scope: section 4 of the remaining-work list (Visuals shelves in one row; Data side panel folded by default), plus the owner's
addition of 9 Dec 2026: overhaul the pivot builder so the preview gets as much room as possible on the laptop (1536 × 864 at
125%). Both editions.

## Visuals shelves
- Rows, Columns, Values and Filters sit side by side in one card (four equal columns). Each column has its name and "+ Add" on
  the first line and its fields, wrapped, under it. An empty shelf says "No fields" (the "+ Add" is beside the name).
- With one field on Rows and Values the card is about 75 pt tall (four stacked rows before), so the chart or table under it
  moves up by roughly 130–150 pt on the laptop. The shelf chart keeps its 320 pt height; the room goes to what is under it.

## Data side panel
- A new app starts with the side panel folded (`show_steps_sidebar` false). The arrow that shows it keeps a 24 pt strip of its
  own, so it never covers the pager or the grid's last column (before, the arrow floated over the page).
- It opens on its own when a step is added in place (on the Steps tab) or a column heading is clicked (on Column). A panel that is
  already open keeps its tab, so running a query from the SQL tab stays on SQL.
- The Classic layout (MicroParquet only) keeps the panel open, as before: switching to Classic opens it.
- Hiding the panel is not saved between runs (it never was): every start is folded.

## Pivot builder
- Opens as wide as the window allows (up to 1,600 pt; `DIALOG_W_PIVOT_BUILDER_OPEN`). The base width other dialogs are sized
  from is unchanged.
- The four areas sit in one row when each plain area gets at least 170 pt; Values is 1.5 times as wide (its chips carry the
  aggregation box). Narrower (e.g. 800 × 560) they stay two by two.
- The area boxes are tighter (8 pt above and below, 8 pt between lines). The empty Filters hint wraps instead of being cut.
- The options carry their own names in the box ("Show values as: No calculation", "Scale: As in View", "Sort rows: Natural
  order"), so totals and the three boxes fit one row on the laptop (two rows before).
- New "Bigger preview" button in the title row (left of Pop out, which stays at the right edge): folds the field list, the areas
  and the options; the preview takes the dialog's whole middle. "Show fields" brings them back. Kept while the app runs, not saved.
  The preview asks for as many rows as fit, so a folded preview lists more rows.
- Tried and dropped: options under the field list (left column). It gave the preview the most height but cut the field list to
  about four rows, which is worse with a real 30-column file or a linked table.
- On the laptop, with one Rows and one Values field, the preview is about 180 pt tall with the fields shown and about 330 pt with
  "Bigger preview". On 800 × 560 the areas stay two by two and the middle scrolls; "Bigger preview" is the way to a full preview there.

## Tests and pictures
- `src/ui/u2_tests.rs` checks all three at 1536 × 864 at 125% and 800 × 560. `U2_WRITE_SHOTS=1` writes light and dark pictures to
  `docs/design/shots/u2/<edition>/`.
- Test changes: the pivot layout check now allows the areas in one row (toggles follow every area); the filter-checklist test picks
  the checklist's own "Conventional" (the preview's heading can now sit under it); the saved-width test opens the folded panel; the
  Classic test rig opens the panel as Classic does.
