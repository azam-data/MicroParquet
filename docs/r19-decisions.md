# R19 decisions (final release audit)

Main at e2d116d (after R18, PR 57), CI green. The checks are the 3 Dec audit's (build review doc, "Final audit of main"), run again on
the owner's real files. The files are never committed: `R19_FILES=<folder> cargo test --test r19_release_audit -- --nocapture`
(folder with `synthetic_2000_rows.csv`, `branch_master.csv`, `branch_master_duplicate.csv`, `synthetic_file.xlsx`), and
`R16_JUL_PDF=<31Jul2026.pdf> cargo test --test r16_pdf_wizard`.

## Real files

| File | Check | Result |
| --- | --- | --- |
| Deposit CSV, 2,000 rows | Auto-Explore row count, blanks per column, every card | 2,000 rows (not the ~100 on screen); blanks equal Polars for every column; all 7 cards give a number, no "uses the model of a project" error. Total Balance 2,099,558,191.4326 = Polars closing balance on 31 Oct 2026. |
| Deposit CSV + branch master | `CALCULATE(SUM(Balance), 'Branch master'[Region] = "Dhaka")` | 431,048,502.12 = Polars left join + filter (same as the owner's R11 check). |
| Duplicate branch master | Same measure | Refused: "'Branch master' has 1 duplicate key. Open Model ▸ Key check to see it." |
| 31 Jul 2026 remittance PDF | Wizard recipe, columns, values | Pass (Agrani 01-04 July 25.63, Grand Total 2,858.68). |
| Multi-sheet workbook (11 sheets) | Every sheet opens | **Failed: every sheet refused** ("Worksheet XML 'xl/xl/worksheets/sheet1.xml' missing"). Fixed, see below. After the fix all 11 open; each sheet's merged cells are reported; the 2 number columns found equal openpyxl. |

## Fixed in R19

- **Excel sheets with root-relative targets.** The workbook's relationships say `/xl/worksheets/sheet1.xml` (Python's openpyxl and
  some other tools write this). The reader put `xl/` in front, so no sheet opened. A target starting with `/` is now read from
  the package root; a relative one is still read from `xl/`. Test: `r19_workbook_with_root_sheet_targets_opens` (fails without
  the fix).
- **Design-screen pictures (R18 open item).** The 16 canonical screens were drawn with the screen-test defaults (old shell,
  Crore, a model KPI card with no project), so Pivotry's pictures showed the old toolbar, "BDT Crore" and the KPI error. The
  harness now draws the app as a user gets it: new shell, the edition's own units and plain-file rules, KPI cards made as
  "Quick measure from a column" makes them (whole table), tabs named "Sales"/"Loans", the chart and pivot tabs by what they
  show. S15 is now the real Auto-Explore result and S16 the real Design kit (both were DS0 placeholders). Both editions'
  pictures in `docs/design/shots/r18/` are retaken (light checked here; dark written, for the owner).
- **Visuals: an open chart was "too small to draw" at 1320×740.** The shelves and the Saved visuals list left the chart about
  170 px. The list now starts folded when it would leave the chart or table under it less than 300 px
  (`theme::VISUALS_MIN_CONTENT_H`); its heading opens it. On the office laptop (1536×864 at 125% = about 1229×691) this is the
  usual case.
- **Top bar showed a scratch file name** ("chart_tab_12970_1796….parquet") when a chart tab was active outside a project. It now
  shows the tab's title.

## The 3 Dec audit items

| # | 3 Dec finding | Now | Where it was closed |
| --- | --- | --- | --- |
| 1 | Auto-Explore counts the rows on screen | Whole table, checked on the real CSV above | R2 |
| 2 | Explore charts are text boxes; KPI error | Real chart tiles; cards work on a plain file (real CSV above) | R2, R3 |
| 3 | Add to dashboard adds a text box, overlapping | Chart tile in the next free slot; source table saved | R3 |
| 4 | Report studio is one fixed form | Block designer, header/footer, paginated engine tables, charts in PDF | R12, R13 |
| 5 | Shelves always Sum; Filters unused | Per-field aggregation, closing balance, filters | R4 |
| 6 | Viewer mode not read-only | Every edit refused (test) | R9 |
| 7 | Two measure systems, no list | One list, Explain, linked tables, Send to | R10, R11 |
| 8 | No PDF wizard | Wizard + recipe editor; real PDF above | R16, R16b, R16c |
| 9 | Undo covers little | Dashboard, report, Auto-Explore in Ctrl+Z | R9, R17 |
| 10 | Chart studio copies the table | Polars group-by, result only | R15 |
| 11 | Banking tools in top-bar Analyse | In Data ▸ Analyse | R17 |
| — | CI red, ~50 warnings | CI green on main; 0 warnings, enforced in CI | R1, R17 |
| — | UI deviations (top bar, rail, inspector, units, Home, Visuals, charts, internal names) | Closed; pictures above | R5–R8, R14 |
| — | DS after-pictures | Retaken in R19 (above) | R18, R19 |

## Still open (for the owner)

- **Office-laptop speed check** (DS3 benchmark on the Windows build; `docs/design/ds3-perf.md` still has only cloud numbers).
  Owner's item in the plan.
- **Windows SmartScreen** blocks both unsigned apps on the office laptop (no admin). Release risk; a later session (code signing,
  IT allow-listing, or unblocking the zip before extracting).
- **Zip smoke test** of the Windows builds by the owner (the sandbox cannot download or run them).
- **Report-style Excel sheets.** The workbook's sheets are reports (a title, blank rows, several blocks per sheet), so the importer
  finds a header row but most columns come in as text. Nothing is turned into a wrong number, but making a table needs Data
  steps. A "pick the cell range" step in the Excel import (like "Mark a table" for PDFs) would fix this; not built here.
- **Auto-Explore on raw CBS names.** "Crirte" is not known as a rate by its name, so Explore shows "Total Crirte" (a sum of
  rates) until it is renamed in the schema screen, as the owner decided on 7 Dec. Shelves and measures follow the rename.
- Known limits carried from earlier sessions: report tables stop at 100,000 rows; Gauge/Bullet and the other made-up-input forms are
  refused on dashboards and reports; formula measures are not on chart tabs or the Visuals shelves; no contents page for
  designed reports; MicroParquet's Classic layout switch stays for this release.

## Not run here

- The full `cargo test` of both editions (lib and integration tests): CI runs it on the PR. Locally: both bin suites (485 and
  426 passed), `r19_release_audit`, `r16_pdf_wizard`.
