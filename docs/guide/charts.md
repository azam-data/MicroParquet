# Charts: how to choose one

A short primer for a reader new to charts. The app draws many forms (Visuals Studio ▸ + New Visual); this note says which to pick, and what to leave out, so the chart says one thing clearly. The tool notes ([Chart](chart.md) and the banking templates at the end of this page) say how each control works.

## 1. Choose by the question

Start with the question your reader asks, not with the chart.

| The question | The form | Picture |
| --- | --- | --- |
| Which is bigger? (compare) | A sorted bar, or grouped bars for two series | ![Bars](img/charts/bar.png) |
| How does it change over time? | A line (or columns by month); an area when the total matters | ![Line](img/charts/line.png) |
| What is it made of? (composition) | Stacked columns; 100% stacked for shares; a donut for the parts of one whole; a waterfall for a bridge | ![Stacked](img/charts/stacked.png) |
| How are the values spread? (distribution) | A histogram, or a box plot for several groups | ![Histogram](img/charts/histogram.png) |
| Do two numbers move together? (relationship) | A scatter, a bubble (a third number as size), a heatmap for two categories | ![Scatter](img/charts/scatter.png) |
| Where did it flow? (HTML only) | A Sankey, or a treemap for the share of parts and groups | ![Sankey](img/charts/html-sankey.png) |

"Suggest a chart" in the studio applies the same rules: date and number gives a line, text and number a sorted bar, ordered text (buckets, tenors, grades) a column in that order, two numbers a scatter, two text columns and a number a heatmap.

## 2. Why a sorted bar beats a pie

The eye compares lengths from a common baseline well and angles badly. A sorted bar shows the order at once and every label has room. A donut shows the parts of one whole. Every part is drawn, with its name and share outside the ring; with more than six parts the studio adds "Many parts are hard to compare; a sorted bar may read better", and "Group small parts" keeps the largest few and adds the rest into one "Other" part (section 7a). There are no 3D charts and no gauges.

![A sorted bar](img/charts/bar.png)

## 3. Why one axis

A chart with two value axes lets the author make two lines cross wherever they like: the crossing means nothing. When two numbers have different scales (a gap in Crore and a ratio in per cent) the studio draws **linked panels**: two or three panels stacked on one shared x-axis, each with its own scale. The gap ladder is the model.

![Linked panels](img/charts/linked-panels.png)

Bars, columns and areas always start at zero, because their length is the number. A line may start elsewhere, and its axis then shows it.

## 4. What the colours mean

- **Blue is up and red is down** when the sign matters (gaps, ΔEVE, variances); the zero line is grey, never a hue.
- **Status colours** (green, amber, orange, red) are reserved for status and always come with words ("Breach", "Below Amber"); they are never a series colour.
- **Series colours** are eight fixed slots, used in order and never cycled; a series keeps its colour when another is filtered out, and a ninth folds into a grey "Other".
- **Text is never coloured**: the coloured mark beside it carries the identity.
- One hue in 13 steps shows size in a heatmap. In the dark theme the low values take the darkest step (nearest the surface) and the high values the lightest.

![A heatmap](img/charts/heatmap.png)

## 5. Write the title as a takeaway

A title that says what to see ("Parallel up is the worst case at −10.5% of Tier 1") beats one that says what it is ("ΔEVE by scenario"). The banking templates write such a title from the numbers by fixed rules (no AI); whatever you type in "Takeaway" replaces it. The subtitle says what is measured, the unit and the date, and the footnote the source and the method.

Label selectively: the value at the tip of a bar, the end of a line, every step of a waterfall, every cell of a heatmap, the total on top of a stack. A number on every point is noise; the full numbers are in the tooltip and the Table toggle.

## 6. When a number or a table is better

- **One number** (the LCR today) is better as a number with its minimum than as a chart of one bar; use a chart when you compare it with a limit or with its past.
- **A table** is better when the reader will look up exact values, when there are more than about 12 categories to label, or when the rows are the answer (a list of accounts).
- **A chart** is better when the shape is the message: a trend, a gap, a breach, a share.

Every chart in the studio has a "Table" switch and a "Chart tab" (Open as tab) for the table behind it.

## 7. The forms, with a picture each

| Form | Picture (light) | Picture (dark) |
| --- | --- | --- |
| Column | ![Column](img/charts/column.png) | ![Column, dark](img/charts/column-dark.png) |
| Grouped columns | ![Grouped columns](img/charts/grouped.png) | ![Grouped columns, dark](img/charts/grouped-dark.png) |
| Stacked columns | ![Stacked columns](img/charts/stacked.png) | ![Stacked columns, dark](img/charts/stacked-dark.png) |
| 100% stacked | ![100% stacked](img/charts/percent.png) | ![100% stacked, dark](img/charts/percent-dark.png) |
| Horizontal bars | ![Horizontal bars](img/charts/bar.png) | ![Horizontal bars, dark](img/charts/bar-dark.png) |
| Line | ![Line](img/charts/line.png) | ![Line, dark](img/charts/line-dark.png) |
| Stepped line | ![Stepped line](img/charts/stepped.png) | ![Stepped line, dark](img/charts/stepped-dark.png) |
| Area | ![Area](img/charts/area.png) | ![Area, dark](img/charts/area-dark.png) |
| Stacked area | ![Stacked area](img/charts/stacked-area.png) | ![Stacked area, dark](img/charts/stacked-area-dark.png) |
| Scatter | ![Scatter](img/charts/scatter.png) | ![Scatter, dark](img/charts/scatter-dark.png) |
| Bubble | ![Bubble](img/charts/bubble.png) | ![Bubble, dark](img/charts/bubble-dark.png) |
| Histogram | ![Histogram](img/charts/histogram.png) | ![Histogram, dark](img/charts/histogram-dark.png) |
| Box plot | ![Box plot](img/charts/box.png) | ![Box plot, dark](img/charts/box-dark.png) |
| Waterfall | ![Waterfall](img/charts/waterfall.png) | ![Waterfall, dark](img/charts/waterfall-dark.png) |
| Heatmap | ![Heatmap](img/charts/heatmap.png) | ![Heatmap, dark](img/charts/heatmap-dark.png) |
| Donut | ![Donut](img/charts/donut.png) | ![Donut, dark](img/charts/donut-dark.png) |
| Linked panels | ![Linked panels](img/charts/linked-panels.png) | ![Linked panels, dark](img/charts/linked-panels-dark.png) |
| Small multiples | ![Small multiples](img/charts/small-multiples.png) | ![Small multiples, dark](img/charts/small-multiples-dark.png) |

The same charts as a web page and as a native Excel chart are in [Chart](chart.md); "Copy as Python" gives a script to carry on in Python.

## 7a. Labels, text size, donut grouping, colours and PDF

Five settings in "Titles and look" of the chart studio change how a chart reads, in the app, the HTML page, the Excel workbook and the Python script alike.

![The Data labels, Text size and Colours controls](img/charts/studio-labels-and-text-size.png)
![The same controls, dark](img/charts/studio-labels-and-text-size-dark.png)

- **Data labels.** Auto is the design system's rule (a few labels, never a crowd). All prints every label; one that would collide with another is left out, and a line under the chart says so (in the app, the workbook and the script it counts them; on the HTML page the browser hides the ones that overlap and the line says so). Ends only labels the first and last category of each series; None prints none. "Label decimals" (0 to 4, default the view's), "Label unit" (As in view, Absolute, Thousand, Lakh, Million, Crore) and "Percent labels" (on or off for share views) apply to every label. A label unit that differs from the view's is stated under the chart.

| Labels = All | Labels = None |
| --- | --- |
| ![Labels All](img/charts/labels-all.png) | ![Labels None](img/charts/labels-none.png) |

- **Text size.** Small, Normal, Large or Larger (0.9, 1.0, 1.15, 1.3 times) scales the value labels, the axis ticks, the axis names and the legend. Titles keep their size. The same size is used in the page, the workbook and the script.
- **Category labels.** Every category keeps its whole label. When the names do not fit the width of their column, the long ones go on two lines; when two lines do not fit either, every label is angled. If even that cannot fit, the chart says "Labels don't fit; try horizontal bars" and the studio offers the switch. Nothing is cut with "…" and no label is skipped.

![Ten maturity buckets, every label kept](img/charts/column-10-buckets.png)

- **Donut grouping.** "Group small parts" is Off or "Top N + Other" (N from 2 to 12, default 4). The parts past the eighth colour, and "Other", are the grey of de-emphasis. A part under 1% has no label on the ring; it is in the legend and the tooltip.

| Nine parts | Top 4 + Other |
| --- | --- |
| ![A donut of nine parts](img/charts/donut-9.png) | ![A donut grouped to Top 4 and Other](img/charts/donut-top4.png) |

- **Reset colours.** Colours stay with a name (a product keeps its colour when a filter removes another). If an old chart left them in a different order, "Reset colours" gives the names the palette again, in their present order.
- **A chart in a PDF.** A chart tab ticked in Data ▸ Share ▸ Export tabs ▸ PDF report is written as the chart itself, drawn as vectors with the Source Sans 3 fonts in the file, on a page with the export's title; it is always the light chart. Tick "Add the data table on the next page" to follow it with the table. **Data table** (in "Titles and look"): Off, Below the chart or Beside the chart prints the chart's own numbers on the same page, categories down the side, one column per series, with a Total column and a Total row when the numbers add up (amounts or counts, not rates, shares or averages: then the page says "No totals: these numbers are rates, shares, averages or extremes, which do not add up."). Beside the chart the page is landscape. Table text is never smaller than 8 pt; a table that does not fit continues on the next page with its header repeated and "(continued)". A table too wide for the page is refused: "Show fewer series (Top N or a filter), or turn the Data table off". With the option Off the page is the page it always was.

![A chart PDF page with the table below the chart](img/chart-pdf-table-below.png)

![A chart page of a PDF](img/charts/pdf-chart-page.png)

On the banking templates, months are written as "Aug 2026" (two dates in one month keep the whole date).

## 8. The banking templates

Each template is a chart a banker would draw for a tool's result, with a finding as its title. Each note has the same ten sections and a worked example whose title is checked by an automated test.

- [Gap ladder](chart-gap-ladder.md)
- [Repricing gap](chart-repricing-gap.md)
- [NII bridge](chart-nii-bridge.md)
- [CL migration](chart-cl-migration.md)
- [Classified trend](chart-classified-trend.md)
- [IRRBB scenarios](chart-irrbb-scenarios.md)
- [Yield curves](chart-yield-curves.md)
- [LCR / NSFR](chart-lcr-nsfr.md)
- [ECL by stage](chart-ecl-by-stage.md)
- [Deposit / loan mix](chart-deposit-mix.md)
- [Rate profile](chart-rate-profile.md)
- [Behaviour profile](chart-behaviour-profile.md)
- [Data quality](chart-data-quality.md)
