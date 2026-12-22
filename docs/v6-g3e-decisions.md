# v6 G3e: pivot and visual renames and order from the step text

## What was built
- **Rename in place.** A pivot or visual whose name changes in the step text keeps its tab: the tab is renamed through the S1
  tab rename (`rename_tab`, one undoable change of that tab, logged "Rename tab from '…'"), so its undo history and its project
  key (which Dashboard cards and Report blocks hold) stay. Settings that changed too are then applied to the same tab.
- **What counts as a rename** (`record_page::renames`, `record_page::pair_renames`):
  - an `Edit` line with `new_name` (a chain A→B→C is one rename A→C; renamed back or deleted is none), even when settings change;
  - or a name that is gone while exactly one new item has the same table and every setting the same (the name edited in its
    `Add` line). Two equal new items, or changed settings without an `Edit` line, stay delete + new, since which tab is meant
    can't be told.
- **Order.** The order of the `Pivot.Add` / `Visual.Add` lines is applied to the tabs: the pivot tabs (and the visual tabs) swap
  among the places they already hold in the tab strip, so data tables don't move and the Pivots and Visuals lists follow. When the
  text makes new pivots or visuals, the order waits until their tabs are open (the G3d second pass, `LatePages`). Every stored
  tab place (open tab, join pickers, reconcile pickers in MicroParquet) follows its tab. Logged as "Order the pivots: '…', '…'".
- No format change (stays 13). No command changed, so `docs/v6-step-guide.md` is unchanged.

## Choices
- **A reorder is not undoable.** Tab order is not part of any undoable change (like opening or closing a tab, S1), so it is only
  written to the step log. Making it undoable needs tab order in the undo snapshot; not done here.
- **The step log's own lines** (`record_page::diff`, written when a page changes) still write a rename as Delete + Add; the
  editor replays page state, not these lines, so replay is not harmed.
- KPI cards' order is still not applied (a card goes where the dashboard puts a new card).

## Prototype
- No screen changed, so nothing to match against the prototype.
