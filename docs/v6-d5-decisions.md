# v6 D5: Data ▸ Share menu: decisions

Session D5 of the Pivotry v6 build plan: "Share menu: Export table, Export tabs, Copy." Checked against `Pivotry-v6.html`
(`renderDataRibbonActions` Share tab, `popMenu`, `exportDataTable`, `copyDataTableClipboard`). Pictures: `pivotry/v6-shots/d5/`.

## What was already there (D1)
D1 built the whole Share row: Export table ▾ (230 px), Export tabs ▾ (270 px), Copy table, a line, Macros ▾ (250 px), Python code, with the
prototype's headers, row height and wording. D5 re-measured it with tests (`src/ui/v6_d5_tests.rs`) and changed only what did not match.

## What changed
- **Export tabs picker says which export it is.** The prototype's menu has two lines, "PDF report of the open tabs" and "Excel workbook,
  a sheet per tab". Both used to open the same dialog with two Export buttons, so the choice was asked twice. Now the line chosen sets
  the format (`ExportState::multi_pdf`); the dialog is titled "Export tabs to a PDF report" or "Export tabs to an Excel workbook", lists the
  open tabs (all ticked, Export is greyed if none is), shows only that format's "Totals row" box and has one Export button and Cancel.
  The PDF still asks title, orientation and page size next, as before. The engine and the guards (parse failures, Text columns that look
  like numbers) are unchanged.
- **Tests** for the order and wording of the row, the Export table lines (4 in Pivotry, 5 in MicroParquet), the Export tabs lines, widths,
  headers, Esc, the picker per format, Copy table's message and the two Parquet lines setting the compression.

## Not matched, told plainly
- The prototype's Export table writes a file at once (a browser download). The app opens the save box, runs the Text-column and
  control-column checks first and says what was written in the status bar and Messages. This is a safety rule, kept on purpose.
- The prototype's Parquet "Power BI (Snappy)" and "archive (Zstd)" lines both just export; here they also set the compression, which
  stays set for later exports.
- MicroParquet has a fifth line "CL-1 workbook (Excel)" after the prototype's four; Pivotry has the four.
- The prototype copies every row as tab-separated text; the app copies the rows on the page (up to 2,000) as plain numbers in the shown
  unit and says so ("Copied 1,000 of the table's 5,000 rows…").
- Macros ▾ stays until E2 removes it.
- The Export tabs picker is the app's standard dialog; the prototype has no such dialog to match.
