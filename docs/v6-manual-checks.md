# v6 manual checks

What the owner checks by hand in the real app (Windows laptop, 125% scaling), one block per session. Tick each line when it
is checked. Pictures for each session are in the project folder: `pivotry/v6-shots/<session>/` (prototype_*.png are the
prototype, the edition folders are the app; light pictures are checked by Claude, dark ones by the owner).

## F1: one file format (PR 78, merged)
- [ ] A project saved before v6 is refused with "This file was made by an older version of … and can't be opened."
- [ ] A new project saves and opens again with every tab, step and dashboard page.
- [ ] A saved macro (recipe) loads; an old macro file is refused with the same plain message.

## F2: one change path and the step log (PR 79, merged)
- [ ] Ctrl+Z and Ctrl+Y undo and redo a step on Data, a measure on Measures and a dashboard edit on Dashboard.
- [ ] Save, close and reopen a project: undoing still works from where it was, and the step log is kept.

## F3: number units (PR 80, merged)
- [ ] Units Thousand / Lakh / Million / Crore / Billion each show sensible labels on a table, a chart axis and a KPI card.
- [ ] Small values in Crore show enough decimals to tell them apart (no row of "0.00 Cr" for different numbers).

## S1: the new shell (PR 81)
Title bar (Windows):
- [ ] The app opens with no Windows title bar; the top bar is the title bar (about 30 px high).
- [ ] Drag the empty part of the bar to move the window; double-click it to maximise and restore.
- [ ] Minimise, maximise / restore and close work; close still asks about unsaved changes.
- [ ] Maximise covers the screen but not the taskbar; Windows snap (drag to an edge, Win+arrows) works.
- [ ] The window resizes from all four edges and corners when not maximised.
- [ ] On a Mac (if available): the traffic lights sit on the bar's left without covering the logo.

Top bar against the prototype (`pivotry/v6-shots/s1/prototype_2_Data.png`):
- [ ] P logo tile, "Pivotry / name": clicking the logo goes to Home.
- [ ] The name box: click it, type a new name, press Enter: the project and its file are renamed (Esc keeps the old name;
      a name already used in the folder is refused with a message).
- [ ] Saved / Unsaved / Not saved dot changes as you edit and save.
- [ ] Projects ▾ menu (new, open, recent, save) and Save work; Undo / Redo act on the page you are on.
- [ ] Round search box opens the search (Ctrl+K too); Author / Viewer switch; light / dark switch; gear opens settings.
- [ ] Viewer mode hides Projects, Save, Undo and Redo and shows only KPIs, Dashboard and Report in the rail.
- [ ] A narrow window: the search shrinks to its glass, then the name box, then "Pivotry" goes; nothing overlaps.

Rail:
- [ ] 48 px folded, 172 px open (the Navigation toggle on top); hover tips show when folded.
- [ ] The open page has the soft accent fill and a 3 px bar at the rail's left edge.
- [ ] PREPARE / ANALYSE / PRESENT headings when open; Ask AI at the bottom opens the assistant.
- [ ] The Pivots page lists the pivots and "New pivot" builds one; the KPIs page lists the dashboard's KPI cards.

Status bar:
- [ ] "N rows · M cols", Control [column]: value, and the Δ pill (teal ✓ when it matches, amber ⚠ when the total moved, grey
      with filters).
- [ ] "Units: Crore ▾" changes the unit of every money value and the change appears in the step log.
- [ ] "− App 105% +" zooms the whole app; clicking the label opens the zoom menu.
- [ ] "● Messages (n)" opens the last messages.

Logged changes:
- [ ] Rename a tab (double-click its name): Ctrl+Z gives the old name back.
- [ ] Close a tab, change units, decimals or the calendar in Settings: each appears in the step log.

Colours (dark checked by the owner):
- [ ] Light and dark match the prototype's slate colours and the teal (Pivotry) or blue / amber (MicroParquet) accent.
- [ ] MicroParquet: the Classic layout (Settings ▸ Switch to Classic layout) still works and keeps its own title bar.

## S2: the new Home page (PR in progress)
Compare with `pivotry/v6-shots/s2/prototype_Home.png` (prototype) and `app_microparquet_Home*.png` (app); dark ones are yours.
- [ ] Home opens first (and by the logo): head, "Bring data in" pills, Auto-Explore row, recent cards, quick-jump card look like the prototype.
- [ ] New Project starts an empty project; Open Project opens the file picker; both ask about unsaved changes first.
- [ ] Each pill works: CSV / Parquet, Excel, JSON, HTML table, PDF publication, Paste clipboard, Append folder.
- [ ] Stack / merge files, Batch folder converter and CSV → Parquet (direct) open their dialogs from Home.
- [ ] Recent projects: save two projects; both show as cards with size, folder and "just now"; a click opens the project; the open one says "Open" / "Active now".
- [ ] Move or delete a recent project's file: its card says "Missing" and does not open.
- [ ] Open a table: the quick-jump card shows open tables, rows, control total and the Δ vs source pill; Open Pivots / Visuals / Dashboard go there.
- [ ] Auto-Explore is greyed with no table; with a table it builds the dashboard.
- [ ] "Try sample projects" opens three sample cards; a click loads that sample table.
- [ ] "What's new in this version" opens the window; Esc or the cross closes it.
- [ ] Window at 125% scaling and also narrow (about 800 px wide): nothing is cut off or overlapping; cards drop to 2 or 1 across.
- [ ] Known gaps (see docs/v6-s2-decisions.md): no "Import Power BI / JSON Blueprint" button yet; Phosphor icons instead of emoji.


## S3: Settings and Viewer mode (PR in progress)
Compare with `pivotry/v6-shots/s3/prototype_Settings-*.png` and `prototype_Viewer.png` (prototype) and `app_microparquet_*` (app); dark ones are yours.
- [ ] Gear ▸ Settings (or Ctrl+K "Settings") opens the dialog with nine entries in this order: Display, Units, Calendar, As-of date, House colours, Sort lists, Toolbar & panels, Edition, About. Esc or the ✕ closes it.
- [ ] Display: Light / Dark switches at once. "Default app zoom" 100 / 125 (office laptop) / 150 % sets the zoom now and at the next start.
- [ ] Display: untick "Rail starts folded" and "Open the window maximised", close the app, start it again: the rail starts open and the window starts un-maximised. Tick both again.
- [ ] Display: "Design kit…" opens the design kit; (MicroParquet) "Classic layout" switches to the old menus.
- [ ] Units: the list offers Plain, Thousands, Lakh, Millions, Crore, Billions (and Raw). Decimal places 0 to 6. The change shows in every table, and in the step log.
- [ ] Calendar: fiscal year start and week start change at once (no Save button); a Split date step made earlier keeps its own calendar.
- [ ] As-of date: "Change the as-of date…" opens the Model set-up at that step.
- [ ] House colours: your house colours show as squares; "Edit colours…" opens the editor; a colour theme chip changes the chart colours; "Import Power BI theme…" reads a .json.
- [ ] Sort lists: saved lists show as cards; "New list" opens the editor.
- [ ] Toolbar & panels: switch the summary strip, a side-panel tab and a Data button off and on; each takes effect at once.
- [ ] Edition: shows which program this is (cannot be switched; see docs/v6-s3-decisions.md). About: name, version, "works fully offline".
- [ ] Settings at 125% and at a narrow window (about 800 px): the dialog fits, nothing is cut off.
- [ ] Viewer: the top bar shows "Share ▾" in the place of Projects / Save / Undo / Redo; the rail shows only KPIs, Dashboard and Report.
- [ ] Viewer ▸ Share: PDF, PowerPoint and HTML open the Dashboard's export dialog; "Export the numbers to Excel" runs the Excel export.
- [ ] Viewer ▸ Share ▸ "Save a viewer copy of the project" writes "<name> (viewer copy).mpproj" next to the project (refused with a message when the project has unsaved changes). Open that copy: it starts in Viewer mode; switching to Author makes it editable. A project saved by the older version is refused with the "older version" message (format is now 6). "Show the saved file in its folder" opens Explorer on it.
- [ ] Known gaps (see docs/v6-s3-decisions.md): Edition is read-only; only Settings uses the centred prototype dialog frame, other dialogs still have the old one.


## S4: Ctrl+K search (PR in progress)
Compare with `pivotry/v6-shots/s4/prototype_Search*.png` and `app_microparquet_Search*.png`; dark ones are yours.
- [ ] Ctrl+K (or the Search box in the top bar) opens the search centred near the top, with a darker tint over the window; Esc, a click outside, or Ctrl+K again closes it.
- [ ] Type "go to": nine entries, Go to Home, Data, Model, Measures, Pivots, Visuals, KPIs, Dashboard, Report. Up / Down moves, Enter opens the page. Check each lands on the page of the same name.
- [ ] Type "pdf": "Import a table from a PDF..." opens the PDF import. Type "explore" with a table open: Auto-Explore builds the dashboard. Type "what changed": the What's new window opens.
- [ ] Type a few commands you use (filter, sort, pivot, export pdf, units, settings): each is found at the top and runs. A greyed row says why on its right and on hover.
- [ ] Open the Search with nothing typed: the last commands you used come first, then all the others (scroll). Type nonsense: "No matching commands for ...".
- [ ] 125% scaling and a narrow window (about 800 px): the box fits with a margin each side; nothing cut off.
- [ ] Known gaps (see docs/v6-s4-decisions.md): no letter spacing on the group word, no hand-written hints on the right, fields and measures are not searched yet.


## D1: Data ribbon (PR in progress)
Compare with `pivotry/v6-shots/d1/prototype_Ribbon-*.png` (prototype) and `app_microparquet_Ribbon-*.png` (app); dark ones are yours.
- [ ] Data page: two rows under the top bar. Tabs Home, Rows & Columns, Transform, Add Column, Analyse (MicroParquet only; not in Pivotry), View, Share; Filter Bar, Sources, Steps & Column at the right. Click each tab: its buttons show in the row below. The old Data toolbar row is gone.
- [ ] Click a number column's heading, then Transform ▸ Round ▾: pick Round up, 1 decimal place, Apply. The column is rounded away from zero (e.g. 6.255 → 6.3, −2.345 → −2.4), one step "Round up <column> to 1 dp" is added, Ctrl+Z takes it back. With a text column selected, Apply is greyed and says why.
- [ ] Transform ▸ Text → number on a text column of amounts ("1,200"): it becomes numbers (a Set to Number step). Greyed with a reason on a number column.
- [ ] Every working button opens what it says: Open…, Columns & types…, Merge (Join), Stack files…, Batch…, Filter rows…, Sort rows…, Columns…, Group By, Clean line breaks, Split date, Normalise names, fx Calculated Column, IF/ELSE Conditional, Date Parts, SQL Editor, Quick Analytics, Query Dependencies, Chart panel, Send to report, Export table ▾ (both Parquet kinds, CSV, Excel), Export tabs ▾, Copy table, Macros ▾, Python code, Steps & Column.
- [ ] MicroParquet ▸ Analyse: the "MicroParquet only" badge, Treasury & ALM ▾, Loans & credit ▾, Islamic window ▾, Reports ▾, Data checks ▾, Saved tool runs…: each tool opens. Pivotry ▸ View ▸ Quick Analytics ▾ lists the scorecard, MoM variance, top movers, report packs, saved runs.
- [ ] Menus open 4 px under their button; a click outside or Esc closes them. At 125% and in a narrow window (about 800 px) the row scrolls sideways rather than overlapping.
- [ ] Known gaps (see docs/v6-d1-decisions.md): ~25 prototype items are drawn dimmed with "Not in the app yet" (Refresh, Parameters, Append, Keep / remove rows, Use first row as headers, Unpivot, Fill Down, Detect Types, Trim & Clean, UPPERCASE, Check total, Split Column, Column from Examples, Bin / Bucket, Index / Duplicate column, Window / Rank, Python Editor, Advanced Step Editor, Quality / Distribution / Formula Bar, Grid Zoom, Filter Bar, Sources). Tell me which you want built.


## D2: Columns and types, Manage columns (PR in progress)
Compare with `pivotry/v6-shots/d2/prototype_Columns-*.png` (prototype) and `app_microparquet_Columns-*.png` (app); dark ones are yours.
- [ ] Open a CSV or Parquet file, "Columns & types…": there is a new "Treat as" column (Plain / Balance / Rate % / ID / key) after Type. A column named like a rate shows Rate %, an account or code column shows ID / key, a balance column Balance.
- [ ] Set a number column whose name does not say rate (say "Factor_X") to Rate % and apply the schema. With a control column pinned, the totals row shows a weighted average for it, not a sum. Set an ID-like number to Plain: the totals row now sums it. Save the schema as a template and load it: the picks come back.
- [ ] Data ▸ Rows & Columns ▸ Columns… opens Manage columns in the prototype's style: subtitle "n of m kept", Find a column, Keep all, Drop all, Sort A–Z, then the table.
- [ ] Untick two columns, reorder one with the arrows, type a new name in "Rename to" for another, pick a display format, Apply: steps "keep/reorder" then "Rename" appear in the step list; Ctrl+Z takes each back; the formats show on the renamed column.
- [ ] Give two columns the same new name: Apply is greyed and says why on hover.
- [ ] Open an existing Rename step from the step list to edit it: the same dialog opens with the new name filled in; Apply changes just that step.
- [ ] Known gaps (see docs/v6-d2-decisions.md): Columns and types keeps its old frame and layout (only Treat as added); no drag to reorder; Treat as drives the totals row only (pivots, KPIs and measures still guess rate from the name).


## M1: Model page (PR in progress)
Compare with `pivotry/v6-shots/m1/prototype_Model*.png` (prototype) and `app_microparquet_Model*.png` (app); dark ones are yours.
- [ ] Open a project with a data table and two lookups (or open three tables and save them as a project), go to Model. The page shows "Star-Schema Data Model" with "+ New Connection" and "Auto-Layout" on the right, a dotted canvas with one card per table (FACT, LOOKUP, DATE, TABLE badges; key columns highlighted with a key), and the inspector on the right. The old row of Model buttons is gone.
- [ ] Drag a card by its head: it moves and its connectors follow. Auto-Layout puts every card back (lookups left and right, calendar above the fact table).
- [ ] Click a connector line (or its "1→*" pill, or a card under Active Links): "Edit Relationship" opens with its tables and columns. Change the To Column, Save Connection: the link changes; Ctrl+Z (or Undo in the top bar) takes it back. Delete Connection removes it; Undo brings it back. Esc, ✕, Cancel or a click outside closes the dialog.
- [ ] "+ New Connection": pick a lookup (From) and a data table (To) and their key columns, Save. Picking the same table twice says "From and To tables must be different". After a moment the inspector shows the new link's check.
- [ ] Key Uniqueness Check: with a branch code in the data that is not in the branch master, "Unmatched keys in …" shows the count and "(sum …)" of the value column picked in "Open key check…", in amber with ⚠; with none, "0 (sum 0.00) ✓". Each lookup key shows "Unique ✓" or "Duplicates ⚠". Check one sum against Excel.
- [ ] Calendar & As-Of Date: type 31/12/2026 in the as-of box and press Enter: the status bar says "As of 31 Dec 2026". Type 31/13/2026: refused in words, nothing changes. Clear the box and Enter: back to the latest data. Fiscal Year Start ▸ July: the Calendar's fiscal fields change; Undo puts January back. "Calendar set-up…" opens the calendar step.
- [ ] Set-up steps: each line opens its step; "Step-by-step set-up…" opens the first step that needs work.
- [ ] 125% scaling and a narrow window (about 800 px): the header buttons stay right, the inspector scrolls, the canvas scrolls; nothing overlaps.
- [ ] Known gaps (see docs/v6-m1-decisions.md): card places are not saved with the project; cardinality and cross-filter show their one value only; the key icon is not the coloured emoji; "+" is a plain plus.


## D3: Column inspector, Quick Analytics drawer (PR in progress)
Compare with `pivotry/v6-shots/d3/prototype_inspector*.png` / `prototype_drawer*.png` (prototype) and `app_microparquet_inspector*.png` / `app_microparquet_drawer*.png` (app); dark ones are yours.
- [ ] Open a table, click a number column's heading, open the side panel (Steps & Column). The switch shows "Steps (n)" and "Column" only. The Column tab shows SELECTED COLUMN, the name, a type badge (Int64, Float64, String ...), "Treat this column as" (Plain / Balance / Rate % with a weight list), Distinct and Nulls tiles ("0 (0%)"), Numeric Profile (Sum, Mean, Min, Max) and Quick Actions.
- [ ] Check Sum, Mean, Min, Max and Distinct against Excel for one column (they follow the Units setting; set Units to Plain to see every digit). Click a text column: Distinct and Nulls show, no numeric profile; the most frequent values are listed.
- [ ] Pick "Rate %" for a number column and choose its weight: the totals row shows a weighted average; Ctrl+Z puts it back. Pick Plain or Balance: it sums again.
- [ ] Sort Ascending / Descending sort the table by that column. Remove Column drops it (one step, Ctrl+Z brings it back). Try it on the control column: it refuses in words and nothing changes.
- [ ] Press the lightning "Quick Analytics" button (View tab; Ctrl+K "Quick Analytics"). A 460 px drawer slides over the right: Nulls / Dupes, Skew, Outliers (>2σ), Data checks, Top 5 Contributors, Benford's Law first-digit check. Esc, the cross, or a click on the dimmed page closes it.
- [ ] Check against Excel: empty cells and exact duplicate rows of the whole table; the Top 5 (names added up per counterparty, each as a share of the column total); the first digit counts (Benford) for one amount column; the outliers (values above mean + 2 standard deviations).
- [ ] In the drawer: Data-quality scorecard, Dirty-data auditor (MicroParquet only) and Month-on-month variance each open their tool; the drawer closes.
- [ ] A table with no number column: the drawer says so in words.
- [ ] Known gaps (see docs/v6-d3-decisions.md): the scorecard and auditor buttons say "Run", they do not show a score (the prototype's 96 / 100 is made up); numbers follow Units where the prototype shows plain numbers; no letter spacing on the small uppercase headings; the SQL, Chart and Analytics tabs of the side panel join the switch only while open.

## M2: Measures page (PR in progress)
Compare with `pivotry/v6-shots/m2/prototype_Measures*.png` (prototype) and `app_microparquet_Measures*.png` (app); dark ones are yours.
- [ ] Open a project with a data table and two or three formula measures, go to Measures. Left: "Measures (N)", "+ New", the search box and one card per measure with its value on the right and "folder · presets" under it. Right: the card with name, folder, live value, formula, Format / Decimals / Scale Unit, Kind of value, presets and targets.
- [ ] Check one value against Excel: a SUM(Balance) measure set to currency, Auto shows the total in the status bar's unit (switch Units: to Crore, the list follows). Percent shows the stored rate with % (9.5 stays 9.50%).
- [ ] Make a measure Stock, Across dates: Average balance, Save, on a file with several report dates. The value is the daily totals added up and divided by the number of dates (check in Excel with a pivot by date). Closing balance gives the last date's total. A WAVG or DIVIDE formula set to Average is refused with a plain message.
- [ ] "How is this worked out?" shows the formula, the rows read, each part and, for an average, "Divided by the N dates". "▶ Test live" puts the draft's value in Live Evaluated Value without saving. Ctrl+Z after Save takes the change back.
- [ ] Targets: Green 2000000000, Amber 1750000000 (higher is better), Save; Send to ▾ Dashboard KPI card colours the card by that band. Green 8, Amber 8.8 is read as lower is better.
- [ ] Ctrl+K: type a measure's name: it is listed as MEASURE with its folder; Enter opens it on the Measures page. Type a column of another open table: FIELD "table · column"; Enter opens that table with the column picked.
- [ ] "Treat as": in Columns and types mark a column with a plain name (say "Pricing") as Rate % and another as Balance, Apply. In the Pivot Builder and on the Visuals shelves, adding Pricing to Values gives a weighted average by that balance column; a dashboard quick KPI card on it does the same. Mark a rate-like name as Plain: it is summed.
- [ ] 125% scaling and a narrow window (about 800 px): the list and the card scroll; nothing runs off the window.
- [ ] Projects saved before this build are refused as "made by an older version" (file format 7). Known gaps (see docs/v6-m2-decisions.md): Save / Delete / explain / Send to buttons under the card (prototype edits live), "+" plain plus, "36,182.25 M" with a space, format settings not yet used by KPI cards and pivots.

## M3: Pivots page (PR in progress)
Compare with `pivotry/v6-shots/m3/prototype_Pivots*.png` (prototype) and `app_microparquet_Pivots*.png` (app); dark ones are yours.
- [ ] Open a file, build a pivot (Data ▸ Pivot, Rows Region and Segment, Columns Product, Values Balance) and go to Pivots in the rail. The 40 px toolbar has the layout switch, "Totals: On", and on the right "Promote to Chart", "Send to Dashboard", "Send to Report", "Copy Table", "Sort lists…", "Export ▾". Under it the pivot's card with its name, the tab bar (one tab per pivot, "+ New Pivot") and the inspector on the right.
- [ ] Compact (Nested) shows one "Row Labels" column with each group's subtotal on its own line and the children indented; Tabular (Side by side) shows one column per Rows field. Switch both ways: the numbers do not change, only the shape. Ctrl+Z undoes the switch.
- [ ] "Totals: On" turns the Grand total row and the Total column off and on together; check the Grand total against Excel (sum of the whole column).
- [ ] Inspector: hover a field: R C F V buttons show. R or C adds it to Rows or Columns (a field is in one of them, so it moves), V adds it to Values (a rate such as Rate_Pct becomes a balance-weighted average, never a plain sum), F opens the pivot dialog on that filter's value list. The × on a chip removes it. Removing the last Values field, or all Rows and Columns, is refused with a plain message. Each change can be undone and is in the step log.
- [ ] Click a Values or Filters chip: the pivot dialog opens on that pivot (change the aggregation, weight, filter values there).
- [ ] "Sort lists…" opens the custom sort lists (for example 0-30D, 31-90D, 91-180D). Tick a list for a Rows field in the pivot dialog: the rows follow the list, not A–Z.
- [ ] Export ▾: Excel workbook, CSV, Parquet, PDF report and PowerPoint slide each open their usual save dialog for this pivot. Copy Table pastes into Excel with the same numbers.
- [ ] Send to Dashboard and Send to Report put this pivot on the dashboard's current page and in the report. Promote to Chart opens the chart studio on the pivot.
- [ ] Click another tab in the tab bar: the page shows that pivot and stays on Pivots. The × on a tab closes the pivot. "+ New Pivot" opens the pivot dialog on the first table.
- [ ] Viewer mode: no inspector, buttons that change things are greyed with the reason.
- [ ] 125% scaling and a narrow window (about 800 px): the toolbar, the matrix and the inspector do not overlap.
- [ ] Known gaps (see docs/v6-m3-decisions.md): no Outline layout, Totals at Top/Bottom, Expand / Collapse All, Repeat Labels, Data Bars, Heatmap or Sparklines (the engine has none of them); no drag from the field list to the wells; the matrix is the app's own grid (row numbers, its own cell look); the field list has the pivot's source table only (linked tables' fields are added in the pivot dialog); the measure format settings (M2) are not yet used by pivots.

## D4: PDF import page (PR in progress)
Compare with `pivotry/v6-shots/d4/prototype_PDF-import*.png` (prototype) and `app_microparquet_PDF-import*.png` (app); dark ones are yours.
- [ ] Ctrl+K "Import PDF" (or the Data ribbon) opens one big page over the app: header with "PDF Import", the file name, "Page n of m", the four modes, − 100% +, Auto-Detect Guides, Pop out page, Save recipe, Load Table into Data Studio, ✕. Left: SAVED RECIPES; middle: the page; right: Live Extracted Table Preview and Extraction Quality Checks.
- [ ] Open a Bangladesh Bank report a built-in recipe reads (e.g. the monthly domestic borrowing report): it opens on the table's page with the table banded, the table on the right, and the checks say "Periods read from the page: …". Load Table into Data Studio opens it as a tab; compare 3 numbers with the PDF.
- [ ] Open a PDF no recipe reads: the checks say "No saved recipe read this file: n tried" (point at it to see each reason). Draw a box round a table: guides appear numbered; the table and "Guides at: …" update live. Drag a guide: the preview follows.
- [ ] Lines & edges: drag the box's edges, split / join / leave out rows. Picked values: click a number in "Table to pick from", then its row name and column heading; the check says the period read and its period_date (dd/mm/yyyy). Values from sentences: click a sentence, then the number.
- [ ] Save recipe: the page stays open and the recipe shows under SAVED RECIPES. Close, open next issue of the same report: the recipe reads it with no marking. Edit recipes… renames and deletes.
- [ ] Pop out page opens the page in its own window; marking there updates the table on the right. − / + zoom 70% to 150%.
- [ ] Esc closes the recipes list first, then the page; a click on the dimmed backdrop does nothing (on purpose, so a marking is not lost).
- [ ] 125% scaling: nothing runs off the page; a landscape PDF scrolls sideways at 100% (zoom to 70% to see it whole).
- [ ] Known gaps (see docs/v6-d4-decisions.md): page arrows at the foot of the page, no "Sum matches PDF footer" check, extra Inspect layout… and settings card, no backdrop blur.


## D5: Data ▸ Share menu (PR in progress)
Compare with `pivotry/v6-shots/d5/prototype_Share-*.png` (prototype) and `app_microparquet_Share-*.png` (app); dark ones are yours.
- [ ] Data ▸ Share: Export table ▾, Export tabs ▾, Copy table, Macros ▾, Python code. Export table ▾ lists Parquet archive (Zstd), Parquet Power BI (Snappy), CSV, Excel (MicroParquet also CL-1 workbook). Each opens its save box; open the file: numbers equal the grid.
- [ ] Export tabs ▾ ▸ "Excel workbook, a sheet per tab": the dialog says "Export tabs to an Excel workbook", all tabs ticked, one "Export Excel…" button. Untick all: the button is greyed. Open the workbook: a sheet per ticked tab.
- [ ] Export tabs ▾ ▸ "PDF report of the open tabs": the dialog says "…to a PDF report" and has "Totals row in PDF"; Export PDF… then asks title, orientation, page size.
- [ ] Export tabs ▾ ▸ "Split export…" opens the split dialog as before.
- [ ] Copy table: paste into Excel; the status bar says how many rows were copied (a table longer than the page says "Copied n of the table's m rows").
- [ ] Viewer mode: exports and Copy are not offered as edits (they still work where they only read).
- [ ] Known gaps (docs/v6-d5-decisions.md): save box and checks before each export (the prototype downloads at once), Copy takes the page's rows, Macros ▾ stays until E2.

## V1: Visuals page (PR in progress)
Compare with `pivotry/v6-shots/v1/prototype_Visuals*.png` (prototype) and `app_microparquet_Visuals*.png` (app); dark ones are yours.
- [ ] Open a file and go to Visuals in the rail. With no visual yet, "+ New Visual" makes one: a column chart of the first text column by the first balance column. The 40 px toolbar, the card (title, one-line description, chart), the tab bar at the bottom and the inspector (Build, Format, Analytics) on the right are there; no tab strip or ribbon above.
- [ ] Check one bar against Excel: the sum of that group's balances over every row of the file.
- [ ] Build: hover a field: X, Y1 and Y2 show. X adds a drill level (chips "1. Region", "2. Segment"; × removes one). Y1 replaces the Left Y value; a rate field (for example Rate_Pct) becomes WAVG, weighted by the balance column, never a plain sum. Y2 makes the chart a Combo.
- [ ] Combo: bars for the Left Y and, under them, a line panel for the Right Y on the same categories (the app has no second axis). Check one rate point against Excel: SUMPRODUCT(balance, rate) / SUM(balance) for that group. "Clear" removes the Right Y.
- [ ] Chart types: Column, Bar, Line, Donut, Waterfall draw; Treemap and Bullet are greyed with the reason. "Table" opens Pivots. "More charts…" opens the gallery and a card picked there changes this visual.
- [ ] Toolbar: Sort ▼/▲ flips the order of the bars; "Top 3 + Other" and "Top 5 + Other" fold the rest into Other; Show Data Table opens the table under the chart. ↑ goes up a drill level; with ↓ on, a click on a bar drills into it; right-click a bar: its name, Drill down, Show rows.
- [ ] Analytics: Reference Line Average draws the mean of the bars; Target with a number draws that line; Trend draws a dashed straight line through the bars; Forecast (needs a date on X) adds the periods typed; Point Callout puts the text on the largest bar.
- [ ] Format: units (Auto, K, L, M, Cr, B), Data Labels on/off, highlight one category, colour per category (swatch opens the colour picker), Reset All.
- [ ] Export ▾: Interactive HTML, Excel, PowerPoint and Chart book save as before (PNG greyed). Copy JSON, Send to Dashboard, Send to Report work. Pop out opens the visual in its own window; closing it brings it back.
- [ ] Every change above can be undone with Ctrl+Z on Visuals and is in the step log. Save, close and reopen the project: the visuals, their sort, average line and trend are back. (Projects are now version 8: older ones are refused.)
- [ ] Viewer mode: no inspector; buttons that change a visual say Viewer mode is read-only.
- [ ] Data ribbon ▸ View: "Chart this result" and "Open saved chart" (and in MicroParquet "Analytics panel") now live here (they were in the old Visuals toolbar).
- [ ] Known gaps (see docs/v6-v1-decisions.md): Combo is two linked panels, no Style Preset, ⇊ and ⑂ greyed, trend is a straight line (not a moving average), average line is the app's thin grey line, one colour per series, no PNG export, no drag and drop, field list is the visual's own table only.

## V3: KPIs page (PR in progress)
Compare with `pivotry/v6-shots/v3/prototype_KPIs*.png` (prototype) and `app_microparquet_KPIs*.png` (app); dark ones are yours.
- [ ] Open a plain file (no project). KPIs page: toolbar "KPI cards", "+ KPI from a column…" and "+ New KPI card", empty canvas with the hint. Press "+ KPI from a column…": pick Balance, "Closing balance (stock)", Add card. The card shows the balance; compare it with the grid's total.
- [ ] Pick a rate column: "Weighted average by <balance column>" is offered first and is the same number as the status bar. A column of text offers Count and Distinct count.
- [ ] Click a card: its ring and the inspector follow. Change the Title: the card, the Dashboard page and an export show the new title. Ctrl+Z undoes it.
- [ ] Red / amber / green ▸ "Custom for this card": type a target, pick the good direction, set the margins. The dot is green, amber or red as the number sits; the words under the select say the bands. Try an amber margin smaller than the green one: it is refused in words.
- [ ] A measure with a red / amber / green set on the Measures page: on the card pick the measure, then "From the measure's targets": same colours as on the Measures page. A measure without one says so.
- [ ] Number format ▸ Crore / Lakh / Millions: the number changes unit, a typed target keeps its meaning (the colour does not jump).
- [ ] With a project that has the model calendar: "Compare with" ▸ Last month shows the change and "vs last month"; Sparkline shows the last 12 periods; a month with no number is a gap, never zero.
- [ ] Send to Dashboard opens the Dashboard page on the card. Send to Report adds a KPI strip of the named-measure cards to the report; cards from columns are listed as left out.
- [ ] Viewer mode: no inspector and no "+" buttons; the page only shows the cards.
- [ ] 125% scaling and a narrow window (about 800 px): the cards stay three across, a long number gets smaller instead of being cut, nothing overlaps the inspector.
- [ ] Known gaps (see docs/v6-v3-decisions.md): no sparkline on a card made from a column, 12 not 6 months, no Bold mono, the unit has a space ("36,182.25 M"), extra Custom fields (direction, target, margins), no backdrop blur, no delete (use the Dashboard page), format settings of M2 not used yet.


## V2: chart labels never overlap (PR in progress)
Compare with `pivotry/v6-shots/v2/compare_*.png` (prototype above, app below); dark ones are yours.
- [ ] Visuals: a new visual of a balance column in Millions. Every bar's value says its unit ("6,891.0M", one decimal, more only when the smallest bar needs two significant figures) and the value axis says it too ("8,000M"; 0 stays "0"). Switch Format ▸ units to Crore and Lakh: "58.3 Cr", "3.0 L" (with a space, as the prototype); K, M and B have none.
- [ ] Visuals at 1536 × 864 (125%): the chart's text is bigger than before and grows with the card as the prototype's does; values are semibold. Make the window narrow: the text goes back to its normal size, never smaller.
- [ ] Put a column with long names on X (for example a product name): the names are cut with "…" to the width of their bar, level, never angled or on two lines; point to a bar: the tooltip has the full name. With very many bars only every second (third…) name is written, so none touch (the chart side panel then offers "Switch to horizontal bars").
- [ ] Data labels ▸ All on a crowded chart: no two values touch. A value that has no room above its column sits inside the top of the column in white; a line's value tries above, below, right, then left of its point. Values that still have no room are left out and the chart says "N labels hidden to avoid overlap · point to a bar for its value".
- [ ] Export the same chart to PDF: names, values, ticks and the note are the same as on screen. Export to PowerPoint and open it in PowerPoint: names cut with "…" (Edit Data still has the full names), the value axis in round steps with "M" after each number, every n-th name when there are very many.
- [ ] Known gaps (see docs/v6-v2-decisions.md): category names and ticks are 10 pt, not 10.5; no white halo behind values; the HTML page lets ECharts cut names itself; Excel can't cut names (it writes every n-th); bars keep the app's width.
## V4: Send to Dashboard / Report (PR in progress)
1. Visuals: pick a chart, press **Send to Dashboard**. The Dashboard page opens with the new tile selected and the status line says "Sent '…' to the dashboard". Ctrl+Z takes the tile away in one step.
2. Visuals: **Send to Report** opens the Report page with a new chart block selected. Send a second one: it is added after the selected block.
3. Pivots: **Send to Dashboard** and **Send to Report** do the same for the pivot (table tile / table block).
4. More charts (extended studio): "Add to dashboard" and "Add to report" now also open the page they went to.
5. Refusals: in Viewer mode, or for a saved chart that names no table, the page stays where it is, the status line says why, and the undo list and step log get no new line.
6. KPIs: select one card, press **Send to Report**: the strip holds only that card's measure. With none selected it holds every named measure and says which cards it left out. **Send to Dashboard** opens the Dashboard on the selected card.

## R1: Report studio (PR in progress)
Compare with `pivotry/v6-shots/r1/compare_Report.png` (prototype above, app below); the dark one is yours.
- [ ] Report page: toolbar A4/Letter, Portrait/Landscape, Logo…, Live/Frozen, Watermark, + / Insert Block. Switch paper and orientation: the page changes size; Export PDF gives the same paper.
- [ ] Point to a block: the grip on the left and the small / ⧉ ✕ toolbar on the right. Duplicate, then delete: each is one Ctrl+Z. Drag the grip beside another block: they share the line.
- [ ] Press "/" (or type "/" in an empty block): the menu lists Heading 1, Paragraph, Callout, KPI Strip, 2 Columns, Live Table, Sign-Off, Page Break, Chart. Add a Callout and a Sign-Off and fill them in.
- [ ] In a paragraph type `**12%**` and `_last month_`: click off the block, they show bold and slanted; Export PDF shows them the same way.
- [ ] Watermark ▸ Draft and Confidential: the word lies across the page and the PDF.
- [ ] Frozen: the header says "Frozen snapshot · <time>". Change the data: the report's numbers stay. Save, reopen: still frozen. Live brings the new numbers back.
- [ ] A table block ▸ Unit ▸ Millions: the page and the PDF show the same cells in Millions with the unit in the heading.
- [ ] Viewer mode: no inspector, no grip or toolbar, nothing can be changed.
- [ ] Known gaps (see docs/v6-r1-decisions.md): Phosphor icons, brand-tinted callout, slanted italic, links not clickable in the PDF, Burst PDF and Preflight wait for R2, header right wording, KPI strip values not in the app unit.

## B1: Dashboard studio (PR in progress)
Compare with `pivotry/v6-shots/b1/compare_*.png` (prototype above, app below); dark ones are yours.
- [ ] Dashboard page: bar with "+ Filter", bookmarks, "+ Bookmark", 16:9 / 16:10 / 4:3, layout select, Templates, Auto-Explore, Export, Present. A new dashboard starts on the 12-column grid.
- [ ] Drag a card's bottom-right corner: it grows in whole columns and 8 px steps; the Card Inspector's "7/12 · 250px" and its two sliders follow. Ctrl+Z undoes the drag in one step.
- [ ] Drag a card by its title onto another: they swap places in the order. Point to a card: Immune, Focus and ✕ appear. Make one Immune, pick a filter value: that card keeps its number. Focus shows the card alone; Esc goes back.
- [ ] Layout select ▸ Free: cards keep their places; "Allow overlap" appears in the same select. Back to 12-column grid: cards in order of their place.
- [ ] Templates ▸ Executive (and Scorecard, Trend, Blank): a new page is added, the other pages stay.
- [ ] Auto-Explore on an open table: the preview shows 4 numbers and the bar strips; "Add as a dashboard page" adds pages and does not wipe the dashboard.
- [ ] "+ Bookmark" saves the view (name "Custom ALCO View 1"); pick it again after changing filters: the filters come back.
- [ ] Present: no inspector, no bar; Esc leaves. Viewer mode: nothing can be moved or resized.
- [ ] Save, close, reopen: widths, heights, Immune and the grid layout are kept. A project from before this build is refused with the usual message (format is now 10).
- [ ] Known gaps (see docs/v6-b1-decisions.md): Phosphor icons, mono SemiBold, KPI second line, KPI number shrinks on narrow cards, card buttons appear only on hover, narrative {{tokens}} not worked out.

## B2: Dashboard exports (PR in progress)
Shot: `pivotry/v6-shots/b2/app_microparquet_Export-menu.png` (menu wording was matched in B1).
- [ ] Dashboard ▸ Export ▾: Excel (one sheet per tile) and Export JSON blueprint are live. Import JSON blueprint is still dimmed.
- [ ] Excel: save, open in Excel. First sheet "Contents" lists every tile; each chart, pivot and KPI card has its own sheet. Numbers are numbers (not text) in stored units (BDT, not Crore); a missing value is an empty cell, never 0. The Contents sheet says the as-of date.
- [ ] Two tiles with the same title get sheets "Name" and "Name (2)". A picture tile is listed on Contents as "Picture: no numbers".
- [ ] Filters you picked on the page are in force in the Excel numbers.
- [ ] JSON: opens in a text editor; has "kind": "pivotry-dashboard-blueprint", pages, tiles, places. No numbers and no design pictures.
- [ ] Viewer mode ▸ Share ▾ ▸ "Export the numbers to Excel" opens the same dashboard Excel dialog (it no longer exports data tabs).
- [ ] Known gaps (docs/v6-b2-decisions.md): no JSON import, no display unit or number format in Excel.

## R2: Report Preflight Check and Burst PDF (PR in progress)
Shots: `pivotry/v6-shots/r2/compare_Preflight.png`, `app_microparquet_Burst.png` (+ dark).
- [ ] Report page: "Preflight Check" and "Burst PDF" are no longer greyed. Preflight opens "Preflight Audit Check" with 6 lines; Close and ✕ and Esc close it.
- [ ] Preflight on a report with a sign-off block: "Executive Sign-Off Block: Present". Delete the sign-off: it says "Missing". Type {{nothing}} in a text block: the tokens line names it.
- [ ] Control line equals the status bar: change the table with a step so the control total moves (no filter): CHECK with the change; with a filter on: "differs by design".
- [ ] "Proceed to Burst PDF" opens the Burst dialog. Pick a column (branch) and a folder, "Make PDFs": a status line "Burst PDF: N file(s) written", one PDF per branch named "<title> - <branch>.pdf".
- [ ] Open two PDFs: the header says the branch; the numbers (tokens, table rows) are that branch only. Add the totals by hand: they equal the whole table.
- [ ] Run Burst PDF again into the same folder: nothing is replaced; the status line lists each file as already there.
- [ ] A report with a pivot table or a chart: Burst PDF says why it can't (status line), nothing is written. A Frozen report: same.
- [ ] A column with blank cells, or an account-number column (over 200 values): the job fails with a plain message and writes nothing.
- [ ] Viewer mode: Preflight and Burst PDF still work (they change nothing in the report).
- [ ] Known gaps (docs/v6-r2-decisions.md): no pivot or chart in a burst, new Burst dialog (prototype just prints), colours are the edition's.

## E1: Step language (PR in progress)
Shot: `pivotry/v6-shots/e1/app_microparquet_Steps.png`. Full guide: `docs/v6-step-guide.md` (made from the code).
- [ ] Data page ▸ side panel ▸ Steps: under each step's name is its written form in small mono text, e.g. `Table.Round(Prev, "Balance", 2)`. A long line ends in "…"; pointing at it shows the whole line.
- [ ] Round, Round up and Round down (Transform ▸ Round) show `Table.Round`, `Table.RoundUp`, `Table.RoundDown` with the column and places you picked.
- [ ] Turn a step off (eye button): its line ends with `off = true`. Turn it on: that goes away.
- [ ] A filter, a sort, a pivot and an SQL step each show a line that names the columns and values you chose (nothing is lost; only defaults are left out).
- [ ] Pivotry: open a project with a banking step: it still says "Unavailable step (needs the Banking add-on)".
- [ ] Read docs/v6-step-guide.md: is the wording and are the command names (Table.Filter, Table.Pivot, Bank.RateShock …) what you want? E2's editor will use these names.

## E2: Step log editor, recipe files, batch with a recipe (PR in progress)
Shot: `pivotry/v6-shots/e2/app_microparquet_StepLog.png` (+ dark). Choices and gaps: docs/v6-e2-decisions.md.
- [ ] Data ▸ View ▸ "Advanced Step Editor" (no longer greyed) and Ctrl+K "Advanced step editor" open the full-screen editor. ✕, Esc, or a click outside close it.
- [ ] Left list: All, Data, Model … Report with counts. All shows each open table's steps under `Data.Table("name")`, then every change as grey notes `// #n · page · time · who`. Model shows only Model's changes.
- [ ] ✓ Check: green line and a Page/Steps table, then "<table>: <control> total after step #n: X (matches the file / the file has Y)". The total equals the status bar.
- [ ] Type a wrong column into a step, ✓ Check: red line "Stopped at step N (line L, Table.…): Column '…' does not exist". Nothing is changed.
- [ ] Change a step (e.g. Round 2 → 0), Apply changes: the editor closes, the table rebuilds, Undo takes it back, the step log has one line.
- [ ] With unapplied changes, clicking another page or outside the dialog is refused (message / stays open).
- [ ] Export log → a .mplog (Pivotry .pivlog) file; Import log on another project: its steps land on the open table; Check, then Apply.
- [ ] Audit CSV opens in Excel: No, Page, When, Who, Step; a change with a comma stays in one cell.
- [ ] Replay on another file… ▸ Choose file…: next month's CSV with the same columns opens as a new tab with the same steps. A file missing a column: red line naming the step; no tab opens.
- [ ] Helper: click a snippet inserts it at the cursor; click a column chip inserts "Column". Hide closes it; ? Helper brings it back. Drag both splitters.
- [ ] Data ▸ Share ▸ Macros: Save steps as a macro writes a .mplog/.pivlog recipe (open it in Notepad: readable steps). Load macro on this tab / into a new tab reads it back (control column and file types too). An old .mpq.json is refused with a plain message.
- [ ] Batch folder converter ▸ "Recipe (optional)…": pick a recipe, convert a folder: every Parquet has the recipe's steps applied; batch_log.csv rows are after the steps. A file where a step can't run is an ERROR row naming the step, and no file is written for it.
- [ ] Headless: `--headless --macro-file x.mplog --input file.csv --export-parquet out.parquet` runs the recipe.
- [ ] Known gaps: Paste button greyed (use Ctrl+V), replay is one table (not other pages), no Check.Total, no autocomplete.

## E3 + E5: Editor suggestions, Guide and snippets for each page (PR in progress)
Shot: `pivotry/v6-shots/e3/app_microparquet_Autocomplete.png` (+ dark). Choices and gaps: docs/v6-e3-decisions.md.
- [ ] Advanced Step Editor: click at the end of a line and type `Table.Ro`: a "Suggestions" box (up to 6) opens at the editor's top left. Down/Up move, Tab or Enter put the chosen one in, a click does the same. Esc closes the box (a second Esc closes the editor).
- [ ] At the start of a line the box offers commands (`Table.Round`, …); inside an argument (after `Prev, `) it offers column names first, in quotes (`"Balance"`). Inside a "quoted" text it offers column names without quotes. In a `//` note nothing is offered.
- [ ] Point at a command in the text: a tip shows its guide (syntax, each argument, example, errors), the same words as the Guide.
- [ ] Reference panel: Snippets | Guide buttons beside Hide. Snippets lists every command of the page (click inserts the example); both columns scroll. Guide: commands on the left, click one: its full guide on the right; none chosen shows "How every command is written".
- [ ] Pick the Model (or any page except Data) in the left list: the panel says that page has no commands yet and its changes are notes.
- [ ] Pivotry: the list has only the 16 Pivotry commands (no `Bank.…`).
- [ ] Known gaps: the box stays at the prototype's fixed place, not at the cursor; other pages have no commands to show.

## E4: Full-screen SQL editor (PR in progress)
Shot: `pivotry/v6-shots/e4/app_microparquet_SqlEditor.png` (+ dark). Choices and gaps: docs/v6-e4-decisions.md.
- [ ] Data ▸ View ▸ "SQL Editor" (and Ctrl+K "Full-screen SQL editor") opens the full-screen editor with the table's query. ✕ or Esc closes it; the query is still in the right-panel SQL tab (Data ▸ View ▸ "SQL panel", the old panel, kept).
- [ ] Type `SELECT Branch, SUM(Balance) AS Total FROM self GROUP BY Branch`, ▶ Run Query (or Ctrl+Enter): the right side shows the rows, with commas, and "Executed in N ms · N rows returned". A result over 200 rows says "first 200 shown".
- [ ] A wrong column name: a red box names it; nothing changes. An empty editor: "Type a query first".
- [ ] Save as Step: the open table gets a SQL step (look in the Steps panel and the step log); Undo takes it back. Open Result in New Tab: a new tab opens with the query as its last step.
- [ ] Snippets (bottom left) are made from your table's columns; a click inserts at the cursor. "Tables and columns" shows `self` and its columns; a click inserts "Column".
- [ ] Tidy / Format: keywords go to capitals, but text in 'quotes' and "column names" is not changed. Import .sql reads a file; Export .sql writes one.
- [ ] Compare with the prototype's SQL editor (Data ▸ View ▸ SQL Editor): toolbar order, badge, colours, result pane.
- [ ] Known gaps: only the open table (`self`), no suggestions box, title says Polars (prototype says DuckDB), no "Reconciled" in the result line.

## P1: Python pack (PR in progress)
No screen yet (the Python editor comes in P2). Choices and gaps: docs/v6-p1-decisions.md.
- [ ] GitHub ▸ Actions ▸ "Build Pivotry Python pack" ▸ Run workflow: it ends green and gives the artifact `Pivotry-Python-Pack-win64`. Note the zip size (plan: about 120 MB) and the "embeddable zip sha256" line in the log; put that hash in the workflow so the build checks it.
- [ ] On the office laptop: unpack the zip next to `Pivotry.exe` so that `pivotry_data\python\python.exe` exists. Double-click `python.exe` (or run `pivotry_data\python\python.exe -I -c "import numpy, pandas; print('ok')"` in a terminal): it must start without SmartScreen blocking it. Tell the owner/IT result: this decides the rest of Phase 7.
- [ ] Time that command: Python start with 2 libraries imported (plan: about 1 to 2 seconds).

## P2: Python editor, Python step; old SQL side panel removed (PR in progress)
Shot: `pivotry/v6-shots/p2/PythonEditor.png` (+ dark). Choices and gaps: docs/v6-p2-decisions.md. Needs the Python pack unpacked (P1).
- [ ] Data ▸ View ▸ "Python Editor" (and Ctrl+K "Full-screen Python editor") opens the full-screen editor with a starter script. ✕ or Esc closes it; the script is still there when you open it again (until the app closes).
- [ ] Move the `python` folder away and open the editor: one red line says Python is not installed and where to unpack it; every other page still works. Put it back.
- [ ] ▶ Run Script (or Ctrl+Enter) on a real file: the first run takes a second or two; the right side shows the rows ("Ran in N ms · N rows returned") and, under them, "Printed output" with what `print(...)` wrote. While it runs the button reads "■ Cancel"; a script with `import time; time.sleep(60)` stops at once on Cancel and says so.
- [ ] A mistake (e.g. `y = nope` on line 2): the red box says "Python stopped at line 2 of the script: NameError: …"; nothing changes.
- [ ] Save as Step: the open table gets a "Python script: …" step (Steps panel, step log, totals in the status bar); Undo takes it back. Save the project, close, open again: the step is there and the table is the same.
- [ ] Snippets (bottom left) are made from your columns; a click inserts at the cursor. Import .py / Export .py read and write a file. Tidy / Format removes spaces at line ends.
- [ ] The old right-panel SQL tab is gone: Data ▸ View has no "SQL panel" button, Settings ▸ Toolbar & panels has no SQL tab, and the side panel has Steps / Column / Chart only. SQL is in Data ▸ View ▸ SQL Editor.
- [ ] A project saved before this build (version 10) is refused with the plain "older version" message (format is now 11).
- [ ] Known gaps: a Python step reads only its own table (`pivotry.table()`), the printed-output box is new (not in the prototype), Paste greyed as in the other editors.

## G1: working Paste button (step log, SQL and Python editors)
- [ ] Copy some text anywhere (Notepad), open an editor (Data ▸ View ▸ SQL Editor, Python Editor, or the step log) and click Paste: the text goes in at the cursor. Click in the middle of a line first to check the position.
- [ ] Clear the clipboard (or copy a file in Explorer, not text) and press Paste: the editor shows "The clipboard has no text to paste…" and nothing changes.
- [ ] If Windows or a company policy blocks clipboard access, Paste says so in plain words and Ctrl+V in the editor still works.
- [ ] Both Pivotry and MicroParquet: Paste is no longer greyed. Copy still copies the whole text.

## G2: SQL and Python read every table linked in the Model
Shot: `pivotry/v6-shots/g2/SqlEditor-linked.png` (+ dark). Choices and gaps: docs/v6-g2-decisions.md.
- [ ] Open a project with two tables linked in Model (for example Accounts → Branch master). Open the SQL editor on Accounts: the ready line says linked tables are read by their tab names; "Tables and columns" lists `self` and `"Branch master"` with its columns; a snippet "Read linked table Branch master" is offered.
- [ ] Run `SELECT m."Branch Name", SUM(s.Balance) AS Total FROM self s JOIN "Branch master" m ON s.Brcode = m.Brcode GROUP BY 1`: the totals match a pivot of the same numbers. Save as Step: the step line ends "· reads Branch master".
- [ ] Python editor on Accounts: `m = pivotry.table("Branch master")` then `df = df.join(m, on="Brcode")` runs and Save as Step keeps it. `pivotry.table("Nope")` stops with "There is no table called "Nope" here" and lists the linked names.
- [ ] Save, close and open the project: the steps run the same (format is now 12; a version 11 file is refused with the "older version" message).
- [ ] Rename the Branch master tab: Accounts stops with "there is no table called 'Branch master' in this project's model…" (it never reads another table). Rename it back: Accounts works again.
- [ ] Point Branch master at a file without one of its columns (next month's file with a column dropped): Accounts says the table "has changed since this step was saved" and names the column.
- [ ] Step log ▸ Replay on another file, with the project open: an SQL step that reads Branch master still reads the project's Branch master (only the open table's file changes). Share ▸ Python export of such a table says it can't follow links between tabs.

## G3a: Model and Measures as written steps; Trim, UPPERCASE, formula column, Check total
Shot: `pivotry/v6-shots/g3a/StepLog-Model.png` (+ dark). Choices and gaps: docs/v6-g3a-decisions.md.
- [ ] Open a project with a link and two formula measures. Data ▸ View ▸ Advanced Step Editor ▸ Model: the page shows `Model.Link("…", "…", keys = […])`, `Model.AsOf(…)` and (with a calendar) `Model.Calendar(year_starts = …, week_starts = …)`, then the change notes. Measures shows `Measure.Add(…)` per formula measure.
- [ ] On Model, change `Model.AsOf("latest")` to a D/M/Y date and press ✓ Check: "Model: n link(s), as-of … read back and pass their checks". Apply changes: the Model page shows that as-of date; one Undo takes it back; the step log has "Change the model in the step log editor".
- [ ] On Model, type a key column the lookup does not have and press Check: refused with the Edit Relationship dialog's words. Type a `Measure.…` line on the Model page: refused ("Pick Measures or All").
- [ ] On Measures, edit a measure's formula or folder and Apply: the Measures page shows it. Delete the line of a measure a pivot or KPI card uses and Apply: refused, naming the pivot or card.
- [ ] Data ▸ Transform: select a text column, press Trim & Clean, then UPPERCASE: two steps (`Table.Trim`, `Text.Upper`), values trimmed and in capitals. On a number column they say it is not text.
- [ ] Select Balance, press Check total…: a step "Check total: Balance = … (stops if not)" with the total over every row (matches the status bar control total). Change an earlier step so the total changes: the table stops with "Check total stopped the steps: the total of 'Balance' is …, not … (a difference of …)".
- [ ] In the step editor, add `Table.AddColumn(Prev, "Spread_Bps", "(Rate_Pct - Cost_Of_Funds) * 100")` under a table and Apply: a new column with the values. A wrong column name stops the step in plain words.
- [ ] Save, close and reopen a project with these steps: they run the same (format is now 13; a version 12 file is refused with the "older version" message).

## G3b: Pivots, Visuals and KPIs as written steps; budget tables, column kinds, column/ratio/plan measures
Choices and gaps: docs/v6-g3b-decisions.md.
- [ ] Open a project with a pivot, a visual and a KPI card. Data ▸ View ▸ Advanced Step Editor ▸ Pivots: one `Pivot.Add("name", "table", rows = […], values = […])` per pivot (only settings that are not the defaults). Visuals shows `Visual.Add(…)`, KPIs shows `Kpi.Add("title", "page", source = {Measure = "…"})`.
- [ ] On Pivots, add `, column_totals = false` to a line and press ✓ Check, then Apply changes: the pivot loses its Grand total row; the tab history has an entry, and Undo from the Data page takes it back. A field that is not a column ("Nope") is refused with the pivot's name.
- [ ] On Pivots, type a new `Pivot.Add("By region", "Accounts", rows = ["Region"], values = [{agg = "Sum", field = "Balance", weight_col = none}])` and Apply: a new pivot tab opens. Delete the line and Apply: the tab closes. The step log has "New pivot …" and "Delete pivot …".
- [ ] On Visuals, add `, horizontal = true` to a visual's line and Apply: the chart turns to bars; one Undo (Visuals page) takes it back. A new `Visual.Add(…)` makes a chart tab; deleting the line closes it.
- [ ] On KPIs, change `unit = "Crore"` to `"Lakh"` and Apply: the card shows lakh; Undo takes it back. A page that is not on the dashboard ("Page 9") is refused; a measure that is not in the model is refused. Deleting the line removes the card.
- [ ] Model page with a plan table linked: Model shows `Model.Plan("Deposits", "Budget", "Month", keys = […])` and `Model.ColumnKind("Deposits", "Balance", "Balance")` per tagged column. Change a tag to `"Flow"` and Apply: Model ▸ Set up ▸ Columns shows Flow; one Undo takes it back.
- [ ] Measures with a column, a ratio and a plan measure: `Measure.Column(…)`, `Measure.Ratio(…)`, `Measure.Plan(…)`. Delete a column measure a ratio uses and Apply: refused, naming the ratio.

## G3c: Dashboard and Report as written steps
Choices and gaps: docs/v6-g3c-decisions.md.
- [ ] Open a project with a dashboard (a chart, a pivot, a text box, a KPI card) and a report. Data ▸ View ▸ Advanced Step Editor ▸ Dashboard: `Dashboard.Settings(…)`, one `Dashboard.AddPage(…)` per page, one `Dashboard.AddCard(…)` per card that is not a KPI card. The KPI card is on KPIs.
- [ ] On Dashboard, add `, immune = true` to a card line and Apply: the card shows as immune; one Undo takes it back. Change `span = {cols = 6, height = 250}` to `cols = 2`: Check refuses it in words.
- [ ] Add a `Dashboard.AddCard("Notes", "Page 1", kind = "Text", content = {text = "Read me"})` line and Apply: a text card appears; delete the line and Apply: it goes. A card on a tab that is not open is refused with the card's name.
- [ ] Delete a page's line while it has a KPI card: refused ("Delete the KPI cards first").
- [ ] On Report: `Report.Settings("title", watermark = "Draft")` and one `Report.AddBlock(…)` per block. Change a heading's text and Apply: the Report page shows it, the block keeps its place; Undo takes it back. A Table block on a tab that is not a pivot is refused.
- [ ] Save, close and reopen: the same lines are written (nothing new is saved; format stays 13).

## G4: suggestions in the step, SQL and Python editors
Choices and gaps: docs/v6-g4-decisions.md.
- [ ] SQL Editor: type `SELECT Bal` — a box opens right under the word with `Balance`; Tab or Enter puts it in, Up/Down move, Esc closes the box only. After `FROM `/`JOIN ` type two letters: the open table (`self`) and Model-linked tables come first; a table name with spaces comes with quotes. `self.` + a letter lists that table's columns. Nothing in a `--` note or a 'text'.
- [ ] Python editor: type `impo`, `group_b`, `pl.col("Ba` (columns without quotes inside a string), `pivotry.table("Br` (linked table names). A bare column name comes quoted.
- [ ] Step editor: type `Data.Table("` and two letters: open tables' names are offered. Box opens under the word, not at the top left, also on a line far down. Near the bottom edge it opens above the line.

## G5: full-colour emojis
Choices and gaps: docs/v6-g5-decisions.md.
- [ ] Home: the pills CSV/Parquet, Excel, HTML table, PDF publication, Paste clipboard, Append folder and CSV → Parquet (direct) each start with a colour picture (page, bar chart, globe, tabs, clipboard, dividers, bolt).
- [ ] Top bar: Save has the floppy disk in colour. Report: Burst PDF has the printer, the Live/Frozen switch shows the snowflake; Python/SQL/step editors: Tidy / Format has the sparkles.
- [ ] Model: a key column shows the colour key. Visuals: Column, Combo, Donut, Waterfall type buttons show bar chart, line chart, doughnut, ladder. Dashboard: the Bookmarks box starts with the bookmark.
- [ ] Dark mode: the pictures look fine on the dark surface. Nothing shows a square box instead of a picture.
- [ ] Data grid: each column name has a small badge before it: 1.2 (decimal), 123 (whole number), a calendar picture (date), a clock picture (time or duration), T/F, ABC (text). Number columns keep the name right-aligned with the badge to its left; widths still fit the names.

## G4b: SQL aliases and real Python methods
Choices and gaps: docs/v6-g4b-decisions.md.
- [ ] SQL Editor: type `SELECT b.Ba FROM self AS b` (put the cursor after `b.Ba`, or type the FROM first): the box offers `Balance`. Also with `FROM self b` and `JOIN "Linked" AS c` then `c.`. Give two tables the same alias: nothing is offered.
- [ ] Python editor: `df.` + `gro` offers `group_by`; `pl.` + `read_` offers `read_csv`, `read_parquet`; `pl.col("Balance").` + `su` offers real Expr methods (`sum`, `sub`); `df.alia` offers nothing (not a DataFrame method). `x.` + letters offers nothing.

## G3d: cards on new pivots, DeletePage with KPI cards
Choices and gaps: docs/v6-g3d-decisions.md.
- [ ] Step editor, All: add `Pivot.Add(...)` for a table, `Dashboard.AddPage("Overview")` and `Dashboard.AddCard("Branches", "Overview", kind = "Pivot", content = "<the pivot's name>")` in one text. Check passes; Apply makes the pivot, then the card shows it on the Dashboard page. Same with a visual and a Chart card, and a Report table/chart block.
- [ ] Same text with kind = "Chart" on the pivot's name: Check says the tab is a pivot made by this text.
- [ ] A page with a KPI card: delete the `Dashboard.AddPage` line and the card's `Kpi.Add` line, Apply: the page and its card go; Undo brings both back. Delete only the page line: Check says the KPIs lines still list the card. Editor on Dashboard only: Check says to pick All.
- [ ] A page with a picture: deleting its line is refused with a plain message. (Superseded by G3f: the picture now goes with its page.)

## G3e: pivot and visual renames and order from the step text
Choices and gaps: docs/v6-g3e-decisions.md.
- [ ] Step editor, Pivots: change a setting of a pivot and Apply. Then change only its name in its `Pivot.Add` line and Apply: the same tab is renamed (it does not close and reopen), the Pivots list shows the new name. Undo (on that pivot) takes the name back, Undo again takes the setting back.
- [ ] Add a `Pivot.Edit("<name>", "<table>", …, new_name = "New")` line under the Add lines and Apply: renamed and changed at once, still the same tab.
- [ ] Swap two `Pivot.Add` lines and Apply: the tab strip and the Pivots list show the new order; the data tables keep their places. Same with two `Visual.Add` lines (Visuals list and tab strip).
- [ ] Put a new `Pivot.Add` line first and Apply: the new pivot opens, then moves in front of the others.
- [ ] Ctrl+Z after a reorder does NOT move the tabs back (only the step log records it).

## G3f: dashboard pictures and the report logo from their files
Choices and gaps: docs/v6-g3f-decisions.md.
- [ ] Dashboard: add a picture with the picker. Step editor, Dashboard: its line reads `Dashboard.AddCard("Picture 1", "<page>", kind = "Picture", content = {file = "C:\\…\\x.png"})` with the real location.
- [ ] Copy that line, change the title and the file to another PNG or JPEG, Apply: a second picture appears. Undo takes it off.
- [ ] Change the file to one that does not exist: Check says the picture could not be read and names the card. A .txt renamed .png: "not a PNG or JPEG picture".
- [ ] Type a location with single backslashes (`"C:\Reports\x.png"`): the message says a backslash is written twice (or use `/`).
- [ ] Move or delete a picture's file, then change only its `span` and Apply: the picture stays.
- [ ] A page with a picture (and no KPI cards): delete its `Dashboard.AddPage` line and its card lines, Apply: page and picture go; Undo brings both back.
- [ ] Report: pick a logo. Step editor, Report: the Settings line shows `logo = "…"`. Change it to another picture and Apply: the header shows the new logo. Remove `logo = …` and Apply: no logo.

## P3: Python charts
Choices and gaps: docs/v6-p3-decisions.md. Needs the Python pack (with matplotlib).
- [ ] Visuals: press "+ Python Chart". The Python editor opens on a column chart of the first table; buttons are Run Script and Save Chart. Run Script: the chart's picture shows above its numbers. Save Chart: "Python chart 1" appears on the Visuals page as that picture; the inspector shows the script and Edit Python Script.
- [ ] Edit Python Script, change the title text in the script, Save Chart: the card redraws. Ctrl+Z puts the old script back.
- [ ] Send to Dashboard; add a page filter on a column the chart groups by and pick one value: the picture is drawn again for those rows only.
- [ ] Send to Report; Export PDF: the chart is the same picture, sharp. Dashboard Export PowerPoint: the slide has the picture.
- [ ] Save the project, rename the Python pack folder, reopen the project: the chart shows its last picture with "Python not available, showing the last result" under it; every other page works. Put the folder back.
- [ ] Data page Python editor: a script with pivotry.show(fig) and Save as Step says to use Save as Chart; Save as Chart adds a Python chart.
- [ ] Step editor, Visuals: the chart's line has python = {script = "…", tables = []} and no picture text.

## P4: Python packages
Choices and gaps: docs/v6-p4-decisions.md. Needs the Python pack.
- [ ] Settings (gear) ▸ Python packages…: the list shows the pack's libraries ("in the pack", no Remove). With the pack folder renamed it shows the plain Python message instead.
- [ ] On a PC with internet: `pip download plotly --only-binary=:all: --platform win_amd64 --python-version 3.12 -d wheels`. Add from folder… on that folder (no internet on the laptop): plotly is added and has Remove. In the Python editor, `import plotly` works.
- [ ] Add only plotly's own wheel when its helper wheel is missing: the message names the missing wheel and nothing is installed.
- [ ] Add a Linux or Python 3.11 wheel: refused, saying it is not for Python 3.12 on Windows 64-bit.
- [ ] Remove a package another added package needs: refused, naming that package. Remove in the right order: gone from the list and from Lib\site-packages.

## P5 + P6: Python asks first, Python help
Choices and gaps: docs/v6-p5-decisions.md. Needs the Python pack for the run parts.
- [ ] Open a project that has a Python step or chart (made on another PC, or delete python_trusted.txt from the data folder): "This project runs Python" asks before anything closes. Cancel: your open tabs are untouched.
- [ ] Allow Python: the project opens, the Python step runs, the step log has "Python allowed for this project". Open it again: no question. Change one script, save, delete python_trusted.txt: asks again.
- [ ] Keep Python off: the Python step's table says "Python is switched off for this project…" (not skipped); a Python chart shows its last picture with "Python not available, showing the last result"; every other page works. Open the project again and Allow: all of it runs.
- [ ] Open a viewer copy with Python: same question; after Allow, a dashboard filter change redraws the Python chart.
- [ ] A recipe file with a Python step (from another PC): Macros ▸ Load, Step editor ▸ Import, and Batch ▸ Recipe each ask Yes/No first; No uses nothing; Yes runs it and does not ask again.
- [ ] Python editor ▸ Run: the step log gets "Ran Python script: <first line>". Python help button: helpers, snippets and the pip download steps show; "Python packages…" opens the packages dialog.

## Sources and next month
Choices and gaps: docs/v6-sources-decisions.md.
- [ ] Open a saved project made on November's files (a few tables, a pivot, a visual, KPI cards, a dashboard, a report). Projects ▸ Sources and next month…: every data file is listed with "Now", a "Next month" box, and "Used by"; a dashboard picture or report logo read from a file is listed too.
- [ ] Make a change without saving, then open the page: it asks you to save first; press Save project and the files appear.
- [ ] Copy the files into a December folder with the month changed in the names. Type Nov-2026 and Dec-2026 in "Change in every path", press Change: every next-month path changes and each says "All N columns the project uses are there".
- [ ] Point one file at a CSV with a column removed and press Update all: nothing runs; the file says which column is missing. Put it back.
- [ ] Update all: the app works out every table again; the confirmation lists the files changed, what was worked out again, and each table's rows and total before and now. Pivots, measures, KPI cards, visuals, dashboard and report show December's numbers.
- [ ] Save as… with a new name: the November project file still opens on November's files; the new one opens on December's.

## C1: removal of old code
Decisions: docs/v6-c1-decisions.md. Nothing visible should change.
- [ ] Open each of the nine pages in both apps: no empty strip under the tab bar on Visuals or Model, no missing button.

## C2: guide and release notes
Choices and gaps: docs/v6-c2-decisions.md.
- [ ] Ask the assistant (F1) "how do I move to next month's files" in Pivotry and MicroParquet: it answers from "Sources and next month".
- [ ] Read docs/release-notes/pivotry-v0.2.0.md and v1.15.0.md: the format-15 warning is first; the version numbers are right for the tag you will push.
- [ ] Open three guide pictures (dark and light) from the Guide folder: they show the current look.

## C3: release check on the office laptop
Report: docs/v6-c3-decisions.md. Use `synthetic_2000_rows.csv` and the two PDFs from the project folder; do not put them on GitHub. Time each step with a phone stopwatch. Target on this laptop: each under 3 seconds unless noted.
- [ ] Start the app (Pivotry, then MicroParquet) from the unzipped folder: time to the Home page. If Windows SmartScreen blocks it, tell the owner: right-click the zip before unzipping, Properties, tick Unblock, then unzip.
- [ ] Open `synthetic_2000_rows.csv`: time until rows show. Total Balance must read 2,099,558,191.43 (Pivotry; MicroParquet shows 209.96 Cr).
- [ ] Auto-Explore: time until the cards show. Crirte weighted by Balance must read 8.00 (blank rates are left out); Total rows 2,000.
- [ ] Pivot Zone by Balance, then a bar chart of it: time each. Pivot total must equal Total Balance.
- [ ] Switch pages Data, Visuals, Dashboard, Report: each opens at once, no freeze.
- [ ] Export the dashboard to PDF and Excel: time each; open both; the numbers equal the screen.
- [ ] Import `31Jul2026.pdf` and `25_october_2026.pdf` with their saved recipes: each table comes in, totals equal the PDF.
- [ ] Save the project, then Projects ▸ Sources and next month… and Check files: time it; nothing is changed until you press Update all.
- [ ] Python step: only if the Python pack is next to the app; first open must not delay start-up.

## D6: the Data page body and the app's size
Choices and gaps: docs/v6-d6-decisions.md. Pictures: pivotry/v6-shots/d6/.
- [ ] First start on the 1920 x 1040 screen (Windows at 100%), with no zoom saved: the app opens at App 125%. On the office laptop (Windows at 125%) it opens at 105%. A zoom you set yourself stays.
- [ ] Open a CSV: the Data page shows Queries & Sources on the left, a ruled grid with one light summary row (Σ, "Count · 36 ▾"), and numbered step cards with their code line on the right.
- [ ] Click a table in Queries & Sources: it opens. Right-click it: rename, duplicate, close. The ribbon's Sources button hides the pane.
- [ ] Click a heading's ▾: sort and copy. Click a summary cell: Sum, Average, Weighted average, Min, Max, Count, Distinct, None.
- [ ] Filter Bar (ribbon): pick a column, type a word, press Enter: one filter step is added; Undo takes it back.
- [ ] Hover a step card: ✕ deletes it (Undo brings it back). Right-click: edit, move, turn off, duplicate. Edit Full Pipeline Script opens the step log editor.
- [ ] Status bar: click "Control [Balance]" to pick another number column or none; that column is tinted in the grid.
- [ ] A file with more than 100 rows: a slim "Rows 1–100 of …" row with arrows under the grid.

## Q1: sending charts and pivots, Python chart buttons
Choices and gaps: docs/v6-q1-decisions.md.
- [ ] Open a CSV, save the project, make a visual (+ New Visual) and a pivot. Press Send to Dashboard and Send to Report on each: the tile and the block show the chart or table, never "Source tab removed". Save, close, open again: they still show.
- [ ] Dashboard: in Add Dashboard Card, press + Pivot Table Card: your pivots are listed; pick one and it is placed. + Bar Chart Card lists only visuals.
- [ ] A Python chart on Visuals: Pop out, Copy JSON, Send to Dashboard and Send to Report work. Export ▾ PNG picture saves its picture; PowerPoint works; HTML, Excel and Chart book are greyed with the reason.
- [ ] + Python Chart on a table with a rate column (e.g. Int_Rate) and Balance: the starter charts Balance. The snippet "Average Int_Rate (weighted by Balance)…" divides by the Balance total; nothing adds up the rate.

## Q2: pivots built in the side panel, rename
Choices and gaps: docs/v6-q2-decisions.md.
- [ ] Open a CSV, go to Pivots, press + New Pivot: "Pivot 1" opens on the page with one label in Rows and one number in Values, and the side panel on the right. No pivot dialog opens. Data ▸ Group By and Ctrl+K "Pivot table" do the same.
- [ ] Go to Data: the pivot is not in Queries & Sources. Back on Pivots, its ✕ deletes it (also when it is the only pivot).
- [ ] Click a Values chip: the Value Settings box opens beside it (Calculation, Weighted by for a rate, Show Values As, Scale Unit). Change Calculation: the pivot changes at once; Undo takes it back. Esc or a click outside closes it.
- [ ] Press F on a field: the filter is added and its checklist opens; untick a value and the pivot drops it. Click a Rows chip: pick an order (A to Z, a sort list, by value high to low) or Move to Columns.
- [ ] Options well: Row totals, Column totals, Subtotals, and (Compact layout) Blank line after each group.
- [ ] A date column has "▸ Date parts" under it (Year, Quarter, Month …, with R C F). In a project with Model links, the linked table is listed under the table with its columns.
- [ ] Double-click a pivot's tab (or right-click ▸ Rename), type a name, Enter. Send it to the Dashboard first: after the rename and after Save, close, open, the card still shows it.
- [ ] Pivots ▸ Promote to Chart: a visual "Pivot 1 Chart" opens on Visuals with the pivot's rows and values. Double-click a value cell of a pivot: its rows open as a table on the Data page.

## Q3: charts as the prototype draws them, Format tab, rename
Choices and gaps: docs/v6-q3-decisions.md. Pictures: pivotry/v6-shots/q3/.
- [ ] Visuals ▸ Combo with Balance (Left Y) and a rate (Right Y): one chart, bars on the left axis, the line on a right axis in %, a teal colour per bar, dashed grid, labels that do not overlap.
- [ ] Left Y ▾ and Right Y ▾: Sum, WAVG, Avg, Count each on one line (App 100% and 125%).
- [ ] Donut: one legend with each name and its share, "Total" over the total with its unit (e.g. Cr), every slice shown or named in a note.
- [ ] Bar, Line, Treemap, Waterfall and Bullet each draw; Bullet's note names its target tick.
- [ ] Format: Style Preset (try Dense Analytical and Editorial Minimal), Display Units, Data Labels, Highlight Focus Category (picks a bar, the rest dim), Series / Bar Colors lists every bar and the line; click a swatch to pick a colour, Reset All.
- [ ] Format ▸ More options: change a title, label decimals, Show values as, add a limit line and a note; Undo takes each back.
- [ ] Rename a visual: double-click its tab, right-click ▸ Rename, or click the chart's title. Send it to the Dashboard first: the card still shows it.
- [ ] + New Visual on the Data page's open table charts that table. Export ▸ HTML saves a working chart. Change Units (status bar): the chart's labels change unit.

## Q3b: broken buttons fixed
Choices and gaps: docs/v6-q3b-decisions.md. Pictures: pivotry/v6-shots/q3b/.
- [ ] Data page: click the ▾ beside a column name (or right-click the name). The menu shows the column name, Filter Column…, Sort Ascending ▲, Sort Descending ▼, Change Type ▸, Fill Down and Unpivot Other Columns (both dimmed: not built yet), Remove Column in red, then the app's extras (more sort levels, Copy). Each works; Esc or a click outside closes it. Hover Change Type ▸: Number and Columns and types….
- [ ] Text → number on a text column with words in it (e.g. Branch): the step stops with "column 'Branch' has 'Gulshan' in row 1, which is not a number, so no value was turned blank". Ctrl+Z takes the step away. On a column of number-like text (1,200; (45.5)) it still works.
- [ ] Press a dimmed ribbon button (Text → number with no column picked): the status line says why.
- [ ] Measures: save SUM(<your table>[Balance]) (the table's name as it shows in Queries & Sources). "How is this worked out?" gives the total. Open a visual tab and ask again: same number, with "Worked out on '<table>'".
- [ ] KPIs: set a card's Measure to that formula measure: it shows the number, not "not in the model". Send it to the Dashboard: same number. Report: a KPI strip with it shows the number, and "Measures worked out on" (automatic) is that table.
- [ ] Data ▸ View ▸ Chart this result on a plain table: a new visual of it opens. Send to report: the table goes to the Report page as a Live Table block.
- [ ] Pivots ▸ Copy Table: copies and stays on the Pivots page.
- [ ] Click "Model: 1 link" (or the as-of date) in the status bar: the Model page opens.
- [ ] Column panel on a rate column with no control column: Rate % (weighted by Balance) is offered.

## egui 0.38 upgrade
Choices and gaps: docs/v6-egui-decisions.md. Pictures: pivotry/v6-shots/egui/ (prototype above, app below).
- [ ] First start with no saved zoom: the status bar says App 100%, and the app is the size of the prototype in your browser (on the PC and on the office laptop).
- [ ] Text looks as light and crisp as the browser; nothing looks bold that should not.
- [ ] Menus (top bar, View, Zoom in the status bar, right-click on a cell): Zoom in keeps the menu open; a greyed item says why on hover; a click outside closes the menu.
- [ ] Column lists with a search box: type at once after opening, the list filters.
- [ ] Scroll the grid and the side panel to the end: no fading rows at the edges, no bounce past the end.
- [ ] A big dialog (Classify by overdue, Schema): opens at its full size, footer buttons visible.
- [ ] Office laptop: start-up and scrolling feel no slower than before.

## Restyle of shared controls and old windows (RS)
Choices and gaps: docs/v6-rs-decisions.md. Pictures: pivotry/v6-shots/rs/.
- [ ] Open a CSV: "Columns and types" looks like the prototype (title on the left with the file line under it; Pop out, Convert to Parquet…, Cancel, ✓ Lock schema & open at the top right; Reading options and Template & privacy side by side; the columns list with capital headings). Every option still works; Enter locks and opens, Esc closes.
- [ ] Tick boxes, radio buttons and dropdown arrows look the same in every window (Filter, Sort, Conditional column, Math column, Stack, Split date, Join, banking tools), light and dark.
- [ ] Dialogs: rounded corners, soft shadow, the page behind is dimmed; buttons turn grey on hover; a text box you click into gets a blue (amber in dark) border.
- [ ] KPI numbers (KPIs, Dashboard, Measures, Report) are truly bold.
- [ ] Dashboard: a card made from an old chart tab looks like the Visuals charts. A long pivot card shows a thin scroll bar and scrolls with the wheel.
- [ ] Column side panel: the extra buttons are all there; its dropdowns are the compact size.
- [ ] Open a file with a rate column whose name has no "rate" in it (e.g. Cost_Of_Funds). In "Columns and types" (or the Column panel) set Treat as: Rate %. The grid, the summary row and the status bar show it as 8.10%, not Cr; a pivot of it shows %. Set it back to Plain: it shows as money again.

## T1: Data page tools
- [ ] Transform ▸ Fill Down and Detect Types on a column with blanks and a text number column.
- [ ] Rows & Columns ▸ Keep / remove rows: blank, duplicate, top N.
- [ ] Add Column ▸ Bin / Bucket, Index, Duplicate, Window / Rank: preview, apply, undo.
- [ ] Transform ▸ Split Column and Unpivot; the column ▾ menu ▸ Unpivot Other Columns.
- [ ] Open two files, Home ▸ Append (Stack): rows = both added together.
- [ ] Save the project, reopen: the steps are still there.

## Q4: New Project, Columns and types, Home
- [ ] Click the project name in the top bar: the text stays in the middle of the box.
- [ ] New Project (Home button, Projects menu, Search): with unsaved work it asks first; then the Windows file window opens. Cancel: nothing changes. Give a name: a new empty project, already saved.
- [ ] Open a CSV: Separator, Title lines, Encoding are on the second line. Separator ▸ Other: type ^ or ~ and Re-read. Leave it empty: Lock is greyed with the reason.
- [ ] "Keep all" at the top of the list ticks and unticks every column.
- [ ] Preview: headings and values centred, same text size.
- [ ] Home: all "Bring data in" buttons on one line, taller; the block is in the middle of the screen. Make the window small: buttons wrap, the page scrolls.

## U2: Pivot and chart side panels
- [ ] + New Pivot: blank canvas with the side panel. Add a field, then take it out with its ×: blank again.
- [ ] Drag fields to Rows, Columns, Values and Filters; drag a chip to another box. The R C F V buttons still work.
- [ ] Type in "Search fields…" on Pivots and Visuals: the list filters; × clears it.
- [ ] Tabular view with 2 columns: the columns fit their contents. With many columns it scrolls sideways.
- [ ] A Balance column marked as a balance: the Values chip and the column heading say the same thing (Closing balance).
- [ ] + New Visual: blank. Drag a field to the X axis and a number to Left Y: the chart appears. Take both out again.
- [ ] Visuals ▸ Format: Series / Bar Colors opens and closes like More options.
- [ ] Save a project with a blank pivot and a blank chart, reopen: both are still there and blank.

## U3: Report text formatting, KPI lines, chart space
- [ ] Report: click a text block, select words, press B, I, U, a colour, a highlight, a font and a size. The selection stays.
- [ ] With nothing selected, a button changes the whole block. Ctrl+B then typing: the new words are bold. Ctrl+Z takes back one change.
- [ ] Centre a heading. Make a numbered list; Enter twice ends it.
- [ ] Export PDF: same fonts, colours and line breaks as the page.
- [ ] Right panel: "Formatting text" and "Slash commands" are folded; click to open and close.
- [ ] Make the window narrow: the format bar moves to its own row.
- [ ] Dashboard: the line under a KPI number wraps to the next line. Make a bar chart card narrow and tall: the bars fill it.
- [ ] Save the project, reopen: the formatting is still there.

## T2: Data page View tools
- View ▸ Quality: thin line under each heading; hover shows Valid/Empty. Check a column with blanks.
- View ▸ Distribution: "N distinct" under each heading; matches the Column panel's Distinct.
- View ▸ Formula Bar: shows the last step; updates after a new step.
- View ▸ Grid Zoom − / list / +: only the grid changes size; status bar shows the same percent.
- Home ▸ Refresh: change the CSV or Excel file and save it, press Refresh: rows and control total change.
- Home ▸ Parameters: with a model calendar, set an As-of Date; the status bar shows it.
- Add Column ▸ Bin / Index / Duplicate / Window: large window, preview on the right, Apply adds the column.

## T3: pivot tools
1. New pivot, two Rows fields, one value: it opens as Outline with data bars.
2. Fold one group with ▾, then Expand / Collapse All. Undo works.
3. Totals: Top moves the Grand total. Repeat Labels, Heatmap, Sparklines each change the picture.
4. Click a value chip: Show Values As, Scale Unit and Decimals change that value only.
5. Save, close, reopen: the pivot looks the same. A project saved by the last build is refused (new format 19).

## T4: linked fields, Bullet, Pop out, Analytics
1. Visuals: with linked tables on the Model page, the field list shows them. Put a linked text field on X and Balance on Y.
2. Put a linked rate on Y: it says WAVG. Compare one bar with a pivot of the same fields.
3. Bullet: put a target rate or budget on "Target (Bullet Tick)". Each bar has its own tick; hover shows % of target.
4. Pop out two visuals: two windows open. Close one: it comes back to the page.
5. Line chart with a date's Month-Year on X: Analytics ▸ Forecast; change Bands to "95% only". The back-test error is under the chart.
6. Bar chart: Reference Line draws the average as a dashed line.
7. A project saved by the last build is refused (new format 20).

## T5: blueprint import, Copy rich table, menu keys
1. On a saved project with a dashboard: Dashboard ▸ Export ▾ ▸ Export JSON blueprint. Then Home ▸ Import Power BI / JSON Blueprint ▸ Open file…, pick it: every line is matched; Apply adds a copy of the pages. Undo removes them.
2. Open a different file with a renamed column: that line says "No match"; pick one, or apply and see the count left out.
3. Pivots ▸ Export ▾ ▸ Copy rich table, paste into Excel and into Word: a formatted table, totals bold, same numbers as the screen.
4. Ctrl+S, Ctrl+Shift+S, Ctrl+N, Ctrl+O, Ctrl+Q do what the Projects menu says (Ctrl+Q asks about unsaved work).

## T6: real inputs in More charts, Next level, Expand all, Bullet ticks
1. Visuals ▸ More charts ▸ Gauge: it asks for a target. Type one, or pick a target column.
2. Small Multiples: pick a date column as the period; one small line chart per branch or product.
3. A visual with two X levels: "⇊" shows the lower level for everything, "⑂" shows both levels together. The total stays the same. Drill up goes back.
4. Bullet with a target: export to Excel and PowerPoint **in Microsoft Office**. Each bar has one dark tick at its target, with no cross-bar. Change a target in the Excel sheet: its tick moves.
5. The same Bullet as HTML: hover a bar, it shows the target and % of target.
6. A project saved by the last build is refused (new format 21).
7. Visuals, a money column in Crore with small totals: every line of the side scale says its own value ("2.5 Cr", never "3 Cr"). The same on the Dashboard and in the Excel and PowerPoint exports.

## Older projects keep opening
1. Save a project, a macro and a chart; close and reopen each: all as before (nothing to see yet: the upgrade path starts at the first release).
2. After the first update that changes the file format: open a project from the first release. It opens, the status line says it is from an older version, and saving leaves "Name (before update)" beside it.
