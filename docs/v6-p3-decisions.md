# v6 P3: Python charts

The plan line: "Python charts: `pivotry.show(fig)` returns a picture at 2× plus the numbers. Python chart in Visuals, on dashboards and in reports; runs again on filter change; used in PDF and PowerPoint." The prototype has no Python chart, so the pieces below are new and use the pages' own sizes.

## Chosen
- **`pivotry.show(fig=None, data=None)`** (helper module, `src/python/runner.rs`): saves the matplotlib (or seaborn) figure as PNG at `dpi = fig.dpi × 2`, white background, tight box. The numbers are `data=` (a Polars or pandas table) or, without it, the figure's lines and bars read as Series / Category / Value. `show` in a Python step is refused ("use it in a Python chart"); a chart script that never calls it says "end it with pivotry.show(fig)". matplotlib runs with the Agg backend and keeps its font cache beside the runs (made once).
- **A Python chart is a visual** (a chart tab) whose `ChartSpec.python` holds the script, the Model tables it reads by name (G2 rules) and the **last picture**. **Format is now 15.** The other chart settings are not used. Everything that shows a chart tab shows it: Visuals card, dashboard Chart tiles, report chart blocks, chart-tab PDF, dashboard and report PDF (`charts::pdf` draws the picture, JPEG 92 on white), PowerPoint (the slide gets the picture), dashboard HTML (the picture). Excel, the data table and copy get the numbers.
- **Filters**: the chart's own filters and a dashboard's page filters (put on the chart's settings) leave the rows the script sees, so a filter change runs the script again (same script and rows reuse the last result, as in P2).
- **Python missing or blocked**: the chart shows its last saved picture with the footnote "Python not available, showing the last result". With no saved picture it shows the plain P1 message. A script that stops is an error (where it stopped), never the old picture.
- **Where it is started**: Visuals tab bar "+ Python Chart" (opens the Python editor on a chart made from the first table's columns), the Python editor's new "Save as Chart" (keeps the open table's script as a new chart), and a Python chart's inspector "Edit Python Script". In chart mode the editor shows Run Script and Save Chart; Run shows the picture over its numbers. Save Chart goes through `visual_edit` (Undo, step log). A script that calls `pivotry.show` runs as a chart in the plain editor too.
- **Written form**: `Visual.Add(..., python = {script = "...", tables = []})`. The last picture is never written (it is the project's copy of what Python drew); an Edit from the step text keeps the visual's picture.
- **Layout**: a picture keeps its shape in the room under the title. No automatic title over it (the picture has its own); a typed title or subtitle is written. No analytics, labels or unit notes on a Python chart; the Visuals toolbar's Sort/Top/drill are off for it.

## Not matched with the prototype (tell the owner)
- The prototype has **no Python chart**: "+ Python Chart" (tab bar), "Save as Chart" / "Save Chart" (Python editor), the "Chart (pivotry.show)" snippet, the picture in the editor's result pane, and the Python chart inspector (heading, table, Edit Python Script, script box) are new, built from the pages' own sizes (`VIS_PY_*`, `PY_CHART_FRAC`).
- Format and Analytics tabs are not shown for a Python chart (its look is in the script).
- The picture is drawn as a texture made to fit the screen's largest texture; in PDF it is JPEG (sharp at print size, not vector).

## For later sessions
- P4 packages dialog, P5 ask-before-running and Viewer behaviour (a Viewer opening a project with Python charts runs them today if Python is there), P6 help for `pivotry.show`.
- Plotly figures are not taken by `show` (needs kaleido, plan: add with the packages dialog).
- Many Python charts on one dashboard run one after another on the worker; there is no "working" mark per tile yet beyond the dashboard's own busy state.
