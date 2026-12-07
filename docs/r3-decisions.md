# R3 decisions: real chart tiles

## What changed
- **Explore's charts are charts.** The trend, top-N bar, mix (donut) and distribution (histogram) tiles were text boxes. They are now `DashItemKind::TableChart`: a chart's settings (`ChartSpec`) and the project key of the data tab it reads. The dashboard works it out with the same engine path as a chart tab (`compute_item` → `charts::calc::compute`), over the tab's source after its steps, with total rows left out and the page's filters added. No chart tab is needed, and nothing reads `cached_slice`.
- **"Add to dashboard" adds the chart.** It used to add a text box at a fixed place (20, 20) on page 1, so a second chart covered the first. It now adds `DashItemKind::Extended`, a copy of the saved chart, on the dashboard's *current* page, through the same `dash_add_item` the dashboard's own Add menu uses: on a grid page it is the next cell, on a free page the first free spot. Ids are fresh across the whole dashboard (not only the page).
- **A saved extended chart keeps its table.** `SavedExtendedChart.tab` (`#[serde(default)]`) is the project key of the tab it reads; projects saved before R3 load with it empty. When "Add to dashboard" is pressed the chart also keeps the columns the preview drew, so the tile shows the same chart.
- **Extended forms on a tile and in the PDF.** `charts::extended` (library) now holds `extract_pairs` (moved from the studio, same code), `compute_extended` and `extended_layout`. The tile and the dashboard PDF draw the same Wave A/B layout as the studio. The PDF draws it as vectors (`draw_layout`).

## Choices
- **Trend.** One line of the total, no series (with a series, branches past the series limit fold into "Other"). The points are each date when there are at most 36 dates, else each month (at most 120), else each year, in calendar order. A trend over a column that is text, or that has one date, is left out, and the banner says why ("'Process Date' has 1 date, so there is no trend to draw."). Every left-out tile now says why on the banner; before R3 these notes were kept but never shown.
- **Top-N bar.** Largest first, horizontal, 10 bars and "Other", so the bars add up to the table total.
- **Mix.** A donut of at most 8 parts and "Other".
- **Distribution.** The app's histogram (its own bin count), over every row with a value.
- **Units.** A table chart takes its money unit from the column's format, as a chart tab does. Pivotry's plain units are R5.
- **Extended forms on a dashboard: 5 of 13.** Combo, Funnel, Radar, Pareto and Slope are drawn from real columns. The studio draws the other 8 with numbers it makes up (Gauge and Bullet targets at 75% of the largest value, Small Multiples' "Q1 to Q4" as 70/85/95/100% of the value, Sunburst's 65/35 split, Calendar's 2026 dates, Candlestick's open/high/low/close, Gantt's days; Choropleth needs a map pack the dashboard does not keep). On a dashboard these are refused with the reason, and nothing is added. **Deviation from the plan**, which says all 13 forms render on a tile. Open question for the owner below.
- **A chart on a dashboard never picks a column itself.** `compute_extended` needs the category and value columns (and the second value for Combo, Radar and Slope) by name, and stops with a plain message when one is missing from the table.
- **Exports.** PDF: the chart. PowerPoint: the numbers as a table, with a note (no native PPTX chart for these forms). HTML: a note that the chart is in the app, the PDF and the PowerPoint file. A click on another item does not cross-filter an extended chart in the HTML file.
- **Old dashboards.** Text boxes that an earlier "Add to dashboard" made stay text boxes. An extended chart item without a table says "Add it again from the Visuals panel".

## After the owner's check (7 Dec): charts too small at 100% zoom
The owner's check passed except the zoom: at 100% (and in the PDF) every Explore chart said "too small", and at 75% the labels ran into each other. The cause was the layout, not the numbers: 14 items on one 3 × 4 grid gave each chart about 150 of the page's 625 units, too short once the title, the unit line and the labels are drawn.
- **Two Explore pages.** "Explore: <table>" holds the cards at a card's height (130 units, 4 a row, a free page), so they no longer stretch to half the page. "Charts: <table>" holds the charts on a 3 × 2 grid (about 327 × 307 units each), with two cells left for charts added from the Visuals panel. Both pages have the same filters.
- **Labels that never overlap.** Combo and Pareto labels are centred under their bars and shortened in the middle ("De…01") to the bar's room; when even that doesn't fit, every k-th label is shown. Funnel labels are centred on their stage and left out when the stages are thinner than a line of text. This changes the studio's preview too (same layout).
- **The warning card** uses small type; the PDF wraps a text box's lines to its frame (a long warning ran off the page).
- **PDF.** An extended chart prints its title. A chart too small for its cell is named in the export message ("The chart '…' is not drawn on page 2: …") instead of printing its message silently; the message now says "item(s) don't fit their place on the page" (it said "table(s) were cut", also for text boxes).
- **Sizes checked by a screen test** (`r3_explore_charts_draw_at_125_percent_scaling_and_100_percent_zoom`): 1920 × 1080 at 125% scaling with 100% and 105% zoom, and 1600 × 900 at 80%: every chart is drawn. On a 1366 × 768 screen at 125% the distribution's range labels don't fit a cell and the tile says so (fewer bins did not help); that screen is below the plan's target. Stub proof: 4 chart rows instead of 2 failed the test.

## Found on the way
- A trend by month was in A-to-Z order ("Apr, Aug, Dec…"). Explore now sets the date part's calendar order. The test caught it.

## Open questions for the owner
1. ~~The 8 forms with made-up numbers~~ **Decided by the owner (7 Dec 2026):** give each its real inputs (target, dates, open/high/low/close, second level, map pack) in a later session. Until then they stay refused on dashboards, and the studio shows them as before.
2. The studio's labels ("Primary/Secondary", "Series A/B", "Prior/Current") differ from the tile, which names the columns. R8 (wording) could make the studio use the tile's layout.

## Tests
- `tests/r3_chart_tiles.rs` (a 2,500-row CSV written by the test): Explore gives 6 to 12 tiles and none is a text box except a notice; trend, bar, donut and histogram equal Polars over every row and add up to the table total; a page filter changes a chart; a text date column drops the trend with a reason; an extended Pareto equals Polars and follows a page filter; refused forms and missing columns fail with a message; old JSON loads; the dashboard PDF places the four Explore charts and the Pareto.
- `src/ui/r3_tests.rs`: two charts added give two tiles with their own ids that don't overlap, on a grid page and on a free page (current page only); a refused form adds nothing.
- Stub proofs: (1) making `compute_extended` read only the first 100 rows failed `r3_an_extended_chart_on_the_dashboard_is_the_chart_from_every_row`; restored. (2) Without the calendar order, `r3_explore_charts_equal_polars_over_every_row` failed (months A to Z); that is the fix above.

The owner's test files are never committed; the end-to-end check on them is manual (see the PR).
