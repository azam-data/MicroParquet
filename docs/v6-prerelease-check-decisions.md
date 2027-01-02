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

## The seven points added (the owner, 2 January 2027: "I want them all in this release")
- **Send to Slides on the KPI cards page** sends the selected card (the page always has one selected), as on the other pages. One undo step. Not in the prototype, which has no Slides page; it is the same button as "Send to Dashboard".
- **Recovery copy** (`src/recovery.rs`, `src/ui/v6/recovery.rs`). While work is unsaved, an ordinary project file of it is written about once a minute to `portable_data/recovery/`, on a thread of its own. It goes when the work is saved or the app closes normally. After a crash the next start offers it: Open it, Delete it, Ask me next time. It opens as a new, unsaved project, so the person's own file is never written over.
  - It holds steps, pages and typed code, no rows of data. Files are not hashed for it.
  - Tables that are in no file of the person's (an Excel sheet, a pasted table, a query result) can't be in it, as in an ordinary save. The window names them.
  - A project saved with its data has no recovery copy: the copy would be without the password.
- **Division by zero** is blank in the maths step, in SQL and in the exported Python. **SQL SUM of only blanks** is blank, not 0 (`vendor/README.md`).
- **A weighted average measure** is no longer called a stock or a flow. Its two kinds read "Rate on the last date" and "Rate over every date". On a table with a snapshot date it still starts on the last date; on other tables it is worked out on every row. The prototype shows "Ratio" for it. Starting there on a table of month-ends would mix all months into one rate, so the number was kept and the words were changed.
- **Joined, appended and summarised tables** (`src/ui/v6/derived.rs`) follow the steps of the tables they were made from, when Refresh or Refresh all is pressed, as pivots do. Refresh turns blue when one is behind. A table that can't be made again stays as it was and is named. "Split into master tables" works from files and is not changed by this.
  - Also fixed: a project saved while such a table was behind left that table out. It is saved now, and is made from its tables as they are when the project opens.
- **Web tables in a project saved with its data** are fetched by Refresh all. Such a file holds the small recipe of each web table and has format 2; without a web table it stays format 1, and format 1 keeps opening. What was fetched counts as an unsaved change.
  - Found on the way (MicroParquet): a Bangladesh Bank master file without its report tables beside it was passed over in silence by Refresh all. It is named now.
- **The PDF recipe for bank-wise remittance** reads the layout used since December 2026, with headings and figures on several heights (`src/pdf_straight.rs`). Tested on the bank's report of 1-26 December: banks add up to the sub totals and the grand total. Anything it does not understand is still refused.
- Found on the way: Undo and Redo in the Ctrl+K search were greyed on every page but Data.
