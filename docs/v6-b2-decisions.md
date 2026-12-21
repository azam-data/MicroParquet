# v6 B2: Dashboard exports

- Export ▾ on the Dashboard page: **Excel (one sheet per tile)** and **Export JSON blueprint** are live (same wording as the prototype). The Export dialog gained "Excel" and "JSON blueprint".
- Excel (`src/dash_excel.rs`): a Contents sheet (page, tile, sheet, note) then one sheet per chart, pivot, KPI card, text and extended chart. Numbers come from `compute_item`, the same path as HTML, PowerPoint and PDF, with the page filters in force. Picture tiles are listed on Contents only.
- Numbers are written as stored numbers (BDT, percent), not scaled to Crore: Excel users format them themselves, and a scaled number would lose digits. Contents says so. Missing values are empty cells, never 0.
- Sheet names: illegal characters become spaces, 31 letters at most, repeats get " (2)".
- JSON blueprint: `{kind: "pivotry-dashboard-blueprint", version: 1, dashboard}`, the dashboard as saved without design pictures. No numbers.
- Viewer Share ▾ "Export the numbers to Excel" now opens the dashboard Excel (it used to export data tabs). The other Share lines were built in S3.
- Not matched / left: Import JSON blueprint stays dimmed (the prototype's slot auto-mapping importer is a later session); the prototype's JSON is its internal state, ours is the saved dashboard; no display unit or number format in Excel.
- Format stays version 10.
