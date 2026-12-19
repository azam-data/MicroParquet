# v6 D2: Columns and types, Manage columns, "Treat as": decisions

Session D2 of the Pivotry v6 build plan. Checked against `Pivotry-v6.html` (`openSchemaDialog`, `renderColumnsDialog`), measured from a
Tailwind 3 build at 1229 x 820. Pictures: `pivotry/v6-shots/d2/`.

## What changed
- **"Treat as"** (Plain / Balance / Rate % / ID / key) is a new column in "Columns and types" (both editions), after Type. It is stored in the
  column's schema (`ColumnSchemaConfig::treat_as`, `src/treat_as.rs`). The list shows the app's guess from the column name (the same name
  rules the app has always used); a pick is stored **only when it differs from the guess**, so a schema made with no pick is byte-for-byte
  what it was, and the file format stays version 6 (a missing field reads as "no pick"; no loader, alias or serde default was added).
- **What a pick does:** when the schema is applied to a tab, the column's *summary* (the totals row) follows it: Rate % = weighted average
  by the tab's control column (no summary when there is none: a sum of rates is meaningless), ID / key = count, Balance and Plain = sum.
  A pick overwrites that column's earlier summary choice; no pick leaves the name-based default and any summary the owner set by hand.
- **Manage columns** is drawn as the prototype (`src/ui/v6/manage_columns.rs`): header with the subtitle "n of m kept" and Close / Apply,
  a search row (Find a column, Keep all, Drop all, Sort A-Z), a table with Order, Keep, Column, Rename to, Display format, Decimals.
  "Rename to" replaces the old "2. Rename a column" box. Apply adds the selection as one step and each typed rename as its own step after
  it (both through `push_step_to_active_tab`, so undo and the step log see them). Two columns with one name keep Apply disabled with the reason.
  Display formats are keyed by the name the column has afterwards. Editing an existing Rename step still works (it opens the same dialog).
- Sizes and colours are `MC_*` in the theme with the prototype's class in each comment; wording is `manage_columns::words`.

## Not matched, told to the owner
1. **Columns and types keeps the app's own frame and layout.** Only the "Treat as" column, its header and wording were added. The prototype's
   header (title, "36 rows read for the preview" line, Pop out / Convert to Parquet / Cancel / Lock schema & open in the header), the
   "Reading options" and "Template & privacy" cards side by side, uppercase small headings and the Treat as list were not rebuilt: the dialog
   has its own pop-out window, parse-failure checks and ~15 layout tests, and re-skinning it needs its own session.
2. **Manage columns has no "Treat as"** column: the prototype's Manage columns table does not have one (only Columns and types does).
   Treat as is set in Columns and types.
3. **No drag to reorder** in Manage columns, only the up / down arrows (the subtitle says so). The grip dots are left out rather than shown
   and not working.
4. **Display format list** keeps the app's 10 real formats (Crore, Lakh, Million, ...), the prototype lists 7.
5. egui checkboxes and combo boxes are egui's own look, not the prototype's filled teal tick and arrow; the primary button is the app's
   royal blue in MicroParquet (the prototype shows the teal Pivotry colour).
6. **Treat as only drives the totals row for now.** Pivots, KPI cards and measures still decide "rate" from the column name
   (`summary::is_rate_like_name`). A column the owner marks as Rate % whose name is not rate-like is therefore still summed there. To be
   wired through in the Measures session (M2); until then, name such a column with "rate" or "pct".
