# Visuals

## 1. What it does

Visuals Studio (on the rail) holds the project's charts. Each visual is made from one of your tables and is worked out from every row, not only the rows on screen.

## 2. When to use it

For any chart you want to keep, put on a dashboard, report or slide, or export.

## 3. How to use it

1. Open a table. Go to **Visuals Studio** and press **+ New Visual**.
2. In the panel on the right, tab **Build**: pick the chart (column, bar, line, area, donut and so on). **More charts…** opens the [design gallery](design-gallery.md): ready-made designs, whole pages, every other chart and the recipes.
3. Drag fields to **X-Axis / Drill Hierarchy**, **Left Y-Axis**, **Right Y-Axis** (combo line) and **Target**.
4. Tab **Format**: titles, colours, labels and legend. **Colour Palette** offers App colours (the usual ones) or Colourful, eight bright ones, for this chart only. **Line Shape** (straight, smooth, stepped), **Dots on the line**, **Rounded bar ends** and **Shape** (donut, pie, half donut) appear for the charts that have them. Tab **Analytics**: average, target and trend lines, limit lines, forecast and notes.
5. Above the chart: drill buttons, Sort, Top N, Show Data Table, **Pop out**, **Export**, **Copy JSON**, **Send to Dashboard** and **Send to Report**.
6. **Export** writes HTML, Excel with a native chart, PowerPoint, PNG, or a chart book (all charts in one HTML file).
7. The panel takes too much room? Drag its left edge. A double-click on the edge brings back the normal width. The width is kept on this computer.

## 4. Example

Put Branch on the X axis and Balance on the Left Y axis: one bar for each branch with its total balance.

## 5. What it refuses and why

- A rate is never added up. It is weighted by the balance.
- If the table of a visual is closed, the chart says so and offers **Reopen** for a file of the open project.
- A smooth line passes through every point and never goes above or below its two neighbours. Excel and PowerPoint draw their own curve, which can go slightly past a point.
- Excel and PowerPoint cannot draw every shape: rounded bars become square and a half donut a whole one. Excel also has no stepped line or smooth area. The numbers are the same.
- In Viewer mode charts cannot be changed.

## 6. Python export

See [Python editor](python-editor.md) for Python charts.

## 7. Saved in

The project file.

## 8. Related tools

[Design gallery](design-gallery.md) · [Eleven more charts](more-charts.md) · [Chart recipes](chart-recipes.md) · [Drill-down](drill-down.md) · [Dashboards](dashboards.md) · [Slides](slides.md)
