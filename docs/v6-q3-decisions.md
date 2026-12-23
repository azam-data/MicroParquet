# v6 Q3: charts drawn as the prototype draws them, the Format tab, rename

Owner's report (22 Dec): the combo chart was split in two; the Sum / WAVG / Avg / Count list wrapped letter by letter; the
prototype's charts are "very commanding" and ours awkward; the Format tab had no Style Preset and an empty colour list; the donut
lost its smallest slice and its total had no unit; a visual could not be renamed. The button audit added: "+ New Visual" started
on the wrong table, Export ▸ HTML refused a working chart, the Highlight list opened nothing, charts ignored Units.

## What was chosen

- **One drawing for the Visuals page, ported from the prototype's `renderChartSvg`** (`src/charts/visual_draw.rs`): the 780 × 380
  view box scaled to the card, the paddings, headroom, bar width and fill, dashed grid, 2.4 px line with ring markers, the label
  rule (`placeChartLabels`: ordered spots, hidden labels counted in a note), the callout box with its star, the average line label.
  Every value is from `tokens::proto`, named as in the prototype. The numbers are the engine's `ChartData`; only the drawing is new.
  It is used when a chart has a Style Preset and one value (or the combo's two), no series, panels, forecast or picture; any
  other chart keeps the chart studio's drawing, so nothing a project could already do stops working.
- **Combo is one chart**: bars on the left axis, the line on a right axis in the same plot (a rate's axis runs to at least 10%,
  ticks "x.x%"). This replaces V1's two linked panels. The line is still the balance-weighted average for a rate.
- **Colours**: the prototype's teal family, one colour per bar; a picked colour wins; Highlight dims the others. Format ▸ Series /
  Bar Colors lists every bar and the combo's line with their codes (the prototype's list), Reset All clears picks.
- **Donut**: one legend with name and share, "Total" over the total with its unit, surface-coloured gaps and rims for clean edges.
  A slice that cannot be drawn (below zero, no value) is named in a note under the chart, never dropped silently.
- **Treemap and Bullet** now have their own drawing (the prototype's). Bullet's target tick is the average of the bars, said in a
  note under the chart (the prototype draws a fixed tick). Waterfall uses "First = start, end calculated" so any column draws;
  the other mode stays in More options.
- **Style Preset** (Executive Clean, Dense Analytical, Editorial Minimal). The prototype only names them; the app defines them:
  Dense = smaller text and narrower bars, Editorial = one colour and a thinner line. Stored in the chart (format 16).
- **Format ▸ More options** keeps every control the old chart builder had (titles, text size, which labels, decimals, label unit,
  percent labels, Show values as, Split by, series layout, segment labels, small multiples, stepped line, waterfall steps, data
  table, limit lines, notes, HTML option JSON), restyled, folded by default. Each is one change through `visual_edit`.
- **The callout is the first note**: Analytics' callout changes only note 1, so notes added in More options stay.
- **Select lists** (`model::select_popup`, 13 places) are as wide as their longest item. That also fixed the Highlight list.
- **Wells**: the prototype shows × on an X field only when there are two or more, and Clear only when a Right Y is set; the app
  already did the same, so nothing changed.
- **Rename**: a visual's tab (double-click, right-click ▸ Rename) and a click on the chart's title, through `rename_tab` (undo, step
  log). Python charts are visuals, so the same. Dashboard pages already rename from their right-click menu; the report has no named
  pages. Dashboard cards and report blocks name a visual by its project key, so a rename keeps them.
- **Audit bugs**: "+ New Visual" charts the open table (or the active visual's table); Export ▸ HTML / Excel use the visual's own
  tab; changing Units redraws every chart in the new unit.

## Not matched (egui limits or choices)

- The prototype's bold 700 is drawn with the semibold face (egui has one bold face in the app's fonts).
- Category names are cut to the space they have with "…", not at 13 characters (labels sized in points, not characters).
- The zero tick shows the unit ("0M"), as every other tick.
- The text halo under a line label on a bar is a surface-coloured box (egui has no text stroke).
- Charts with a series, panels or a forecast keep the chart studio's look (the prototype has no such charts).
