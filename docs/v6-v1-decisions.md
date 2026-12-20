# v6 V1: Visuals page: decisions

Session V1 of the Pivotry v6 build plan. Both editions. Checked against `Pivotry-v6.html` (`renderVisualsWorkspace`,
`renderVisualsInspector`, the Build / Format / Analytics tabs), measured with `getBoundingClientRect` in a Tailwind 3 build at
1536 × 864 (html 12.5 px). Pictures: `pivotry/v6-shots/v1/` (prototype_*.png, app_microparquet_*.png, compare_*.png).

## What changed
- **The page** (`src/ui/v6/visuals.rs`, `visuals_inspector.rs`, `visuals_more.rs`, sizes in `src/ui/theme_visuals.rs` with the
  prototype's class names): the 40 px toolbar (drill group, Level, Sort, Top N, Show Data Table; Pop out, Export ▾, Copy JSON,
  Send to Dashboard, Send to Report), the card with the visual's title, its one-line description and the chart, the data table
  drawer, the tab bar ("+ New Visual") and the 308 px inspector (Author mode). A visual is a chart tab linked to its data table, so
  every number is worked out by the engine from every row (`chart_tab_job`), never by screen code.
- **The engine part** is `src/charts/visual.rs`: the eight types of the prototype's grid, the X hierarchy (drill levels), the Left
  and Right Y values, aggregation choices, sort direction, Top N, the average line, the trend and the callout. Unit tests are in
  the same file.
- **Combo** is two linked panels, bars for the Left Y and a line for the Right Y, on one category axis. The app has no second
  value axis by rule (phase 7 spec), so the prototype's right-hand axis is the second panel's own axis.
- **Rates**: a rate field (by name or by "Treat as", D2) put on a Y axis is a balance-weighted average with the balance column
  the app picks for that table (`measures::rate_weight_column`). A rate with no balance column is refused in words. Owner rule.
- **Analytics**: Reference line Average (the plain mean of the shown bars, "Other" left out) or Target (a number typed in);
  Trend (least-squares straight line through the first series, dashed, labelled "Trend"); Forecast (the existing ARIMA forecast,
  periods ahead typed in); Point callout (on the largest bar, text typed in). They are saved in the chart (`ChartSpec`
  `average_line`, `trend`, `sort_ascending`), so the format is **version 8** (fixtures regenerated; CLAUDE.md updated).
- **One change path**: every edit goes through `visual_edit` → `MicroParquetApp::apply` with a `Shell6UndoSnapshot.visuals`
  copy of the charts, so Undo / Redo on the Visuals page and the step log agree. Viewer mode changes nothing.
- **Right-click menu** on a bar: the bar's name as a heading, then Drill down, Show rows and the rest of the existing chart menu.
  A left click does not drill until "↓" in the toolbar is switched on, as in the prototype.
- **Pop out** opens the visual in its own window (`visual_popout`); closing it brings it back.
- **More charts…** opens the existing chart gallery; a card picked there becomes this visual's type. "More charts and maps"
  (the extended studio) opens over the visual with "← Back to the visual"; its charts can now be added to the report from there
  ("Add to Report"), which the deleted library did before.
- **Deleted** (replaced by this page): the R4 shelves bar and its chart (`render_visuals_shelf_bar_interactive`,
  `render_shelf_chart`, the shelf chart job, the shelf filter popup, the shelf state and its undo fields), the shelf engine
  (`shell6::ShelfField`, `shelf_*`, `tests/r4_shelves.rs`), the R14/R20 library on the Visuals page (`library_items`,
  `render_visuals_library`, `open_visual`, the chip filter), "Build Pivot from Shelves" and its "Also add to Data" choice, the
  old `render_visuals_page`, the tab strip and toolbar row above Visuals, and the tests that only checked those.
  The Visuals toolbar commands that had no other home moved: "Chart this result" and "Open saved chart" (and in MicroParquet
  "Analytics panel") to the Data ribbon's View tab; "Dashboard…" is the rail's Dashboard.

## Not matched (told to the owner)
- **Combo's right axis**: two linked panels instead of one chart with two value axes (app rule: no dual axis).
- **Treemap** (only in the HTML export) and **Bullet** (not in the app) are drawn dimmed with the reason.
- **⇊ Next level** and **⑂ Expand all** in the drill group are drawn dimmed: the engine drills one bar at a time.
- **Style preset** ("Executive Clean" chip and the Format tab's preset list) is not built.
- **Trend** is a straight least-squares line, not a moving average; it is drawn on screen, in the PDF and in pictures, not in the
  HTML or Excel exports.
- **Average line** is the app's reference line (thin, solid, grey label "Average: …"), not the prototype's dashed teal line.
- **Bar colours**: a one-series chart is one colour (pick colours per bar in Format); the prototype colours each bar.
- **Chart text**: data labels and axes use the app's number format and chart text sizes (for example "6,891.00" with the unit in
  the description), not "583.0M" on each label.
- **Forecast bands** are always 80% and 95% (95%-only is not offered); the model is ARIMA only.
- **PNG export** is not in the app (shown dimmed in Export ▾).
- **Field list**: the visual's own table only (no linked tables), click a field's X / Y1 / Y2, no drag and drop.
- **Selects** are egui pop-up lists, not the native browser select. Emoji icons are Phosphor icons; "＋" is "+".
- **"All Items"** shows the engine's 30 largest categories and "Other" (the prototype shows all).
- **Data table drawer** is the app's table, not the prototype's plain HTML table.
- The old **toolbar-row code** (`render_panel_toolbar`) stays but no page shows a toolbar row now; remove it in a clean-up session.
