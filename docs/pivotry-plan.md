# OpenBI plan: a general BI edition of MicroParquet

Planning only. No code has been changed. Written 29 Nov 2026 from a read of the repository (v1.14.0) and the design system overhaul plan.

## The short answer

Yes, this is practical, and it is cheaper than it looks. About 83% of the program is already general (about 92,000 lines outside the tests). The banking-specific part is roughly 15,000 lines plus some threads inside the engine. **Recommendation: keep one repository and one codebase. Put the banking tools behind a `banking` build switch (a Cargo feature). Build two programs from it: OpenBI (switch off) and MicroParquet (switch on).** Do not fork, and do not build a runtime plugin system. When the split has settled, it can be turned into separate crates without changing what users see.

Second recommendation: do the design system overhaul (DS0 to DS9) as planned, but insert a short, invisible "split" phase (OB1) before DS1, and make DS6 auto-explore the headline feature of OpenBI. The full ordering is in the roadmap below.

**Updated 29 Nov, after your answers:** your panel design (Data, Model, Measures, Visuals, Dashboard studio, Report studio) replaces my single Page object (section 5). PDF import is rebuilt around Bangladesh Bank publications, using saved recipes (section 4). Databases move to the Future wave. Pivotry is the recommended name (section 7). The new roadmap is about 52 sessions to a first release (section 8).

## 1. What is general and what is banking

| Area | Examples in the code | Verdict |
| --- | --- | --- |
| Load, convert, batch | CSV and Parquet ingestion, schema inference, saved schemas, masking, batch conversion (`engine.rs`, `batch.rs`, `exporters.rs`) | General. Keep. |
| Table tools | Sort, filter, join, stack, split date, calc column, conditional column, name normaliser, clean line breaks, SQL editor, summary row | General. Keep. |
| Pivot | Pivot builder, nested layout, pop-out, time pivots (`pivot_table.rs`, `pivot_time.rs`) | General. Keep. |
| Chart studio | Chart types, layout engine, ECharts export, colours, python export (`charts/*` except banking templates) | General. Keep. |
| Dates and model | Date splitting, calendar table, MTD/YTD, tab links, measures and ratios (`dates.rs`, `model*.rs`, `measures.rs`) | General. Keep. Day-count ratios stay as options. |
| Dashboards and reports | Dashboards, KPI cards, interactive HTML, PPTX, PDF, drill-down and drill-through, saved views | General. Keep. This is the main selling point. |
| Planning | Forecast, ARIMA, what-if, budget and targets, variance bridge, top movers, MoM variance | General. Keep. Wording needs a pass. |
| Data quality | Scorecard, key check, hygiene audit | General core. The banking audit steps stay in the add-on. |
| Assistant | Offline guide-book search, optional local model | General. The guide book must be split into general and banking notes. |
| Report packs | Saved multi-slot report runs | General idea. The shipped packs are banking. |
| ALM | Maturity buckets, gap ladder, cashflow ladder, behaviour profile, betas, curves, FTP, rate shock, duration and EVE | Banking add-on. |
| Risk and regulatory | IRRBB six scenarios, LCR/NSFR, ECL and IFRS 9, CL classification, overdue classification, provisioning, limits | Banking add-on. |
| Islamic | Mudaraba profit distribution, PSR (`islamic.rs`) | Banking add-on. |
| Banking chart templates | Gap ladder, NII bridge, yield curves, CL migration and so on (`charts/templates.rs`, 1,530 lines) | Banking add-on. |

Size check (non-test lines): banking calculation modules about 8,200; banking screens about 5,000; banking chart templates about 1,500; so about 15,000 of 92,000, or 17%. The remaining coupling is inside shared files: the banking steps in the `TransformStep` list (`models.rs`), their compiler branches in `engine.rs` (around 15 places call `banking::`), the Banking menu and tool modals, recipe code generation in `macros.rs`, and the rule data in `assets/`. About 38,000 lines of tests also need sorting into core tests and banking tests.

### What a general product is missing (not in the banking split, but needed)

- **Excel input.** There is no `.xlsx` reader in the dependency list. For a general BI tool it is the most common input after CSV. Needs calamine (MIT). You approved this on 29 Nov; all connector and chart dependencies are pre-approved.
- **JSON and newline-delimited JSON input**, and later SQLite. Polars already has most of the machinery.
- **Locale-neutral numbers.** Crore and D/M/Y are defaults for Bangladesh. OpenBI should offer Thousand/Million/Billion, lakh/crore, and detect date order from the data, while MicroParquet keeps its defaults.
- **Sample datasets** (synthetic sales, HR, web traffic, finance) so the first run is not an empty screen.

## 2. How to share the core

| Option | What it means | Verdict |
| --- | --- | --- |
| A. Fork | Copy the repo, delete banking, change the UI | No. Two copies drift apart. Every fix and every DS phase must be done twice. |
| B. One repo, build switch | `banking` Cargo feature; two small program entry points sharing one library; banking code compiled out of OpenBI | **Recommended.** Cheapest, safest, one test suite, no duplicated fixes. |
| C. Separate crates (workspace) | `openbi-core`, `openbi-banking`, two shells | Right end state, wrong first step. The `TransformStep` list and `models.rs` mix both worlds, so a clean cut means redesigning them while DS work is touching the same files. Do it after B is stable (see OB6). |
| D. Runtime plugins (DLLs) | Banking loaded from a plugin file | No. Rust has no stable plugin format, it adds signing and version-matching trouble, and it fights the single portable file that is a strength of the app. |

### How B works

1. Cargo.toml keeps a **single additive feature** `default = ["banking"]`, so `cargo build`, `cargo test`, `cargo clippy --all-features`, `rust-analyzer`, and every command in your notes keep working cleanly without mutually-exclusive feature conflicts. `MicroParquet` has `required-features = ["banking"]`. Pivotry gets its own small entry file (`src/bin/pivotry.rs`) built with `cargo build --release --no-default-features --bin pivotry`. A binary-only guard (`#[cfg(feature = "banking")] compile_error!("Build pivotry with --no-default-features");`) inside `src/bin/pivotry.rs` (never in `lib.rs`) ensures a Pivotry binary can never carry banking by mistake while keeping `lib.rs` Cargo-idiomatic. A small `edition.rs` selects Pivotry via `#[cfg(not(feature = "banking"))]` and holds the app name, project file extension, default money unit, `portable_data` folder name, and whether banking exists. (Updated 1 Dec 2026: single additive `banking` feature instead of mutually exclusive `banking` + `general`.)
2. Before anything is switched off, two shared helpers move out of banking into core, because core code already uses them: `banking::weighted_rate_exprs` (used by the engine, `pivot_table.rs`, `summary.rs` and `chart.rs`) and `rules::data_dir` with `write_text_if_missing` (used by `project.rs`, `tab_jobs.rs`, `sort_lists.rs`, the engine and the dashboard files). Then the banking modules in lib.rs, the banking steps, their UI and the banking chart templates are wrapped in `#[cfg(feature = "banking")]`. The OB1 checklist of files to touch: `commands.rs`, `workspace.rs`, `macros.rs`, `tool_runs.rs`, `packs.rs`, `headless.rs`, `whatif.rs`, `charts/templates.rs`, the models and engine step lists, and the tests. `build.rs` filters the assistant's guide notes by feature. MicroParquet keeps its `.mpproj` extension; Pivotry has its own and also opens `.mpproj`.
3. **Old files must still open.** The step list gets one new catch-all step, "Unavailable step (needs the Banking add-on)", that keeps the original settings untouched. An OpenBI user who opens a MicroParquet project sees the step greyed out and saved back unchanged, never silently dropped. New fields get `#[serde(default)]` as usual.
4. Menus, command palette, rail, assistant guide notes and the Help index are built from a registry that each module adds itself to, so the shell never names a banking tool.
5. CI builds and tests both configurations. Polars and the other dependencies compile once and are shared; only our own crate is built twice, so cache the build. A lint fails the OpenBI build if any banking word appears in a user-facing string.
6. The numbers do not change. The calculation tests in `tests/review.rs` and the banking phase tests run in the MicroParquet configuration exactly as now.

Future add-ons (for example a Retail or Insurance pack) follow the same pattern: a feature plus data files in `portable_data/`.

### Is it a good idea to make two apps from one repo?

**Yes, for now, and with eyes open.** It is the normal way to ship a lite and a full edition of a product, and it is far cheaper than two repos. It does bring real complications. Here they are, with how bad each is and what to do.

| Complication | How bad | What to do |
| --- | --- | --- |
| Build and test time | Smaller than feared. The heavy dependencies (Polars, egui) are compiled once and shared by both programs; only your own crate is built twice. Optional heavy connectors such as DuckDB would add to this. | Shared build cache in CI. Run the full banking tests only in the MicroParquet configuration. |
| A change to shared code can break the other program | Medium | CI builds and tests both configurations on every change. A change is not done until both are green. |
| Two release streams | Medium | Separate tags and release notes (for example `openbi-v0.1.0` and `mp-v1.15.0`), two release workflows, two zips. |
| Confusing the public repo | Medium. Users and issues for both products land in one place. | Rename the repository to the new product name later (GitHub redirects the old address), use labels and issue templates per program, and keep a clear "MicroParquet is the banking edition" section in the README. |
| Settings and saved data clash | Low | Each program has its own `portable_data` folder name and its own settings file. Project files open in both (banking steps are kept, greyed, in OpenBI). |
| `cfg` clutter in the code | Medium. Many `#[cfg(feature = "banking")]` marks make the code harder to read. | The menu and guide-note registry in OB1 keeps most gating to module boundaries. The later crate split (OB6) removes it. |
| The guide book and README must be kept in two versions | Medium | Notes are tagged general or banking in the build; the program compiles in only its own. |
| **You are one person maintaining two products** | **The biggest one** | Keep MicroParquet as the thin banking edition on top of OpenBI. Add no banking feature that needs core changes without checking OpenBI still builds. Be prepared that after OpenBI launches, most of your time goes there. |

When would one repo stop being the right answer? If outside contributors arrive for OpenBI and do not want banking code in their checkout, or if you decide to sell or licence the banking add-on. At that point, do the crate split (OB6) and move the banking crate to its own repository. Nothing done now blocks that.

## 3. What gets stripped, renamed or generalised

- **Removed from OpenBI:** all items marked banking above; `assets/rules`, `assets/policy`, `assets/ecl_params`, `assets/liquidity_maps`, `assets/islamic`, `assets/report_templates/cl1.json`; about 45 guide notes (gap ladder, IRRBB, ECL, FTP, CL and so on); banking README sections and screenshots; the Banking menu.
- **Renamed:** "Banking audit" becomes "Data audit"; "Banking templates" becomes "Chart templates"; Crore wording becomes a unit setting; the window title, CLI help text and `Cargo.toml` description.
- **Generalised:** number and date defaults (see above); the "fail loudly" rule stays as a product promise (an unreadable value stops with a message, it is never treated as zero), because it is a real strength against other BI tools.
- **Kept as-is:** offline everywhere, no telemetry, one portable executable, `portable_data` next to it.

## 4. Data connectors and chart extensions

You approved new dependencies for connectors and charts. **One principle holds the design together: every source is imported as a snapshot** into a Parquet cache inside the project, and everything after that runs on the snapshot. That keeps OpenBI offline, fast on 8 GB, repeatable (the same file gives the same answer tomorrow), and in line with the "fail loudly" rule. A **Refresh** button re-runs the source and, before replacing anything, reports rows added and removed and any column that vanished or changed type. Live queries against someone else's server are not planned: they would tie the app's speed to that server and make offline use impossible.

### Sources, in three waves

| Source | How | New dependency | Risk | Wave |
| --- | --- | --- | --- | --- |
| CSV, TSV, Parquet | Have it | None | None | Done |
| Excel (.xlsx, .xls, .xlsb, .ods) | Sheet picker, header-row detection. Merged cells and numbers stored as text are shown to the user, never guessed. | calamine (MIT, pure Rust) | Low | 1 |
| JSON, newline-delimited JSON, Arrow IPC, Avro | Preview, then flatten nested fields into columns | Mostly Polars feature flags; check that they compile with the current pin | Low | 1 |
| Folder of files | Append all files with the same columns, add a "source file" column | None | Low | 1 |
| Paste from clipboard, fixed-width text, HTML table files | Own code | None | Low | 1 |
| SQLite | Table picker or SQL; read-only | rusqlite (bundled C library, small) | Low | 2 |
| Any database with an ODBC driver (SQL Server, Oracle, DB2, Access and more) | Table picker or SQL; uses the drivers IT has already installed (Windows has the driver manager built in) | odbc-api | Medium. Drivers must be installed; macOS needs unixODBC. | 2 |
| PostgreSQL, MySQL and MariaDB native | Table picker or SQL | postgres and mysql crates (pure Rust; TLS adds a few more) | Medium | 2 |
| DuckDB files | Open a .duckdb file, pick a table or run a query | duckdb crate with the bundled build | **High on build time and size.** The bundled build compiles DuckDB itself (long build, a much larger program). Put it behind its own feature, in a "Full" build. | 3 |
| PDF tables | Text-based PDFs only. Detect table regions, show them over the page, let the user fix column boundaries, then import. Never imports unseen. Scanned PDFs need OCR, which is not planned. | One of the Rust PDF crates (pdf-extract, pdfsink-rs and a pdfplumber port exist; accuracy is unproven, so start with a spike on your real PDFs) | **High on accuracy.** | 3 |

**Changed after your answers (29 Nov):** databases (SQLite, ODBC, PostgreSQL, MySQL) move to a later "Future" wave, since you have no immediate need. PDF import moves forward, because Bangladesh Bank publications are your main real use. DuckDB goes in a separate Full build, as you agreed.

Not planned: cloud services (Google Sheets, REST APIs, SaaS), because the product promise is offline.

**Rules for every connector:** passwords never go into a project file (ask each time, or use the Windows credential store); connections are saved as profiles without secrets in `portable_data`; database access is read-only and anything other than a SELECT is refused with a plain message; large results stream into Parquet in chunks so 8 GB is never exceeded; the existing PII masking can be applied during import; and every import shows a preview and a problems list before data lands.

### PDF import, built around Bangladesh Bank publications

I read three current issues: *Major Economic Indicators: Monthly Update* (September 2025), *Monthly Economic Trends* (February 2026, whose tables IA and IB are the "Selected Economic Indicators"), and the *Monthly Report on Workers' Remittance Inflows* (August 2026).

**The good news:** all three are text PDFs, so no OCR is needed. Units are stated (the remittance report is all million USD; Major Economic Indicators is mostly BDT crore).

**The bad news:** the layouts defeat any automatic "find the tables" approach.

- Wide tables split across pages, with row labels on one page and values on the next (remittance Annex-II, III, IV and V).
- Each row printed as two lines: the values, then the percent changes in brackets (Major Economic Indicators money and reserve-money tables).
- Fiscal-year labels on their own line above the data ("2024-25P" in Economic Trends IA), and column headers printed after the data, split or rotated.
- Subtotal and total rows mixed into the data; two side-by-side tables sharing one Rank column.
- Inconsistent labels in the same report: "Barishal" and "Barisal", "Sept" and "September", "2014-15" and "2014-2015". P and R markers stuck to dates. Missing values written as "NA", "N A" or "---".
- **The source itself disagrees with itself sometimes.** The same remittance report gives FY 2014-15 as 15,316.91 in Annex-I and 15,553.16 in Annex-II. In Annex-III the 2026-27 row equals the August row. On one page of the district table, the rows were missing from the text layer.

A one-click "find tables in any PDF" would therefore produce silently wrong numbers on exactly these files. **The design is recipes, not guessing:**

1. **A recipe per table.** You make it once. It has anchor text that finds the page ("Workers' Remittance", "Table 4"), the column positions, and row rules: pair a value line with its percent line, carry a fiscal-year label down, tag or drop subtotal rows, stitch a table continued on the next page, map labels through a dictionary (reusing the name normaliser), split P and R into a status column, and treat "---" and "NA" as missing, never zero.
2. **A recipe editor.** It shows the PDF page with its text boxes. You draw the table area, drag the column dividers, tick the rules and watch the tidy result build live.
3. **The monthly run.** Drop the new issue, or a folder of issues, and every recipe runs. Each table reports OK, or "layout changed" when an anchor is missing or the column count differs, and then it opens the editor. A table whose recipe did not match is never imported.
4. **Tidy output in long format**, ready for charts and time intelligence. The columns are indicator, breakdown (country, district or bank), period, value, unit, status (P, R or final), publication, issue and page.
5. **A series store with vintages.** Each issue is appended. When a provisional figure is revised, the latest value is used and the old one is kept. A Revisions view shows what changed between issues.
6. **Checks.** Components are checked against the Total row, months against the fiscal-year total, and the same figure across tables (Annex-I against Annex-II). Differences are listed with page references, and you decide whether to accept them; nothing is "fixed" quietly.
7. **A Bangladesh economic data pack.** Starter recipes for the tables you named ship as data files, not code, so a layout change at Bangladesh Bank can be fixed without a new release. Both OpenBI and MicroParquet can use it. The remittance report says country, district and bank data are also on Bangladesh Bank's data pages and the NSDP portal. Where a series exists there as Excel, import that and use the PDF only for the rest.
8. **The PDF engine.** It needs text with exact positions plus a picture of the page for the editor. My recommendation is PDFium, Google's PDF engine used in Chrome, through the `pdfium-render` crate: it is robust and also draws the pages. The cost is a PDFium DLL (a few MB) beside the program in the zip. A pure-Rust route (lopdf plus our own layout code) keeps a single file, but is more work and less robust. The first session is a spike on the three publications, and it decides between them.

Effort: about 8 sessions (spike 1, engine and row rules 2, editor 2, monthly run with vintages and checks 2, the Bangladesh Bank pack 1).

### Chart extensions

Today there are 12 chart kinds: column and bar, line, area, scatter, bubble, histogram, box plot, waterfall, heatmap, donut, Sankey and treemap (the last two are HTML-only). The bundled ECharts already supports all the kinds below, so no new library is needed; the cost is that each kind must also be drawn by the app's own chart engine and the PDF and PowerPoint exports, which is real work per kind. Recommended order:

1. **Wave A, in the app and all exports:** combo (columns plus a line on a second axis), funnel, gauge and bullet chart, radar, Pareto, and small multiples (the same chart repeated per category).
2. **Wave B, HTML first and clearly labelled:** sunburst, calendar heatmap, candlestick, slope chart, Gantt-style timeline.
3. **Wave C, maps:** a filled map by region. It needs boundary files bundled for offline use (world countries; Bangladesh districts as a sample) and an import for the user's own GeoJSON. Boundary data is large, so it ships as an optional data pack, not inside the program.

The banking chart templates move to the banking add-on; general templates (variance bridge, top movers, rolling trend, target bands) stay.

## 5. UI and process flow, designed from the ground up for BI

**Keep the egui desktop app.** A web or Tauri rewrite would break the offline and 8 GB laptop targets and discard the speed work. What changes is the navigation, the object model and the first five minutes, not the toolkit.

A BI user does not want to "use tools". They want to get from data to an answer to something other people can see. Every screen should answer three questions: what do I have, what can I do next, and what did I just change. Three tools set the bar. Power BI has the page as a canvas and a field list. Metabase gets you to a first answer in seconds. Tableau lets you drag a field and see a chart at once. OpenBI aims for Metabase's speed to a first answer, Power BI's canvas, and what none of them offer: fully offline, one small file, and strict about bad data.

### Ten design principles

1. **Answer first.** From launch to a first chart in under 60 seconds and three clicks, with no setup. This becomes an acceptance test on the 8 GB laptop with a 1-million-row file.
2. **Blocks and canvases.** Data, model, measures and visuals (charts, pivots, KPI cards, tables) are building blocks kept in their own panels. Dashboards and paper reports are canvases that place them by reference. Edit a chart once and every dashboard and report that uses it updates.
3. **Everything is visible and undoable.** Global undo and redo, and a plain-English list of applied steps for every table ("Filtered to 2026", "Joined to Products").
4. **Direct manipulation.** Drag a field onto the canvas to get a chart. Click a column header to act on that column (rename, change type, split, filter, group). No modal tool dialogs for the common 80%.
5. **Suggest, never force.** A recommended chart for the selected fields, suggestion chips ("3 columns look like dates. Convert?"), and every suggestion can be overridden.
6. **Honest data.** Blank, zero, text-in-a-number-column and parse failures look different. A column header shows its count of unreadable values. Refresh reports rows added, rows removed and any column whose type changed before it replaces anything.
7. **Progressive disclosure.** The first layer holds the 80% tasks. The rest lives in the command palette (Ctrl+K) and a More menu.
8. **Calm layout.** Spaciousness rules SP1 to SP10 from your design plan apply unchanged: grey canvas, white pages, flat until hover, collapsible panels, Focus mode, opens maximised.
9. **Same thing, same place.** One inspector on the right for whatever is selected. No popup over the thing you are editing.
10. **Experts are not slowed down.** Keyboard shortcuts for everything, a command palette, and the SQL editor and Python export stay.

### The flow: Connect, Explore, Prepare, Model, Build, Share

No step is compulsory. Many users will only do Connect, Explore, Share. The app never forces an order; a slim "Next" bar suggests the likely next step.

| Step | What the user does | Where it lives |
| --- | --- | --- |
| Connect | Drop a file or folder, or pick a source (Excel, database, PDF and so on). Preview before importing; the schema is shown in plain words with problems listed (wrong types, blank keys, duplicate headers). | Home and the Connect dialog |
| Explore | One click on any table builds an auto-generated page: column profiles, distributions, top values, trends and outliers, each tile with a one-line "why this chart". Keep it or discard it. | Button on Home, on every table and in the palette |
| Prepare | Clean and shape the table. Column-header menus act on one column. The applied-steps list at the right can be reordered, disabled or inserted into. A quality strip above each column shows blanks, distinct count and a mini histogram. | Prepare mode |
| Model | Optional. Link tables by dragging a column onto another, check keys (duplicates are listed), set the shared calendar, define measures. Skipped automatically with one table. | Model mode |
| Build | Make charts, pivots and KPI cards in the Visuals panel, then place them in the Dashboard studio (screen) or the Report studio (paper). | Build mode |
| Share | Present full screen, or export HTML, PDF, PowerPoint, Excel, or the whole project as a package. An email-size check is built in. | Share button and Present mode |

### Your panel design: my view

You proposed separate panels for Data, Model, Pivots, Charts, Measures, Report studio and Dashboard studio, with pivots, charts and measures sent to the two studios.

**Verdict: it is a good design, better than the single "Page" object I proposed earlier, and I have adopted it with five adjustments.** Why it is good:

- It separates **building blocks** (data, model, measures, charts, pivots) from **canvases** (dashboards, paper reports). Tableau (sheets into dashboards) and Metabase (questions into dashboards) work this way, and it is the easiest model to explain to a new user.
- One chart can be reused in several dashboards and reports, and editing it once updates all of them.
- The code already works this way: a dashboard item points at a chart tab or pivot tab rather than copying it (`ItemSource` in `dashboard.rs`). So this is a reorganisation of the screens, not a rebuild, and it removes the riskiest item from the earlier plan (merging object types and converting saved projects).
- Keeping paper reports apart from dashboards is right. Print needs page breaks, repeated table headers and a fixed A4 layout; a screen needs interaction. Power BI keeps a separate paginated-report tool for the same reason.

**My five adjustments:**

1. **Data holds preparation too, not only sources.** Each source leads to one or more tables, each with its plain-English list of applied steps. Otherwise cleaning has no home. Explore and the PDF recipes also start here.
2. **Merge Pivots and Charts into one Visuals panel**, with a filter for Charts, Pivots, KPI cards and Tables. They have the same life (made from data, sent to the studios), users often switch a pivot to a chart, and KPI cards and plain tables need a home anyway. Fewer panels also helps the managers. If you prefer two panels, it costs nothing technically; it is your call, and my recommendation is one.
3. **Measures stay a separate panel, but are defined on the model**, because they need the relationships and the calendar. Every measure appears in every field list. Sending a measure to a studio makes a KPI card or a live number inside text ("Remittance rose 3.8% over July").
4. **The studios can pull as well as receive.** A "Send to…" button on every visual and measure, plus a library pane inside each studio to drag from. Placed items stay linked by default; "Make a copy" gives a one-off variant.
5. **Two modes for two audiences.** Author mode shows all panels (you). Viewer mode shows only the dashboards and reports, read-only (managers). Exports (HTML, PDF, PowerPoint) remain the main way to share.

**The left rail, grouped by the flow:** Home at the top; then **Prepare:** Data, Model, Measures; **Analyse:** Visuals; **Present:** Dashboard studio, Report studio; Ask (the assistant) and Settings at the bottom. Every panel uses the same frame: a list of its items on the left, the editor or canvas in the centre, the inspector on the right.

| Panel | What it holds | Main actions | Built from today's code |
| --- | --- | --- | --- |
| Data | Sources (files, folders, PDFs with recipes; databases later), their tables and applied steps, a quality strip per column | Connect, Explore, clean, refresh | Engine, steps, schema ingestion |
| Model | Table diagram, relationships, shared calendar, key check | Link tables, check keys | `model*.rs`, model calendar |
| Measures | Measure list, formula editor, a test value beside each | New measure, send to a studio | `measures.rs`, `kpi.rs` |
| Visuals | Charts, pivots, KPI cards, tables | Build, "Show as chart" or "Show as pivot", send to a studio | Chart studio, pivot builder |
| Dashboard studio | Dashboards: pages, fixed grid or free layout, page filters, cross-filtering, drill | Compose, present, export HTML, PPTX, PDF | `dashboard.rs` and the Phase 10 work |
| Report studio | Paper reports: A4 or Letter, portrait or landscape pages, header and footer, page numbers, sections, tables that flow over pages with repeated headers, text with live numbers, contents page | Compose, print, export PDF | `pdf_layout.rs`, report packs and MoM commentary as parts; **mostly new** |

**Both Pivotry and MicroParquet share this same 6-panel shell** (decided 1 Dec 2026), so there is only one navigation UX to maintain and users moving between the two apps never face a layout mismatch. In MicroParquet, the banking/ALM tools sit cleanly inside `Data` (the Analyse menu) and the banking templates sit inside `Visuals` and `Report studio`.

### Additions agreed after the openBI comparison (1 Dec 2026)

From the [comparison](https://claude.ai/artifact/WqBckTHWoz1R7381E35fRu), you agreed to add these:

- **Measures panel:** folders; every measure labelled stock, flow or ratio (balances are never summed across dates); time-intelligence presets as ticks (MTD, QTD, YTD, same period last year, rolling); red/amber/green target bands stored on the measure and reused by KPI cards. In OB3a, one extra session.
- **Visuals panel:** a fields pane (measures and dimensions with type icons) and a shelf bar for rows, columns, colour and filters, like Tableau; variance bridges and forecasts listed as visual types. Open items show as tabs across the top, with the full list still in the list pane. The rail is labelled by default and collapses to 48 px icons.
- **Dashboards and reports take only visuals, measures, text and pictures**, never a raw data table (a plain list goes in as a Table visual).
- **Power BI theme import:** read a Power BI theme JSON file into the DS1 theme engine, run the same contrast and colour-blind checks, and list any settings that were not understood. One session, in DS1.
- **Template gallery:** 6 to 8 built-in dashboard and A4 layouts (KPI row with a 2 by 2 grid, filter sidebar with a hero trend, variance bridge page, regional mix, board-pack page). Two sessions, in DS2.
- **Pass/fail gates after each phase** (listed under the roadmap).
- **Not now:** a `.pbit` layout importer goes under "Later, if asked", because that format is undocumented and keeps changing.

### Added after testing the prototype (1 Dec 2026)

You tested the final prototype and found three gaps. All three are now in the prototype and in the plan.

- **Closing balance for stock fields.** A balance in Values now offers *Closing balance* (the last month in the cell), *Average of month-ends*, and *Average daily balance* (greyed out until the data has daily rows; it carries the last balance forward over days with no data, as decided in Phase 9). A stock field starts as Closing balance, and the warning about adding months together has a one-click fix. Sum stays available for people who really want it. This reuses the Phase 9 engine, so it is cheap.
- **Pivots and charts across related tables.** The main table is chosen first; category fields from tables linked in Model (many-to-one) are listed under it, such as Zone from Region master or Product group from Product master. A row with no match shows as “(no match)” with a count, and a lookup that has duplicate keys is refused with the key named. Numbers from a lookup table (such as a target) are not offered in Values, because they would repeat on every row and give wrong totals. Actual against target is done with measures that share a dimension, which is a later step in OB3a.
- **Drill down in charts.** The chart dialog has a Drill down list (for example Region, then Product, then Segment, or Quarter, then Month). On a dashboard a click opens the next level and a path above the chart goes back up; a switch chooses between drilling and filtering the other tiles. Pivots get matching expand and collapse of nested rows.

### Added after the second review (1 Dec 2026): deeper pivots and filter-aware measures

**Deeper pivots.** Feasible, and mostly already built. The engine has no limit of three Rows fields (the only limit is the size of the result, 200,000 rows), and the Excel-style Nested layout in MicroParquet already steps down one indent per level. The stop after one sub-level was in the prototype only. In the build, OB3a removes any limit in the new pivot panel and adds tests with five Rows fields for the screen and for the Excel, PowerPoint, PDF and HTML exports, so every level indents. Cost: half a session.

**Measures that follow rows, columns and filters.** Feasible in two steps.

- **Step 1, already in the engine.** Named measures (a base column with its own filters, a ratio, and a plan or target measure) can already be put in a pivot's Values and in a chart, and each cell is worked out from that cell's row and column values plus the pivot filters. OB3a puts them in the new Values and Value shelves as a Measures group in the fields pane, and a test checks that a measure under a dashboard filter equals the same measure worked out on the filtered data. Cost: one and a half sessions.
- **Step 2, new: formula measures (OB3d).** What is missing next to Power BI is a small formula language: arithmetic between measures; a fixed filter such as Region = Dhaka; ALL(Region) to ignore the row filter, which gives share of total; a safe divide that says why it cannot divide by zero; and rank and running total. It is built in four parts: formula parser, evaluator in the cell's filter context, formula editor with a live test, and tests against hand-worked numbers. Cost: five sessions, and the evaluator is the one place to use Opus. The risk is speed on an 8 GB laptop: ALL() on a deep pivot would be slow if each cell were worked out alone, so the evaluator groups each distinct measure and context once.

In all, the second review adds 7 sessions: 2 inside OB3a and 5 for OB3d.

**Visual identity:** a neutral deep-teal or indigo accent, not the bank's royal blue. The DS1 theme engine builds the whole palette from one colour, so MicroParquet keeps royal blue and OpenBI gets its own. Decide the accent during DS1 by looking at two candidates on the 16 baseline screens. Light theme by default, dark designed together, as planned.

## 6. Fit with the design system overhaul

The design plan (DS0 to DS9, about 26 sessions) is almost entirely about the shared core: tokens, tiles, charts, speed, components, views, auto-explore, exports. Almost none of it is banking-specific, so it should go ahead as planned and OpenBI should ride on it. Changes I recommend:

| Plan item | Change |
| --- | --- |
| Before DS0 | Add **OB1** (the build switch, 3 sessions, no visible change). Reason: with the banking screens gated, the DS lint, screenshot harness and kit conversion only need to restyle what ships in both programs, and the banking screens (about 5,000 lines) can be restyled later in one batch. Starting DS first and splitting later means touching the same files twice and risks merge conflicts. |
| DS0 screenshot harness | Run it for both configurations. 16 screens for OpenBI will differ (no banking screens, sample data instead of ALM data). |
| DS1 theme engine | Themes become per program. Bank themes in DS8 move to the banking add-on. |
| DS5.5 start screen | Design it once, as the OpenBI Open step. MicroParquet reuses it. |
| DS6 auto-explore | Make it the OpenBI headline feature. It must work on any table with no banking knowledge, so test it on non-banking sample data first. |
| DS8 | Split: accessibility and density are shared; bank themes are MicroParquet only. |

## 7. Naming, branding and licence

### The name

**"OpenBI" is taken** (a GitHub project of that name, an "openbisolutions" project on SourceForge, and many generic uses of "open source BI"). Keep it only as a working title. I checked a list of candidates for existing GitHub repositories with that name and for crates.io names. Single dictionary words are crowded; coined or compound names are much safer.

| Candidate | Idea | GitHub repos with this name | crates.io | Note |
| --- | --- | --- | --- | --- |
| **Pivotry** | Pivot plus the "-ry" of a workshop; says what BI users do | 0 | Free | **My first choice.** Short, easy to say, no existing project found. |
| Chartloom | Charts woven from data | 3 tiny repos (top one 1 star) | Free | Good, slightly generic. |
| Datakiln | Raw data fired into something solid | 3 tiny repos (top one 2 stars) | Free | Distinctive; the meaning is less obvious. |
| Datalantern | Light on your data | 2 tiny repos | Free | Friendly; long. |
| Tabloom | Tables that bloom into charts | 29 small repos (top one 2 stars) | Free | Reads as a tab-management tool. |

**Avoid:** Quarry (about 1,800 repositories), Tabula (an established 7,500-star tool for pulling tables out of PDFs, which collides with the PDF feature), Fathom (an 8,000-star analytics product), and Cairn, Strata, Kestrel, Tessera, Lumio and Prism (all crowded).

**Not checked, and needed before you commit:** trademark registers (Bangladesh DPDT, and a free search at EUIPO and USPTO), domain names (I could not check them from here), app stores and a plain web search. Pick two or three favourites and check those first. If none of these feels right, tell me the feeling you want (calm, sharp, friendly, technical) and I will do another round.

### Datakiln or Pivotry: the marketing view

| Test | Pivotry | Datakiln |
| --- | --- | --- |
| Says what it does | **Yes.** "Pivot" is the word Excel users already use for analysis. | No. The kiln metaphor needs explaining. |
| Fits you and non-technical managers | Familiar word, easy to say | "Kiln" is uncommon English for many readers, in Bangladesh and elsewhere |
| Easy to spell and remember | Spelled as it sounds | Your own message spelled it "Dataklin". That is real evidence people will misspell it, which hurts search and word of mouth. |
| Category signal | Analysis and BI | Sounds like a data-pipeline or ETL tool |
| Distinct and ownable | No project found; the neighbours are "Pivotal" and the startup word "pivot" | Slightly more distinctive |
| Brand story and logo | The craft ending of "artistry"; a logo of a turning grid | Strong: fire turns raw clay into something solid, as raw data becomes a trusted report |
| Main risk | Read as "only pivot tables". A tagline fixes it. | Misspelling and explaining |

**Recommendation: Pivotry.** For a product whose job is to be understood quickly by managers, a name that says what it does beats a clever metaphor. Tagline ideas: "Pivotry: offline BI for people who outgrew Excel pivots" or "Pivotry: from spreadsheet to dashboard, on your own laptop." Before going public, check the pivotry .com, .app and .io domains and the trademark registers (classes 9 and 42).

### Branding, licence and rules

- **Licence:** keep MIT for the core. All code is yours, the repository is public already, and MIT is the most adoptable choice for a lightweight tool. The banking add-on can stay MIT in the same repository (simplest) or be moved to a separate repository or commercial licence later. Already-published MIT versions stay MIT forever, so decide before the banking code is the thing people copy.
- **Third-party notices** carry over: Source Sans 3 and JetBrains Mono (SIL OFL 1.1, bundled unmodified), Phosphor icons, egui, Polars, ECharts (Apache-2.0, its NOTICE file must ship). Add calamine's notice if Excel input is approved.
- **Contribution rules:** add a CONTRIBUTING file and a code of conduct; require sign-off (DCO) rather than a licence agreement. Keep the "nothing leaves the machine" promise in the README as a project rule.
- **Employer check (not legal advice):** you built this for your own use around your bank work. Before presenting a public general product, confirm your employment terms do not give the bank rights over software built with its data or processes. Use only synthetic sample data in the repository, as now, and no bank names, logos or colours in OpenBI.
- **README and website:** a new README with the six-verb flow, three screenshots, a comparison paragraph (offline, single file, 8 GB laptop, strict about bad data) and an honest list of what OpenBI is not (no server, no sharing portal, no live database connections yet).

## 8. Roadmap with rough effort (Milestone-Ordered)

Sessions are the same size as in your design plan (one or two task IDs each). Totals are estimates, not promises. High-uncertainty items (**OB2p** Bangladesh Bank PDFs and **OB3d** DAX-style formula measures) are placed in **Milestone 2 / 3** so they cannot block Pivotry's first usable release (**v0.1**).

### Milestone 1 — Pivotry v0.1 Public Preview (~48 sessions, incl. 24 shared DS sessions)

| Order | Phase | Sessions | Share of a weekly limit (rough) | Result |
| --- | --- | --- | --- | --- |
| 1 | OB0 Decisions (open questions in section 9) | 0.5 | about 5% | Settled |
| 2 | OB1 Split (move shared helpers to core, `edition.rs`, single additive `banking` feature with binary-only guard in `src/bin/pivotry.rs`, registry for menus and guide notes, catch-all step, keep `.mpproj`, CI for both) | 3 | about 25% | Pivotry builds with no banking; MicroParquet unchanged and all current tests pass |
| 3 | DS0 to DS5 (as planned, plus Power BI theme import in DS1 and the template gallery in DS2; DS5 focuses on reusable inner view components) | 18 | about 180% (two weeks) | One look, fast, component kit, reusable inner views, themes and templates |
| 4 | OB2 General data (Excel, JSON, Arrow, Avro, folder append, clipboard, HTML tables; locale-neutral units and date detection; sample datasets; rename pass) | 4 | about 30% | Pivotry opens what a general user has |
| 5 | DS6 Auto-explore (generic first, tested on non-banking data) | 3 | about 25% | One click to a starter dashboard |
| 6 | OB3a Panel shell (Home, rail, the six panels, Send to and library panes, tabs for open items, Measures with folders, kinds and targets, Visuals fields pane and shelf bar, closing and average balances, pivots and charts across linked tables, drill down, any number of Rows fields with every level indented, named measures in Values, global undo, Viewer mode) | 11 | about 110% | Your 6-panel design, working on today's objects |
| 7 | DS7 Export fidelity (parameterize `DS7.2` PDF orientation, margins, headers/footers and repeating table headers for `OB3c`) | 3 | about 30% | PDF, HTML, PPTX, Excel look like the screen |
| 8 | OB3c Report studio (A4 portrait & landscape paper pages built on `DS7.2`, flowing tables with repeated headers, live numbers in text, sections, contents page, PDF) | 5 | about 50% | Paper reports designed in the app |
| 9 | OB4 Release v0.1 (Pivotry name, icon, README, release workflow producing Standard zip plus MicroParquet, notices) | 2 | about 15% | First public Pivotry v0.1 release |

### Milestone 2 — Pivotry v0.2: Publications & Expanded Visuals (~11 sessions)

| Order | Phase | Sessions | Share of a weekly limit (rough) | Result |
| --- | --- | --- | --- | --- |
| 10 | OB2p PDF publications (1-session spike can optionally run in parallel after OB2; engine and row rules, recipe editor, monthly run with vintages and checks, Bangladesh Bank pack) | 8 | about 65% (50 to 100%) | Major Economic Indicators, Economic Trends IA/IB and the remittance report as tidy series |
| 11 | OB3b Chart wave A (combo, funnel, gauge and bullet, radar, Pareto, small multiples) | 3 | about 30% | Six new charts in the app and all exports |

### Milestone 3 — Pivotry v0.3: Formula Measures, Polish & Growth (~16–18 sessions)

| Order | Phase | Sessions | Share of a weekly limit (rough) | Result |
| --- | --- | --- | --- | --- |
| 12 | OB3d Formula measures (formula language with fixed filters, ALL for share of total, safe divide, rank and running total; editor with live test; evaluator that follows the cell's rows, columns and filters) | 5 | about 50% | Power BI style formula measures in pivots, charts, cards and report text |
| 13 | DS8 and DS9 (accessibility, density, bank themes for MicroParquet, hardening) | 3 | about 30% | Both programs polished and accessibility-verified |
| 14 | Later (DuckDB in the Full build 2; chart waves B and C with maps 3; crate split 3; `.pbit` importer 2 if asked) | 8 to 10 | about 70 to 90% | Growth |
| 15 | Future (databases: SQLite, ODBC, PostgreSQL, MySQL, with Refresh and change report) | 4 | about 35% | When you need it |

To the first public release (**Milestone 1**, rows 1 to 9), about **49.5 sessions** (of which 24 are the shared DS0 to DS7 overhaul that MicroParquet gets too)—down from 66 sessions by deferring the two highest-risk items (`OB2p` PDF engine and `OB3d` formula evaluator) to v0.2 and v0.3. That is roughly **4 to 5 weeks of a full weekly limit**, or about **6 to 7 calendar weeks** with buffer.

**How the usage share is worked out (an assumption, not a measurement).** I cannot see your plan or your usage meter. The column assumes one session of the usual size (one or two task IDs, lean rules, Opus) uses about 8% of a week, so about 12 sessions fill a week; sessions heavy on screenshots and design (DS phases, the panels, charts, exports) are counted at about 10%. Phases 9 to 14 of MicroParquet went through in about three days (24 to 26 Nov), so your real allowance may be larger. After the first two OB1 sessions, note the change on your usage page and I will rescale this column.

**Pass/fail gates (from the openBI comparison):**

- **After OB1:** `cargo test` (MicroParquet), `cargo test --no-default-features` (Pivotry), and `cargo clippy --all-features` all pass with no warnings; Pivotry builds without banking; building `pivotry` with `banking` enabled fails via the binary-only guard in `src/bin/pivotry.rs`; a MicroParquet project with banking steps opens in Pivotry and saves back unchanged.
- **After OB2 (and later OB2p):** import tests on real Excel, JSON, and a Power BI theme file (and in v0.2, the three Bangladesh Bank PDFs, including a changed-layout issue that must be refused, not guessed).
- **After OB3a:** screen tests for all six panels in light and dark; dashboards and reports can only insert visuals, measures, text and pictures.
- **After OB3c:** A4 portrait and landscape PDFs, repeated table headings, live numbers matching the measures.

## 9. Decisions and questions for you

**Settled (29 Nov – 1 Dec 2026):**

1. Excel input and all connector and chart dependencies are approved (DS0–DS9 itself adds no new crates).
2. The banking code stays public and MIT in the same repository (single additive `banking` Cargo feature).
3. OB1 comes before DS1.
4. "OpenBI" is replaced by **Pivotry** (pending domain and trademark check).
5. The first user is you; the readers are non-technical managers. That means Author and Viewer modes, and dashboards and reports that explain themselves.
6. Both MicroParquet and Pivotry share the new look **and** the new 6-panel navigation shell (banking tools sit in Data/Analyse and banking templates in Visuals/Report studio).
7. Standard and Full (with DuckDB) builds.
8. Databases are deferred to the Future wave.
9. PDF import targets Bangladesh Bank publications first (Milestone 2 / v0.2, with an optional early spike).
10. Your panel design is adopted, with the five adjustments in section 5.
11. Milestone 1 ships Pivotry v0.1 before `OB2p` (PDF publications) and `OB3d` (DAX-style formula measures).

**Assumed unless you say otherwise:** snapshot imports, not live; Windows and macOS; English with the computer's number style plus a switch for lakh and crore; Power BI and Excel users as the comparison; purely open source for now.

**Open questions** (defaults in italics):

1. **Name:** Pivotry? *Default: yes.*
2. **Pivots and Charts:** one Visuals panel, or two panels as you first drew it? *Default: one.*
3. **Report studio:** which paper reports will you make first (a monthly economic brief, an ALCO-style pack, a management MIS)? Which paper size? *Default: A4, portrait with landscape pages allowed, PDF output.*
4. **Managers:** will they install the app and use Viewer mode, or only receive files (HTML, PDF, PowerPoint)? *Default: files first, Viewer mode later.*
5. **Bangladesh Bank Excel:** do you know whether any of these series are already offered as Excel on the Bangladesh Bank data pages? *Default: I check during the PDF spike.*
6. **PDFium:** is a DLL beside the program in the zip acceptable? *Default: yes.*

## 10. Risks

- **Test time doubles** (two build configurations). Mitigate with caching and by running the banking tests only in the MicroParquet configuration.
- **Hidden banking wording** inside shared code and error messages. The OB1 lint and a manual read of the 16 baseline screens catch it.
- **Scope creep toward a server product.** Pivotry is a desktop tool. Anything needing a server, accounts or a network is out of scope and stays out.
- **Speed on the 8 GB laptop.** Nothing here makes it slower; a smaller Pivotry build should be slightly faster to start. DS3 measurements on the office laptop remain the test that counts.
- **Dependency weight.** DuckDB and some database drivers are large. Keep them behind features so the Standard build stays small and quick on the 8 GB laptop.
- **PDF table accuracy.** Extraction from PDFs is heuristic. The mitigation is the preview-and-confirm screen, plus a spike on your real PDFs before the feature is promised (and keeping `OB2p` in v0.2 so it cannot block v0.1).
- **One maintainer, two products.** Scope is controlled by the milestone roadmap: a usable v0.1 preview ships before breadth (`OB2p`, `OB3d`, databases).
