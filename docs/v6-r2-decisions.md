# v6 R2: Report studio Preflight Check and Burst PDF, decisions

What was built: the two buttons R1 left greyed on the Report page. Export PDF was already live from R1 and is unchanged.

Code: `src/report_burst.rs` (engine: the burst job, file names, the Preflight lines), `src/ui/v6/report_pdf.rs` (the two dialogs).
Tests: `tests/v6_r2_burst.rs`, `src/ui/v6_r2_tests.rs`. No file format change (stays version 10).

## Preflight Check (prototype `openReportPreflight`)
Same dialog, rows and wording: Control [x] Reconciliation, All {{measure}} Tokens Resolved, Page Layout & Margins, Executive
Sign-Off Block, Watermark Status, and "Close" / "Proceed to Burst PDF".
- Control line reads the status bar's numbers (the report table's control column and its change against the source file):
  PASS when the change is under a paisa, CHECK with the change otherwise, "differs by design" when filters are on, "No control
  column" when the table has none. The prototype's number is made up; this one is the engine's.
- Tokens line is the PDF's own check: any `{{token}}` the PDF could not fill is named. Page layout line fails with the engine's
  message when the report can't be laid out at all (for example a block with no table).
- One extra line, "Every measure worked out", says how many measures failed (the prototype has none).

## Burst PDF
The prototype only prints the page. The app asks first (column and folder), then writes one PDF per value of the column.
- Each value's measures and data tables are worked out again by the engine on that value's rows (the tab's steps, then one
  "column equals value" step). A test checks every PDF's total against a Polars filter and that the PDFs add up to the table.
- The header carries the value ("Report · Branch: Gulshan"). Files are named "<report title> - <value>.pdf" with characters
  Windows can't hold replaced by `_`.
- **Refused** (plain message, nothing written): a Frozen report (its numbers are fixed for the whole bank); a report with a
  pivot table or a chart block (they come from the dashboard's path and are not split by the column, so a branch PDF would show
  the whole bank's numbers); a column with blank values (those rows would be in no PDF); more than 200 values (most likely the
  wrong column); a data table block whose table lacks the column.
- A file already in the folder is never replaced: that value is listed as not written.
- Runs as a background job with progress ("Burst PDF 3 of 12: Gulshan") and can be cancelled from the job list. The table is read
  again for each value, so a very large file with many branches is slow.
- Result goes to the status line: "Burst PDF: 12 file(s) written to <folder>", plus any values not written and why.

## Not matched to the prototype (egui or scope)
- Burst dialog is new (the prototype has none); built from the Relationship dialog's parts (540 px, header, footer, selects).
- Prototype Burst "window.print()" print dialog does not exist: the app writes PDF files.
- Control line wording "No control column" and the "Every measure worked out" line are additions.
- Pivot tables and charts can't be burst yet (needs the dashboard path to take a column filter).
- Mono font for the watermark word is the bundled mono, not JetBrains Mono SemiBold; ✓ is the font's own glyph.
