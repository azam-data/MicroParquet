# Closing balances on charts and cards follow the pivot

Owner's request (28 Dec 2026, top priority of the next release). A chart read a balance on the last date of the rows its filters left, so
a branch that had left before the table's last date came back with an older balance. A pivot shows 0 there.

## The rule

- **The date is the table's**, or the table's last date in each period when the chart is split by the date. It is found before the
  filters of the chart, the page and the drill path.
- **A total with no row on that date is 0**, with or without a filter, also where a branch and a month never meet. A balance that is on
  the date but blank stays blank. A weighted rate has nothing to weigh it there, so it is blank, as on a pivot.
- **A filter on the date itself** (or its month, or a Calendar field) is the reader's own choice of date: the last date it leaves is used.
- **The chart says it**: "The filters leave no rows on the last date, 18 Dec 2026, so the balances are 0."

## Where

- Charts, dashboards, reports and slides: `charts/closing.rs` (`before_filters`, `last_days`), used by `charts/calc.rs`.
- Charts of time values: the pivot works them out; it is now given every date of the table beside the rows left.
- More charts: totals show 0. A form that draws single rows (Dot Strip, Dot Plot of one value, Candlestick), or shares of a total of 0,
  has nothing to draw and says which date it is about.
- Recipes and designs: groups that only add up balances show 0. With rates, single rows or time buckets, a group with no row on the date
  is left out.
- KPI cards: a whole-table card, and a card of a closing balance by month. Its comparison with an earlier period stays empty when the
  filters leave the month no rows.
- A formula measure marked Stock, on cards **and on pivots with a filter**: pivots had the same fault for these measures only.

The saved file format does not change.

## Not changed

- Python charts: the script reads its own table.
- A Reporting As-Of Date set earlier than the last date moves pivots and measure cards, not ordinary charts.

## Checks

`tests/phase9/closing.rs` compares every kind with the pivot on one table; the unit tests are in `src/charts/closing.rs`, and
`tests/v6_designs.rs` runs the gallery.
Stub proof: with the old rule put back in `before_filters`, 5 of these tests fail.

## A date filter on a pivot chooses the closing date too

Found while testing the above, approved by the owner on 30 Dec 2026. A pivot filtered by a month that was not in Rows or Columns still showed
the latest balances (a Calendar field), or 0 (the date column itself). MicroParquet 1.15.0 and Pivotry 0.2.0 have this fault.

- Such a filter now picks days, as it already did in Rows or Columns: the balances close on the last date it leaves, up to the as-of date.
  Averages, totals, opening balances, weighted rates, MTD, YTD and shifts follow it, and so do pivots on a dashboard with a page filter.
- With several months ticked, the latest one closes.
- Only pivots with time values and such a filter change. Code: `chosen_days` in `pivot_time.rs`.
