# v6 G3c: Dashboard and Report as written steps

## What was built
- **Dashboard** (`steps_lang/dashboard_cmds.rs`): `Dashboard.Settings(title, default_kpi_unit)`; `Dashboard.AddTemplate/EditTemplate/DeleteTemplate`
  (the design library: name and hash); `Dashboard.AddPage/EditPage/DeletePage` (layout, filters, background, slots, saved views, grid
  settings, each under its saved name); `Dashboard.AddCard/EditCard/DeleteCard` for chart, pivot, text, table-chart and extended cards, with
  `span` (columns and height), `rect`, `unit`, `slot` and `immune`. The pages, cards and designs reuse G3b's `record_page` machinery
  (`write_state`, `diff`, `apply`; `apply(before, diff(before, after)) == after`).
- **Report** (`steps_lang/report_cmds.rs`): `Report.Settings(title, paper, orientation, data_tab, footer, hide_as_of, hide_page_numbers,
  watermark, frozen)` and `Report.AddBlock/EditBlock/DeleteBlock`, blocks by place (1 = first). A block is its `kind` and `content`
  (the saved settings of that kind) plus width, beside, height_mm, same_height and unit.
- **`build`** in both modules makes the saved `Dashboard` / `ReportDesign` match a state; the editor and the tests call the same function,
  so what is written, read, checked and saved cannot drift apart. Editor wiring: `ui/v6/step_editor_dash.rs` (checks, apply, one undoable
  change each through the change path: `settle_dashboard_edit` and the report's snapshot).
- **Apply order**: Pivots, Visuals, Dashboard, KPIs, Report. A KPI card can be put on a page made by the same text.
- Guide entries are built from the saved defaults, as in G3b; a test pins every default. The step guide and the Add-line helper list the new commands.
- **No format change** (stays 13): nothing new is saved; the commands are the editor's view of what was already saved.

## Choices
- **Names.** A page is named by its title (unique). A card is named by its own title (`title_override`); a card without one is called what
  it shows: a chart or pivot card, its tab's name; the others "Text 1", "Chart 1", "Extended chart 1" (counted over the dashboard). A card
  whose title equals that name has no title saved. Two cards with one name cannot be written (the page says so).
- **Tabs are named by their tab name** (chart, pivot and table tabs), never by project key; a card on a tab that is not open is refused.
- **Not commands, kept as they are**: KPI cards (the KPIs page's), pictures on the dashboard, the report's logo, the design pictures
  (only the library names and hashes are written), what a reader picked on a page (`state`), block and card ids.
- **A page with KPI cards or a picture cannot be deleted by a line**: delete the cards first (a page's `Dashboard.DeletePage` would
  otherwise drop them silently).
- **Cards fill their old places in the page's list**: KPI cards and pictures keep their places; new cards go at the end.
- **A Report block keeps its id** while it keeps its place and kind; the report is laid out again (`settle`) after Apply.
- A report with nothing set is blank and writes nothing; a dashboard writes a `Dashboard.Settings` line, which stands for "has a dashboard".
- Deleting every line of a page does not delete the dashboard or blank the report's settings; it removes the pages, cards and blocks.

## Not done / gaps (tell the owner)
- **G3b leftovers not fixed**: a renamed pivot or visual still replays as delete + new, and pivot and visual order is still not applied
  (both need the tabs to be moved or renamed in place; not cheap).
- A card cannot point at a chart or pivot made by the same text: Apply the Pivot or Visual lines first (the check names the tab).
- The prototype has no Dashboard or Report commands to match; the names above are the app's own.
- The "Sources / next month" page can now replay every page from the step log (Data, Model, Measures, Pivots, Visuals, KPIs, Dashboard, Report).
