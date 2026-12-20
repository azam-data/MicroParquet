# v6 V2: chart labels never overlap: decisions

Session V2 of the Pivotry v6 build plan ("Chart labels never overlap (the prototype's rule), long category names cut with '…',
axes follow units. The same rule in PDF and PowerPoint exports."). Both editions. Checked against `Pivotry-v6.html`:
`renderChartSvg` (Visuals, 780 × 380 drawing), `fitLabel`, `placeChartLabels` and `fmtNum`. Pictures: `pivotry/v6-shots/v2/`.

## What changed
- **Category names** (`src/charts/catlabels.rs`, the one rule for every renderer): the full name when it fits its slot, else cut
  with "…" (never shorter than two letters and "…"); the full name stays in the tooltip. When even cut names would touch, only
  every n-th is written and the chart knows the labels don't fit. This replaces the Phase 7 rule (full, else two lines, else
  angled 35°, never cut) and the R20 "shorten angled names on a short chart" patch: both are deleted (`CatFit`, `wrap_two`,
  `put_angled`, the angle room code). Horizontal bars cut the same way to the room left of the plot.
- **Values say their unit** (`numfmt::chart_suffix`, `LabelPlan::text`): "583.0M", "1.2B", "45K", "12.5 Cr", "3.0 L" (space for
  Cr and L, none for K, M, B, exactly as `fmtNum`). Plain numbers, percentages and counts are unchanged. A label in a unit
  starts from one decimal and adds decimals only until the smallest bar shows two significant figures (the prototype's
  `lblDec`); decimals set by hand are kept.
- **The value axis follows the unit**: every tick but 0 ends with the unit ("8,000M"); ticks keep the app's round steps and the
  F3 rule (decimals added until no two ticks read the same). Reference-line text ("Average: 299.9M") too.
- **Label spots** (`src/charts/label_spots.rs`, the prototype's `placeChartLabels`): a column's value goes above it, else inside
  its top at 4, 20, 36 or 52 px, in white or ink by contrast with the fill; a line point's value goes above, below, right, then
  left, each clear of the line and its markers. A value with no free spot is left out and counted. A value placed inside its
  bar is no longer counted as left out (it was, for horizontal bars).
- **The note** is the prototype's words: "3 labels hidden to avoid overlap · point to a bar for its value".
- **Data labels are semibold** (`font-weight="600"` in the prototype).
- **Visuals chart text grows with the card** (`tokens::with_view_box`, `theme::VIS_CHART_VIEW_BOX_W` = 780): the prototype draws
  the chart as a 780-wide SVG scaled to its card, so at 1536 × 864 its 10 px ticks read about 14 px. The app scales the chart's
  text by card width / 780, never below 1 and at most 1.6. Only the Visuals page does this; dashboards, PDF and the other
  exports keep their sizes. The chart cache keys include the view box so the same chart elsewhere is not mixed up.
- **PDF**: draws the app's own layout, so it has every rule above with no extra code.
- **PowerPoint** (`pptx::fit_axes`): the slide chart's category names are cut with "…" for the width of a slide chart (the full
  names stay in the chart's data sheet, so Edit Data shows them); every n-th name (`tickLblSkip`) when even cut names would
  touch; the value axis gets the app's round step (`majorUnit`) and the unit after each tick (`#,##0"M"`, decimals as the F3
  rule). Slide charts carry no data labels, so none can overlap.
- **HTML page** (ECharts): names truncated with "…" to the band width (`overflow: truncate`), every n-th name when needed.
  **Excel**: a sheet's names can't be cut by the chart, so only every n-th is written when the app's cut names would touch
  (no more 35° rotation). **Python script**: writes the app's cut names and every n-th.
- Fixtures: the ECharts golden options, the W11 Phase 7 output hashes and the Phase 8 replay chart hash are regenerated
  (`UPDATE_GOLDEN=1` now rewrites the latter two as well). Tests that pinned the old rule were updated to the new one.

## Not matched (told to the owner)
- **Text sizes**: category names use the tick size (10 pt) not 10.5; data labels stay 9.5 pt (the design-system token test
  keeps them at 9.5 to 10) though semibold as in the prototype. On Visuals both are scaled by the card, as the prototype's are.
- **No white halo** (stroke behind the text) on values: egui text has no outline; spots are chosen clear of lines instead.
- **Ticks** are the app's round steps (0, 2,000M, 4,000M…), not the prototype's five even fractions of 115% of the top bar
  (769M, 577M…), which are not round numbers.
- **Bars** keep the app's width (at most 24 px), not the prototype's 56% of the band (about 70 px on a wide card): that is the
  chart look of V1, not labels.
- **Horizontal bars**: names are cut with "…" to the room left of the plot; the prototype cuts at 19 letters with no "…".
- **HTML** relies on ECharts' own "…" cutting (its font measure, not the app's).
- **Excel** cannot cut names, so it writes every n-th name instead.
