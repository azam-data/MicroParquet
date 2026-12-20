# v6 V4: Send to Dashboard / Report: decisions

Both editions. Checked against `Pivotry-v6.html` (`sendVisualToDashboard`, `sendVisualToReport`, `sendPivotToDashboard`,
`sendPivotToReport`, the KPI page's two buttons). The buttons themselves (look, wording, place) were built in V1, V3 and M3; V4 makes
every one of them behave like the prototype and run through one path.

## What changed
- **One send path** (`library.rs`, `send_visual`): a visual, a pivot or a saved extended chart is sent, the status line says so, and the page it
  went to opens with the new tile or block selected (the prototype calls `navigate('dashboard' | 'report')`). Visuals, Pivots and the
  extended studio ("Add to dashboard", "Add to report") all use it; each had its own copy.
- **One dashboard add** (`dashboard_add_kind`): the pivot, chart and extended-chart tiles share it. The undo step and the step-log line are written
  only when a tile was added. Before, a refused send (for example a saved chart with no table) left an empty "Add tile" undo step, and a
  refusal on a project with no dashboard left an empty dashboard behind. Viewer mode refuses before anything is touched.
- **KPIs**: Send to Report sends the selected card (the prototype says "selected KPI cards"), else all cards with a named measure, and still says
  which cards it left out. Send to Dashboard opens the Dashboard on the selected card and says so on the status line.
- Old code deleted: the second copy of the extended tile add in `app.rs` (app.rs is 26 lines shorter) and the per-screen send code.

## Not matched (told to the owner)
- **Toast**: the prototype shows a toast; the app writes the same words on the status line (egui has no toast in the design).
- **KPI cards made from a column** cannot go to the report: a report KPI strip reads named measures. The status line names the cards left out.
- **KPI Send to Dashboard** does not add anything: a card is already a dashboard item (V3). It opens the Dashboard on it.
- The prototype adds a plain "bar" tile for every visual; the app sends the real chart (same numbers as the Visuals page).
- Sending the same visual twice adds a second tile, as the prototype does.
