# v6 Q1: sending charts and pivots, Python chart buttons (22 Dec 2026)

Owner's findings on build 51093220321: Send to Dashboard / Report showed "Source tab removed"; no way to place a pivot from the
Dashboard; a Python chart's toolbar buttons were all greyed; the Python chart starter added up a rate column.

## What was wrong and what was chosen
- **"Source tab removed".** The Visuals and Pivots buttons named the tab by its file name (`chart::tab_key`, the key chart
  settings are stored under). The Dashboard and Report look tabs up by the project key (`t1`, `t2`, …), so they never found it,
  before or after saving. Both buttons now go through one function, `library::send_tab`, which names the tab by
  `model_ensure_key` (the key the project file keeps). Earlier V4 tests called `send_visual` with the right key, so they never
  ran the buttons' own code. The new test presses the buttons on the screen, then saves and reopens; it fails with
  "Source tab removed" when the old key is put back.
- **Pivot from the Dashboard.** The "+ Bar Chart Card" menu did list pivots, mixed in with charts, under a name that said "Bar
  Chart". Added "+ Pivot Table Card" under it, listing the pivots only; "+ Bar Chart Card" now lists the visuals only.
  **Not in the prototype**: the prototype has no pivot card; the button copies the look of the buttons beside it.
- **Python chart toolbar.** The whole right group was greyed for a Python chart. Now Pop out, Copy JSON, Send to Dashboard and
  Send to Report work as for any visual. Export ▾: PNG picture (new, Python charts only: writes the chart's last picture as the
  script drew it) and PowerPoint work; HTML, Excel and Chart book are greyed with "A Python chart is a picture: export it as a
  PNG picture or to PowerPoint." (those draw the chart from numbers, which a Python chart does not have). PNG of a drawn chart
  stays "not in the app yet". The drill, Sort and Top N buttons stay greyed: the script decides those.
- **Rate in the Python starter.** New engine rule `treat_as::script_value`: a written script totals a balance first, then
  another plain number (never an ID / key), and a rate only when there is nothing else, weighted by the balance column
  (`measures::rate_weight_column`) or, with no balance column, a plain average that its title says. A new snippet shows the
  balance-weighted average of the rate by group. "Total … by …" and "Top-5 share" are offered only for a column that adds up.

## Left for later
- The old pivot builder on "+ New Pivot", pivots shown as Data tabs, and the missing chart controls go to the next threads.
- No format change (stays 15).
