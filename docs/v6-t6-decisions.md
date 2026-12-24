# v6 T6: real inputs in More charts, Next level and Expand all, Bullet ticks in exports

Project format 21 (the columns and target of the "More charts" forms; the chart's Next level and Expand all).

## More charts
- Every form reads real columns, worked out by Polars over every row. Gauge and Small Multiples were not the only ones with made-up
  numbers: Sunburst, Calendar, Candlestick and Gantt had them too, and now have real inputs.
- **Gauge:** a target column or a typed target. With neither it says so and draws nothing. No coloured bands: nothing says where they go.
- **Small Multiples:** a period column and a column to split by, up to 12 panels, the rest folded into "Other". Over 400 periods is refused.
- **Sunburst** two levels; **Calendar** a date (the latest year in the data); **Candlestick** opening, high, low and closing value of each
  week, month or year; **Gantt** start and end dates (up to 40 bars).
- A picker for each column. Rates are weighted by the balance. Pareto and Sunburst refuse a rate: its shares mean nothing.
- They can go on a dashboard, in a report, PDF and HTML. In Excel and PowerPoint, Small Multiples is a native line chart; Gauge,
  Sunburst, Calendar, Candlestick and Gantt are tables of their numbers, and say so.
- The map stays in More charts only: it needs a map pack.
- A table that cannot be read says so once. The page used to ask again on every frame.

## Next level and Expand all (Visuals)
- **Next level** shows the level below for every value. **Expand all** shows both levels together ("Dhaka · Gulshan"); pressed again it
  goes back. Both work with linked columns, date parts, rates and time values. At the last level the message is the prototype's.
- Next level keeps a value clicked further up; the prototype drops it. The path at the top shows it, and Drill up removes it.
- A click on an expanded bar drills into its upper value.
- Exclude is refused on an expanded bar (one filter can't take out a pair); Keep only works.
- An expanded chart does not filter the other tiles of a dashboard page.
- A value with " · " in its own name refuses Expand all, or two bars could look alike.

## Bullet target in exports
- One place works out the targets (`src/charts/bullet.rs`) for the screen and every export.
- **HTML** (chart page and dashboard page) and **Python:** a dark tick on each bar, the target named under the chart.
- **Excel and PowerPoint:** still a native chart. The target is an unseen series with the real numbers, and its error bar is the tick, so
  a changed target moves its tick. The axis title says what the tick is. Its height is fixed: it does not grow if the chart is resized.
- Files were checked in LibreOffice, not in Microsoft Office. LibreOffice puts a small cross-bar on each tick, because it ignores "no end cap".
- The dashboard's Excel workbook holds tables only, so the target is a column there.

## Stub proofs
- Targets made 10% too big: all 3 tests in `v6_t6_bullet` fail.
- Expand all given one child name for every bar: `t6_expand_all_draws_every_pair_with_its_own_rows_and_a_weighted_rate` fails.

## Axis labels (second PR)
- Fault: the value axis of a Visuals chart (also on Dashboard and Report, which draw the same chart) took only the decimals that kept
  labels apart, so a line at 2.5 Cr could read "3 Cr".
- Now a label is within 1% of a gridline gap of its line's value (`numfmt::true_tick_decimals`), with one number of decimals for the whole axis:
  "8.4B, 6.3B, 4.2B, 2.1B, 0.0B". The prototype writes "8B, 6B, 4B, 2B, 0B" at those lines; its five evenly spaced lines are kept.
- A count axis ends on a multiple of four, so its lines are at whole numbers.
- **Excel:** waterfall, scatter, histogram, box plot and "More charts" had whole-number or two-decimal labels on any step. All now have round
  ticks and the decimals they need. **PowerPoint:** the same for percent, plain-number and right-hand axes; a 100% chart now reads 0% to 100%.
- **HTML:** dashboard pages and chart pages write up to 10 decimals when the step needs them. **Python** (matplotlib) was right already.
- Stub proof: the old rule (labels only kept apart) fails `axis_ticks_say_the_value_of_their_gridline`.
