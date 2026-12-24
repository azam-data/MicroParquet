# v6 final check before the first release (24 Dec 2026)

Both apps were driven as a user drives them, by pressing what is written on the screen, at 1920 x 1040, on the prototype's own
made-up deposits: import, columns, model, measures, pivot, chart, KPI cards, dashboard, report, the four exports, save, close,
open again. Every page and window was compared with the prototype, and every line of the 22 Dec button check was tried again.
`tests/walk/` holds two such walks and `src/ui/v6_walk_tests.rs` repeats them in both editions. The format number stays 21.

## A balance is never added across dates, anywhere
The owner's rule (7 Dec) held on pivots and KPI cards of Pivotry. It did not hold elsewhere: with three month-ends in a file, a chart
showed the three balances added together, with no warning. Now:
- **Charts** (Visuals, Dashboard, Report, More charts): a balance is read on the last date, or on the last date of each period when
  the chart is split by that date. A rate weighted by the balance follows it. The chart says so in a note, which every export carries.
  The value's menu says "Closing" instead of "Sum". Worked out each time from the table (`src/charts/closing.rs`); nothing is saved.
- The chart studio, the chart book and a saved chart in a report pack follow the same rule.
- **Pivots:** Balance by the file's own month, or by the date itself, works on a file with no calendar (it gave an error).
- **Measures:** a new measure that adds up balances starts as a Stock when the table has a snapshot date. A kind you press stays.
- **MicroParquet** now follows the same rule on a plain file. Before, only a project with a calendar did.
- **Python:** the starter script and the snippets keep the last date's rows only.
- A file with several date columns and no name that says which one the balances are on is left as it was: nothing is guessed.
- A deal's own date (open, maturity, due, renewal, issue ...) is never taken for the date the balances are on, even when it is the only
  date in the file. Before, a loan list with only a maturity date gave the balance of the last maturity. Now every row counts.
- The control total in the status bar still adds every row. It is a check that no row was lost, not a balance.

## Numbers
- "Cost of funds" is suggested as a rate when its values are percents. Auto-Explore follows the Treat as choice; it added rates up.
- A rate reads as a percent on KPI cards, measures, the report and Auto-Explore ("7.90%"). It showed "0.00 Cr" or a bare number.

## Opening a project again
- A pivot on a plain file lost its date link when a table before it had been closed, and a chart made from it was missing. Fixed.
- A pivot keeps its layout, and "no control column" stays none. Looking at a page does not make the project Unsaved.

## Windows and pages
- Calculated Column and Conditional Column use the prototype's Add Column window, with the live preview. A calculated step opens there
  again to be edited.
- Merge, Stack files, Batch folder and What's new have plain words. "Column from Examples" is gone (dropped by the owner).
- New Pivot, New Visual, KPI from a column, Auto-Explore and the report's measures start from the main table, not from a lookup table or
  the visual that happens to be open.
- Home counts tables only, and shows the main table's rows and control total.

## Exports
- A combo chart is one chart with bars, a line and a right-hand axis in Excel, PowerPoint and HTML, in the visual's own colours.
- PowerPoint tables are split over slides so that each fits. PDF table headings wrap. Excel sheets hold every value of a chart, formatted.

## Not the same as the prototype (told to the owner)
- New dashboard pages are 16:10, the prototype's 16:9.
- An empty pivot cell shows 0.00 when its rows add up to zero; the prototype shows a dash.
- The report's header and footer boxes are 34 px high, the prototype's 24.
- KPIs ▸ Send to Report sends the selected card only.
- Date Parts and old Math steps keep their earlier window.
- A pivot in a report prints flat rows, without group totals.
- The report page prints a pivot as a plain table, so Outline and Compact look alike there and on dashboard cards.
