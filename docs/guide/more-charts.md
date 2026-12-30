# Eleven more charts

## 1. What it does

Charts for rank, spread, share and flow. Find them in Visuals Studio: **+ New Visual**, then **More charts… ▸ All charts** on the Build tab, under "Rank, spread, share and flow".

| Chart | Shows | Notes |
| --- | --- | --- |
| Lollipop | A value per category | 25 rows; the rest are in Other, last |
| Dot Plot | Two values per category, joined | With one value: its lowest and highest row. A rate and an amount cannot share the axis |
| Spine | Two sides from a middle line | The side column must hold exactly two values |
| Bump | Rank over time | Equal values share a rank. Six lines are coloured, the rest grey |
| Surplus and Deficit | A line, filled above and below zero or a second value | Dates are spaced as they are |
| Fan Chart | Past months and a range ahead | 3 to 12 months ahead, 80% and 95% ranges. Needs 6 months with none missing |
| Dot Strip | A dot per row, a line per category | Rows at the same place are one darker dot |
| Beeswarm | A dot per category value, none hiding another | Up to 500 dots |
| Marimekko | Shares of shares | Up to 8 parts; the width is the column's share |
| Arc | Shares as dots in a half circle | 200 dots of 0.5% each; whole numbers from 10 to 400 get one dot each |
| Flow Map | Amounts between places | Up to 40 arrows; finds the map from the names and lists what is not on it |

## 2. When to use it

When bars and lines do not show the point.

## 3. How to use it

Pick the chart, then pick its columns. **Colours** offers App colours or Colourful. Point at a dot, bar or arrow to see its whole number.

## 4. Example

Bump: Month on the time column, Branch as the lines and Balance as the value shows how each branch's rank moved.

## 5. What it refuses and why

- A table that cannot fill the chart gets one sentence that says why.
- Spine, Marimekko, Arc and Flow Map refuse rates and negative totals: neither has a share.
- A balance is read on its last date; a rate is weighted by the balance.

## 6. Python export

None.

## 7. Saved in

The project file.

## 8. Related tools

[Visuals](visuals.md) · [Design gallery](design-gallery.md) · [Forecasting](forecasting.md)

Exports: HTML, PDF and PowerPoint show the screen drawing. Excel has native charts for Lollipop, Spine, Surplus, Fan, Bump and Marimekko; the others are tables. The maps are offline: Bangladesh's districts and divisions, and the countries of the world.
