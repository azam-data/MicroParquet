# Classic layout removed

Asked for by the owner on 22 and 26 Dec 2026. MicroParquet had a switch ("Switch to Classic layout") back to the menu bar and tab strip from
before v6. It is gone, with its code. Both apps now have one layout. The prototype's Settings lists "Classic layout"; the owner's choice wins.

The project file format is unchanged. Settings files of older versions still open: the layout switch was never saved, and the list of hidden
toolbar buttons is passed over.

## What could only be reached from Classic, and where it is now
| Was | Now |
|---|---|
| "Reopen" on a chart whose table was closed | Visuals page, under the message on the chart. Only for a file tab of an open project, not in Viewer mode |
| Duplicate view, Re-run with changes and Save run on a pivot's tab | Right-click the pivot's tab on the Pivots page (nickname is there too) |
| "Edit chart", "Update chart tab" | The panel on the right of the Visuals page |
| Which toolbar buttons show (Settings) | Removed: the ribbon always shows all of its buttons |

## Found and fixed on the way
- "Open source" on a dashboard's pivot opened a chart on the Visuals page. It opens the pivot on the Pivots page.
- Re-running a saved pivot from the Pivots page filled the dialog from the pivot itself, not from its table. The dialog now opens over the Data
  page, on the run's table.
- A chart with a filter of its own, or drilled two levels down, did not say on the Visuals page which rows it left out. Its subtitle now says so
  ("Filtered: Branch = Dhaka, Month = Jan").
- A pivot made from the Data page opens on the Pivots page.

## The 4 old builders
All still work. They were restyled after this (`docs/v6-old-builders-decisions.md`).
| Window | Opens from |
|---|---|
| Chart window | The chart gallery, and Data > View > Chart panel |
| Pivot builder | Re-run with changes on a saved pivot |
| Pivot & WAVG Builder | Editing an old step of that kind |
| Mathematical Calculated Column | Editing an old step of that kind |

## Not done
- The guide (`docs/guide`, about 80 pages) was written for the old menus. The lines about them in README, pivot and chart are corrected;
  the rest needs a session of its own.

## Tests
Tests of the old menu bar, tab strip and buttons were deleted with them. The rest were moved to the new layout. New: the pivot tab's menu
(`v6_q2_tests.rs`), Reopen on the Visuals page (`render_tests_p8.rs`), an older settings file (`v6_s1_tests.rs`).

Seen failing before its fix, passing after: Reopen keeps the visual on screen, re-run from the Pivots page, "Open source" on a dashboard's pivot.
