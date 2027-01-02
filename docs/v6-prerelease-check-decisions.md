# Check of both apps before the release (2 January 2027)

A fresh read of the whole code, a walk over every page and about 29 windows in light and dark in both apps, and a comparison of what the pages and the two apps say about the same thing. The project format stays 32.

## Fixed: order and labels
- **Bins and rate bands** keep their lowest-to-highest order in pivots, charts and slicers, also after the edges of the step are changed (`stack::follow_step_labels`, `stack::chart_follows_labels`). Before, "< 8" could sort after "8 – 9", and a saved order could name labels that no longer existed.
- **Small bin edges** keep their decimals (0.001 and 0.002 had the same label).
- **Months kept as text** sort by time on the Pivots page. The check ran, but its answer was dropped.
- **Slicers** list numbers and dates by value, and text in the order its step declares or in natural order.

## Fixed: web tables
- A cell that spans rows is followed over empty rows and stops at the end of its part of the table. Before, later rows could shift by one column.
- Rows that the page hides are imported as before, and a note now says how many there are.
- Blank lines at the top of a CSV page are skipped.

## Fixed: step log
- A pivot made before its table had a project key could not be written to the step log ("The model names a table that is not open (project key plain:3)"). The table is now found by its tab.

## Fixed: what disagreed
- A pivot table has one set of headings on the dashboard, in a report and on a slide (`TableData::value_head`).
- "Column name" and "Reverse sign" are no longer cut off in Columns and types.
- Messages about a wrong column type say "text" or "a number" instead of "str" or "f64".
- The offline notes, the guide and the "From web" window say that Refresh also goes online.

## Differs from the prototype (Pivotry only)
- The first bookmark is called "Custom View 1" and the tiers tool "Balance Tiers". The prototype's words are ALCO words, which belong to MicroParquet only.

## Removed
- The unused `egui_plot` dependency.

## Left as it is (listed for the owner)
- "Send to Slides" is missing on the KPI cards page.
- A weighted average measure starts as the "Stock" kind.
- Maths ÷ 0 shows "inf"; SQL `SUM` over only blanks gives 0.
- There is no recovery copy of an unsaved project.
- Joined, appended and summarised tables keep their source's steps as they were when made.
- Web tables inside a project saved with its data are not fetched by Refresh all (the status line says so).
- The "PDF publication" recipe for bank-wise remittance refuses the December 2026 layout; the Bangladesh Bank fetcher reads it.
