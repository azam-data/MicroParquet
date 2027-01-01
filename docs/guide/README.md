# Guide

One short note for each tool, in plain English. Most notes say what the tool does, when to use it, the steps, an example from the tests, common messages and limits.

## Finding your way

- **Rail (left):** Home, Data Studio, Data Model, Measures, Pivot Studio, Visuals Studio, KPI cards, Dashboard Studio, Report Studio and Slides. **Ask AI** at the foot opens the offline assistant.
- **Data Studio tabs:** Home, Rows & Columns, Transform, Add Column, Analyse, View and Share (Analyse holds the banking tools and is in MicroParquet only). In these notes "Data ▸ Share ▸ Export table" means: Data Studio, tab Share, menu Export table.
- **Top bar:** Projects, Save, Undo, Redo, Search (Ctrl+K), theme and Settings.
- **Ctrl+K** finds any command by name.
- **Settings:** Display, Units, Calendar, As-of date, House colours, Sort lists, Toolbar & panels, Edition and About.

## Copying a table

Ctrl+C, or Data ▸ Share ▸ Copy table, puts the rows on the page on the clipboard. Each number is a plain number in the unit shown on screen, and the unit is in the column header, so Excel can add them up. A right-click on a cell or header also offers "Copy as shown" (the text of the cells) and "Copy raw" (the stored numbers). A blank is an empty cell. Only the rows on the page are copied; to copy every row, export a CSV.

## Size of the screen

Ctrl+= , Ctrl+- and Ctrl+0 change the size of everything. So does the "App" zoom in the status bar, and Settings (the gear at the top right) ▸ Display. The Data grid has its own zoom under Data ▸ View.

## Money, rates and dates

Money is shown in the unit and currency you choose ([Units and currency](units-and-currency.md)). Rates are in percent (9.5 means 9.5%). Shocks are in basis points. Dates in bank files are normally day/month/year.

## Data preparation

- [Columns and types (types, Dr/Cr, masking)](schema-ingestion.md): how a file is read when you open it.
- [From web](from-web.md): a table of a web page, imported and updated from its address.
- [Stack](stack.md): several files of the same layout, one under the other.
- [Join](join.md): add columns from one tab to another by a key.
- [Filter](filter.md): keep or remove rows by conditions.
- [Sort](sort.md): order rows by one or more columns.
- [Custom sort lists and Tenor order](custom-sort-lists.md): High, Medium, Low and 1m, 100D, 1y in the order you read them.
- [Calc column](calc-column.md): a new column from one arithmetic step.
- [Conditional column](conditional-column.md): IF / ELSE IF / ELSE flags and groups.
- [Clean line breaks](clean-line-breaks.md): one line for each value that was split over several lines.
- [Counterparty name normaliser](name-normaliser.md): one spelling for each company.
- [Pivot table](pivot.md): Rows, Columns, Values and Filters with totals.
- [Split date](split-date.md): one column for each part of a date (year, quarter, month, "Jan 2026", day name, fiscal year …).
- [Date grouping](date-grouping.md): the same parts as pivot rows, chart categories and filters, with no new columns; why summing balances over months is wrong.
- [Calendar settings](calendar-settings.md): Settings ▸ Calendar: the first day of the week (Saturday) and the first month of the fiscal year (January), and what W03 and FY2025-26 mean.
- [Summary row](summary-row.md): totals and weighted averages under the table.
- [Column inspector](column-inspector.md): facts about one column.
- [SQL editor](sql-editor.md): a query on the tab's table, with history and the last error.
- [Visuals](visuals.md): the Visuals Studio page and its charts.
- [Design gallery](design-gallery.md): ready-made charts and whole pages, filled with your columns.
- [Eleven more charts](more-charts.md): Lollipop, Bump, Fan, Marimekko, Flow Map and others.
- [Chart recipes](chart-recipes.md): Vega and Vega-Lite (Deneb) charts, offline.
- [Slides](slides.md): slide decks made from your charts, tables and cards.
- [Units and currency](units-and-currency.md): Crore, Lakh, Million and the currency name.
- [Chart](chart.md): the quick chart of the Data page: bars, lines, areas, scatter, heatmaps and more over the whole tab, with HTML and Excel export, banking templates, chart books and "Copy as Python".
- [Drill-down and Show rows](drill-down.md): click a bar to go one level down, a breadcrumb to go back, and "Show rows" for the rows behind a bar or a pivot cell.
- [Colours](colours.md): a colour for one item, house colours for a name on every chart, and the warnings.
- [Charts: how to choose one](charts.md): a primer: choose by the question, why a sorted bar beats a pie, why one axis, what the colours mean, how to write a takeaway title, when a number or a table is better.
- [Data-quality scorecard](data-quality-scorecard.md): pass percentages by rule, an overall Green/Amber/Red score, failing rows and a control total.
- [MoM variance](mom-variance.md): two months by product, the interest change split into volume, rate and mix, and commentary.
- [Report packs](report-packs.md): a monthly workbook (Cover plus one sheet per item) made from this month's files.
- [Saved tool runs](saved-tool-runs.md): keep the inputs of a result tab in a file and re-run the tool with other inputs.
- [Projects (.mpbi, .pvbi)](projects.md): Projects ▸ Save project: the tabs, steps, pivots and charts of a session, reopened on this month's files through the Sources dialog.
- [Sources and next month](sources-and-next-month.md): list every outside file a project reads, type next month's places, update everything and check the totals.
- [Split into master tables](split-into-masters.md): branch, GL, customer and product names in small linked tables, built again from each month's file.
- [Step editor and step language](step-editor.md): every step and page change as one line of text, with suggestions, check and replay.
- [Python editor, Python charts and Python packages](python-editor.md): scripts as steps and charts, asking before a project runs Python, adding libraries offline.
- [Assistant (offline help)](assistant.md): a side panel in every view that answers from this guide book, names its sections and never calculates; an optional local model.

## Treasury & ALM

MicroParquet only: these are on Data ▸ Analyse.

- [Maturity bucketer](maturity-bucketer.md): residual maturity buckets (SLP, LCR, your own).
- [Rate profile](rate-profile.md): put a rate column into bands.
- [Liquidity gap ladder](gap-ladder.md): inflows, outflows, net and cumulative gap by bucket, with limits.
- [Behaviour profile](behaviour-profile.md): core and volatile parts of current and savings deposits, CPR and TDRR, saved as a dated file.
- [IRRBB cash-flow ladder](irrbb-cashflow-ladder.md): dated cash flows in the 19 Bangladesh Bank IRRBB buckets, by currency.
- [IRRBB (six scenarios)](irrbb-six-scenarios.md): ΔEVE, loss as a share of Tier 1, the outlier test and ΔNII in the six Bangladesh Bank scenarios.
- [LCR / NSFR](lcr-nsfr.md): liquidity coverage and net stable funding ratios from GL balances, through a map file.
- [Interest-rate shock / ΔNII](rate-shock-nii.md): one-year earnings sensitivity.
- [Duration, DV01 and ΔEVE](duration-dv01-eve.md): economic-value sensitivity.
- [FTP curve mapper](ftp-curve-mapper.md): funds-transfer-pricing rate, spread and margin.
- [Yield curves](yield-curves.md): dated curves for FTP, edited and imported.

## Loans & credit

MicroParquet only.

- [BB classified-loan provisioning](cl-provisioning.md): grade, base for provision and required provision.
- [Classify by overdue](classify-by-overdue.md): the classification grade from the overdue period (BRPD 15/2024), with an override.
- [CL-1 summary](cl1-summary.md): loans by category and grade group in the layout of a template, with an Excel export.
- [IFRS 9 ECL](ifrs9-ecl.md): stage 1, 2 or 3 and the expected credit loss of each loan, with a summary against the regulatory provision.
- [Limit utilisation](limit-utilisation.md): limit use, over-limit and undrawn commitment.
- [Hygiene (dirty data / ghost) audit](hygiene-audit.md): ghost accounts, date, rate and balance problems.
- [Period reconcile](period-reconcile.md): two-period variance and CL migration.
- [CL migration matrix](cl-migration.md): last month's grade against this month's.

### Islamic window

- [Mudaraba profit distribution](mudaraba-profit-distribution.md): the Islamic window's weightage and PSR calculation, with parameters from a file.

### Banking chart templates

One note for each banking chart template: [gap ladder](chart-gap-ladder.md), [repricing gap](chart-repricing-gap.md), [NII bridge](chart-nii-bridge.md), [CL migration](chart-cl-migration.md), [classified trend](chart-classified-trend.md), [IRRBB scenarios](chart-irrbb-scenarios.md), [yield curves](chart-yield-curves.md), [LCR / NSFR](chart-lcr-nsfr.md), [ECL by stage](chart-ecl-by-stage.md), [deposit / loan mix](chart-deposit-mix.md), [rate profile](chart-rate-profile.md), [behaviour profile](chart-behaviour-profile.md), [data quality](chart-data-quality.md).

## The model (Phase 9)

- [Pivot builder in its own window](pivot-popout.md): Pop out the pivot dialog to a window of its own, with a larger preview; the same state, never a copy.
- [Nested pivot layout](pivot-nested.md): Excel's Compact form: one "Row Labels" column, bold subtotals on the parent lines, indented children.
- [Links between tabs](model-links.md): Data Model ▸ New Connection: Accounts to the branch master, the product master (two key columns), the GL map; lookup fields in pivots, charts and filters.
- [Key check](key-check.md): duplicate, blank and unmatched keys, as lists you can send back to be fixed.
- [Shared calendar](model-calendar.md): one calendar for every date-linked tab, its snapshot dates (month-end or daily) and the as-of date.
- [Balances and flows](balances-and-flows.md): closing, opening and average balances, flow totals and YTD movements, and why balances are never added across dates.
- [Time intelligence](time-intelligence.md): MTD, QTD, YTD, prior period and same period last year, the same days or the full period.
- [Measures and ratios](measures-and-ratios.md): named measures, CASA ratio, ADR, yield, cost of funds and NIM with a day count; rename a measure and everything follows.
- [A monthly model, start to finish](monthly-model.md): one worked project and the monthly routine.

## Dashboards and reports (Phase 10)

- [Dashboards](dashboards.md): pages of charts, pivots and cards that read the project's tabs.
- [KPI cards](dashboard-kpi-cards.md): one number for the as-of month, its change, limits and trend line.
- [Filters, clicks and drill](dashboard-filters-and-drill.md): page filters, a click on a bar, drill down.
- [Layouts](dashboard-layouts.md): grid or free placement.
- [Designs](dashboard-templates.md): the bank's slide picture with slots.
- [HTML report](export-html-report.md): one file for email, with the 5 MB check.
- [PowerPoint](export-pptx.md): one slide for each item, with editable charts.
- [PDF pages](export-pdf-pages.md): one A4 landscape page for each dashboard page.
- [A monthly dashboard routine](monthly-dashboard-routine.md): relink, refresh, export, email.

## Export & automation

- [Split export](split-export.md): one file per branch or other value, with a manifest.
- [Batch](batch.md): convert a whole folder tree.
- [Bangladesh Bank reports](bangladesh-bank-reports.md): fetch the published reports from the bank's website into tables, with a ready dashboard and report (MicroParquet only).


## Exports: file names, file types and the PDF options

Every "save as" box offers only the file type it writes (CSV, Parquet, Excel workbook, PDF, macro, Python script), and a name typed without the extension gets it before anything is written, so an export is never a file without an extension. The box suggests a name from the tab: the tab's title, cleaned of characters Windows does not allow ("Pivot: Segment" is suggested as "Pivot_ Segment.csv"). For an Excel workbook or PDF of several tabs it is "<first ticked tab> and N more.xlsx".

Data ▸ Share ▸ Export tabs ▸ "PDF report of the open tabs" first asks for a Title (blank = no heading line; whatever you type is printed at the top of every page, wrapped if it is longer than the page), the Orientation (Portrait or Landscape) and the Page size (A4 or Legal), then opens the save box, which suggests the title as the file name (or the tab's title when there is none). The last choices are remembered in settings.json. Columns that do not fit the page width continue on the following pages with the row labels repeated; a narrow page (Portrait) therefore needs more pages than a wide one.

Parquet, CSV, Excel, PDF and the split export all write through a temporary name and rename it when finished, so a failed export leaves no half file. The file signatures are PAR1 (Parquet), PK (Excel, a zip file) and %PDF (PDF); a CSV is plain text. If a file you exported opens as unreadable characters, look at its first characters in Notepad: PAR1 means it is a Parquet file, PK an Excel workbook, %PDF a PDF; then it was saved with the wrong export command or a wrong extension.

## Planning and forecasting

- [Keep or drop columns, and reverse a sign](schema-keep-reverse-sign.md): the file-open dialog's Keep box and Reverse sign for advances that arrive negative.
- [Variance bridge](variance-bridge.md): the MoM bridge tab: the change in interest as volume, mix and rate that add up exactly.
- [Forecasting a monthly line](forecasting.md) and [ARIMA forecast](arima-forecast.md): four models, Auto back-test, 80% and 95% bands, adjustments.
- [Budget and target tables](plan-vs-actual.md): plan, actual less plan and % achieved as measures.
- [Target bands: bullet and gauge](target-bands.md): red, amber and green zones on charts and KPI cards.
- [Rolling and moving measures](rolling-measures.md): Rolling 3M and 12M, moving averages.
- [What-if scenarios](what-if-scenarios.md): rate shift and growth from the as-of month, always labelled.
- [Drill-through](drill-through.md): the rows behind a card, a pivot cell or a dashboard item.
- [Top movers](top-movers.md): the lines that moved most each month.
- [Saved views](saved-views.md): a dashboard page's filters under a name.
- [Chart notes](chart-notes.md): numbered notes on a chart's categories.
