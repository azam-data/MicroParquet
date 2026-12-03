# Pivotry & MicroParquet Shared-Core Progress

Branch: `feat/pivotry-shared-core`
Plan: [`docs/pivotry-plan.md`](pivotry-plan.md) · Design plan: [`docs/design-system-plan.md`](design-system-plan.md)

## Milestone 1 — Phase OB0 (Decisions)

| Task ID | Status | Summary |
| --- | --- | --- |
| OB0 | Done | Settled (1 Dec 2026): all 6 defaults in Section 9 of `docs/pivotry-plan.md` approved (Pivotry name, single Visuals panel, A4 portrait/landscape Report studio, files-first sharing, BB Excel check during PDF spike, PDFium DLL beside exe). Single additive `banking` Cargo feature (`default = ["banking"]`) with release-only `compile_error!` + debug panic stub in `src/bin/pivotry.rs` so bare `cargo test` and `cargo clippy --all-features` pass without extra flags. |

## Milestone 1 — Phase OB1 (Shared-Core Split)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB1.1 | Done | `5a54882` | Moved shared helpers out of `src/banking.rs` and `src/rules.rs` into core: `data_dir`, `set_data_dir_override`, `write_text_if_missing`, `UsedFile`, `note_used_file`, `track_used_files` -> `src/paths.rs`; `weighted_rate_exprs` -> `src/summary.rs`; `Shade` -> `src/models.rs`; `guess_account_column` -> `src/problems.rs` (re-exported in `banking.rs`/`rules.rs` for backward compatibility). Updated all core callers. |
| OB1.2 | Done | `5984658` | Added single additive `banking` Cargo feature (`default = ["banking"]`), `required-features = ["banking"]` on `MicroParquet`, `src/edition.rs` (`APP_NAME`, `PROJECT_EXT`, `PORTABLE_DIR_NAME`, `HAS_BANKING`, etc.), extracted `src/app.rs` from `src/main.rs`, and added `src/bin/pivotry.rs` with binary-only release `compile_error!` guard + debug panic stub. |
| OB1.3 | Done | `54de037` | Added catch-all `TransformStep::Unavailable { kind, raw }` with lossless custom `Serialize`/`Deserialize` (preserving original JSON verbatim while still failing loudly on malformed known steps), pass-through execution in `engine.rs`, safe handling in `macros.rs`/`steps_edit.rs`, and greyed-out non-editable display in `ui/steps.rs`. |
| OB1.4a | Done | `f006c47` | Gated the 12 banking library modules (`banking`, `behaviour`, `cashflow`, `cl1`, `betas`, `curves`, `ecl`, `irrbb`, `islamic`, `liquidity`, `overdue`, `rules`), banking `TransformStep`/`TabSource`/`CommandId`/`ToolRun` variants, banking chart templates (`charts::templates`, `charts::samples`), and 32 banking guide notes in `build.rs` behind `#[cfg(feature = "banking")]`. |
| OB1.4b | Done | `d776c11` | Gated banking UI modules, `ActiveToolModal` banking variants, `headless.rs` banking paths, and banking render/integration tests behind `#[cfg(feature = "banking")]`; added `tests/phase3/ob1_pivotry.rs` covering `.mpproj` banking-step round-trip and guide filtering. |
| OB1.4c | Done | `a3c7abc` | Aligned edition-dependent test assertions (`l5`, `w5`, `w4`, `a1`, `c3`, `c4`, `d1`, `layout_tests`, `render_tests_ui`) so full Pivotry (`--no-default-features`) lib, integration, and UI render suites pass. |
| OB1.5 | Done | *(this commit)* | Updated `.github/workflows/test.yml` and `.github/workflows/main.yml` for both editions (`MicroParquet` + `Pivotry`, `clippy --all-features`, release binary guard check) and created `docs/pivotry-progress.md`. |

## OB1 Pass/Fail Gates

| Gate | Command | Result |
| --- | --- | --- |
| MicroParquet tests | `cargo test --lib --test review --test phase3` | Pass (28 lib + 60 review + 1,019 phase3 = 1,107 passed, 0 failed) |
| Pivotry tests (`--no-default-features`) | `cargo test --no-default-features --lib --test phase3` + `--bin pivotry` | Pass (27 lib + 698 phase3 + 339 pivotry bin = 1,064 passed, 0 failed) |
| Clippy | `cargo clippy --all-features` | Pass (exit 0) |
| Binary guard | `cargo check --release --bin pivotry` | Pass — fails at compile time with `error: Build pivotry with --no-default-features` in `src/bin/pivotry.rs:4`; `cargo check --release --no-default-features --bin pivotry` exits 0 |
| `.mpproj` round-trip | `ob1_pivotry::ob1_mpproj_with_banking_steps_round_trips_unchanged` (both editions) | Pass — banking steps deserialize as `Unavailable` in Pivotry, pipeline runs cleanly, and saved JSON matches original verbatim |

## Milestone 1 — Phase DS0 (Baseline & Measuring Tools)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS0.1 | Done | `5f93da7` | Added 16-screen canonical screenshot harness (`src/ui/ds0_harness.rs`) and `tools/contact_sheet.py`; generated light & dark baseline PNGs + 4×4 contact sheets for both MicroParquet (`docs/design/shots/ds0/microparquet/`) and Pivotry (`docs/design/shots/ds0/pivotry/`). |
| DS0.2 | Done | `93a6640` | Added `tools/ds_audit.py` and `docs/design/ds0-audit.md`: 42 raw colour literals (11 prod files), 8 raw size/stroke literals (5 prod files), 390 `pub const` entries in `src/ui/theme.rs`, 8 independent palette files. |
| DS0.3 / DS0.4 / DS0.6 | Done | `be865b0` | Added `src/ui/ds0_bench.rs` and `docs/design/ds0-baseline.md`: 5-scenario speed baseline (`5,000-mark chart`: 215.48 ms / 15,109 shapes; `12-tile dashboard idle`: 13.34 ms / 39 stroked rects; `100k-row table`: 11.21 ms), spaciousness baseline (116 pt fixed chrome, 59.8% canvas at 1320×740), and Source Sans 3 tabular-figure specimen (`docs/design/shots/ds0/specimen-tabular-figures[-dark].png`, digits `0`–`9` verified identical width at 12/14/20/32 pt). |
| DS0.5 | Done | *(this commit)* | Verified cloud container export preview capabilities (`docs/design/ds0-export-capabilities.md`: App UI, PDF via `pdftoppm`, HTML via headless Chrome; PPTX/Excel via XML tests + owner check) and logged DS0 decisions in `docs/design-system-decisions.md`. |

## Milestone 1 — Phase DS1 (One Token Source & Theme Engine)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS1.1 / DS1.2 | Done | `29e7ba0` | Added `src/design/` (`tokens.rs`, `engine.rs`, `pbi.rs`, `mod.rs`): 6 role groups, WCAG 2.1 ≥ 4.5:1 auto-nudging, CVD simulation & distance checks, 6 colour-named presets (Royal blue for MicroParquet, Deep teal for Pivotry), `<data_dir>/themes/*.json` persistence, and Power BI theme JSON importer with unsupported-key reporting. |
| DS1.3 | Done | `d879b57` | Added DS1 egui adapters (`rgb`, `rgba`, `from_design`, `active_tokens`) in `src/ui/theme.rs`, wired `apply_ui_theme` to `active_tokens`, rewired `src/charts/tokens.rs` (`single_series_colour`, `highlight_series_colour`, `tile_surface`), and eliminated the warm `#FCFCFB` chart box in `src/ui/chart_render.rs`. |
| DS1.4 | Done | `319d010` | Generated light & dark HTML CSS variables from `src/design/html_css_variables()`, injected them in `src/report_html.rs`, and removed all hand-typed hex colours from `assets/report/page.css`. |
| DS1.5 | Done | `5edff3f` | Rewired `src/dashboard_pdf.rs` and `src/pptx.rs` (including dynamic `ppt/theme/theme1.xml` with Segoe UI & DS1 palette) to read directly from `crate::design::active_palette(false)`. |
| DS1.6 | Done | `1f22cec` | Added `tests/phase3/ds1_tokens.rs` (brand propagation across Chart/HTML/PDF/PPTX via thread-local `with_theme_override`, no off-white chart box, WCAG 4.5:1 & CVD checks across all 6 presets, Power BI import, zero hand-typed hex in `page.css`), fixed CVD series-0 collision for Teal/Emerald presets, and verified 1,117/1,117 MicroParquet tests + Pivotry DS1 tests pass with zero regressions. |

## Milestone 1 — Phase DS2 (The Dashboard Look)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS2.1 | Done | `42a56b9` | Chart style v2 painter refinements in `src/ui/chart_render.rs`: 60% alpha horizontal-only gridlines and soft vertical alpha gradient under translucent area fills. |
| DS2.2 | Done | `96e9606` | Created unified tile primitive `src/ui/tile.rs` (`tile_frame`, `tile_padding`, `tile_header`, `tile_move_grab`, `page_canvas`), painted cool-slate grey dashboard canvas, routed all tile borders through `tile::tile_frame()`, and passed `bare: true` to `LayoutOpts` for dashboard chart tiles to remove duplicate titles. |
| DS2.3 | Done | `29e07f2` | Upgraded `draw_kpi` in `src/ui/dashboard.rs` to KPI card v2: responsive hero font scaling across small/medium/large tiles, soft-tinted delta pill (arrow + words), and full-width sparkline with soft vertical gradient fill + end-point dot. |
| DS2.4 | Done | `b8d2a5a` | Upgraded `draw_dash_table` in `src/ui/dashboard.rs` to Table v2 (`striped(false)` no zebra, right-aligned tabular numbers, bold totals/subtotals rows) and added `DashboardUi::presentation_mode` with `Present` toggle button and `Esc` exit. |
| DS2.5 | Done | `c148036` | Added 7 built-in screen/A4 dashboard layout templates (`src/design/templates.rs`), DS2 integration tests (`tests/phase3/ds2_dashboard.rs`: 7 valid non-overlapping templates, tile-border lint, horizontal-only gridlines & 9-series `"Other"` folding), and DS2 UI acceptance tests (`src/ui/ds2_tests.rs`: KPI card v2 no-clip at `180×110`/`280×160`/`420×220`, 12-tile dashboard fit at `800×560`, Presentation mode `Esc` exit). Verified across both MicroParquet (`p10_d0` 8/8 hashes unchanged, `render_tests_p10` 17/17, `ds2_` 3/3, `ds2_tests` 2/2) and Pivotry (`--no-default-features`: `ds2_` 3/3, `ds2_tests` 2/2). |

## Milestone 1 — Phase DS3 (Speed and Smoothness)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS3.1 | Done | `f68cb7b` | Added `Arc<ChartLayout>` thread-local layout cache + atomic layout counter in `src/ui/chart_render.rs` and zero-allocation fingerprint gate in `src/ui/dashboard.rs::dashboard_tick`. |
| DS3.2 | Done | `3a8d413` | Added min-max bucket down-sampling for dense line/area series in `src/charts/layout.rs`, consecutive `Prim::Line` polyline batching in `src/ui/chart_render.rs`, visible-window `cached_cell_text` in `src/ui/table.rs`, and removed the unconditional 500 ms idle repaint loop in `src/ui/project.rs`. |
| DS3.3 | Done | `1d07f94` | Configured `[profile.release.package.{epaint,egui,emath}] opt-level = 3` in `Cargo.toml` while keeping Polars at `opt-level = "z"`. |
| DS3.4 | Done | `3ccd5c7` | Added motion layer & skeleton tiles (`src/ui/motion.rs`), `Settings::reduce_motion` (`src/settings.rs`, Display settings checkbox in `src/ui/settings_dialog.rs`), dense X-axis label striding (`src/charts/layout.rs`), DS3 acceptance tests (`src/ui/ds3_tests.rs`), and before/after benchmark report (`docs/design/ds3-perf.md`: `5,000-mark chart` 215.48 ms → 4.99 ms / 15,109 → 131 shapes, `12-tile dashboard idle` 13.34 ms → 5.89 ms with 0 layout calls and 0 idle repaints). |

## Milestone 1 — Phase DS4 (Component Kit and App Chrome)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS4.1–DS4.3 | Done | `da564b0` | Created `src/ui/kit/{buttons,fields,chips}.rs`: buttons (`Primary`/`Secondary`/`Ghost`/`Danger`, loading, disabled-with-reason, 2 px focus ring), icon button, segmented control, checkbox, radio, toggle switch, text/number/search/date/combo fields with unit suffix & inline errors, selectable chips, removable filter pills, status badges with icon prefix, and delta pills. |
| DS4.4–DS4.6 | Done | `2254629` | Created `src/ui/kit/{nav,overlays,dialogs}.rs`: closable tab items, rail items, breadcrumbs, single-row toolbar, elevation-2 popover frame, menu/command-palette rows, rich tooltip body, clamped S/M/L (`420`/`640`/`960`) modal dialog with scrim + `Esc`/`Ctrl+Enter`, notice banners, empty states, progress bars, and skeletons. |
| DS4.7 | Done | `4364ac1` | Added `src/ui/kit/{mod,gallery}.rs`, interactive `Help > Design kit` gallery (wired in `src/ui/top_bar.rs` & `src/app.rs`), component spec table (`docs/design/kit.md`), zero-raw-colour lint (`tests/phase3/ds4_kit.rs`), and multi-size light/dark UI acceptance tests (`src/ui/ds4_tests.rs`). Verified on both MicroParquet and Pivotry (`--no-default-features`). |

## Milestone 1 — Phase DS5 (Every Other View on the Same Kit)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS5.1–DS5.2 | Done | `2257d02` | Switched `src/ui/table.rs` to no-zebra Table v2 with distinct Null (`—`), Blank (`(blank)` italic muted), and Zero (`0`) rendering; added `tile::card_frame` in `src/ui/tile.rs` and wrapped Chart tabs in `src/ui/chart.rs` on `tile::page_canvas` + `tile::card_frame`. |
| DS5.3–DS5.6 | Done | `93074b3` | Upgraded Model ER cards & orthogonal `* -> 1` links (`src/ui/model_page.rs`), Assistant mode/warn badges & waiting skeleton (`src/ui/assistant.rs`), Start screen & empty-state cards on `tile::card_frame` + `kit::buttons` (`src/ui/shell.rs`), clickable status-bar provenance + brand progress pill (`src/ui/status.rs`), and added `src/ui/ds5_tests.rs`. Verified 21/21 MicroParquet (`ds5_tests` + `render_tests_ui` + `render_tests_p14`) and 15/15 Pivotry (`--no-default-features`). |

## Milestone 1 — Phase DS6 (Auto-Explore / X-Ray)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS6.1–DS6.3 | Done | `f65f91d` | Added offline rule-based table profiler, shape recogniser (`Deposit`/`Advances`/`TrialBalance`/`Investment`/`MaturityLadder`/`Generic`), reconciled 6–12 tile composer, and `explore_plan_to_dashboard_page` in `src/explore.rs`; wired `"Explore this table"` tab context menu + 1-step `undo_explore` in `src/ui/tabs.rs` & `src/ui/dashboard.rs`; verified 5-fixture reconciliation, determinism, and mixed-column notice tests (`tests/phase3/ds6_explore.rs`) on both MicroParquet and Pivotry (`--no-default-features`). |

## Milestone 1 — Phase DS7 (Export Fidelity)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS7.1–DS7.5 | Done | `bca9882` | Added responsive `<=900px` reflow, `prefers-reduced-motion`, and `:focus-visible` rules to `assets/report/page.css`; added parameterized `PdfPageConfig` (`a4_landscape`/`a4_portrait`, margins, confidentiality, page numbers) and `export_dashboard_pdf_with_config` in `src/dashboard_pdf.rs`; verified HTML/PDF/PPTX cross-format parity and custom DS1 brand propagation in `tests/phase3/ds7_exports.rs` on both MicroParquet (3/3) and Pivotry (3/3). |

## Milestone 1 — Phase DS8 (Bank Themes, Accessibility, Density)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS8.1–DS8.4 | Done | `fc77b60` | Added persisted `Settings::compact_density` & `Settings::theme_preset` (`src/settings.rs`), live 6-colour theme picker + mini-dashboard preview + Comfortable/Compact density toggle in `Settings > Display` (`src/ui/settings_dialog.rs`), screen-reader `chart_accessible_summary` in `src/ui/chart_render.rs`, fixed dark-mode tritanopia collision on `DEFAULT_SERIES_DARK[3]` (`#E13D5A`), and verified all 6 presets in both light & dark (`src/ui/ds8_tests.rs`) on both MicroParquet (2/2) and Pivotry (2/2). |

## Milestone 1 — Phase DS9 (Hardening and Release)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| DS9 | Done | `ecc096e` | Completed full dual-edition DS0–DS9 verification (`phase3` integration: MicroParquet 24/24 incl. all Phase 10 `ItemData` hashes & OB1 round-trip, Pivotry 16/16; UI acceptance: MicroParquet 11/11, Pivotry 11/11) and published `docs/design/ds9-final-report.md` with performance summary and owner acceptance checklist. |

## Milestone 1 — Phase OB2 (General Data Connectors, Samples & Pivotry Rename Pass)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB2.1 | Done | `e3d747a` | Completed Pivotry rename & wording pass across `src/workspace.rs` (Start screen & `TRY_TYPING`), `src/ui/assistant.rs` (`EXAMPLES`), `src/ui/top_bar.rs`, `src/app.rs`, and `src/commands.rs` (`About Pivotry` vs `About MicroParquet`). |
| OB2.2 | Done | `730b55f` | Added pure-Rust zero-new-dependency general data connectors in `src/connectors.rs`: Excel `.xlsx` (sheet listing, header-row auto-detection, explicit `MergedCells` & `NumbersStoredAsText` warnings), JSON & NDJSON with recursive nested-object flattening, HTML `<table>` extractor, Clipboard TSV/CSV/pipe parser, Folder append with `_source_file` provenance, and locale-neutral date format detector refusing ambiguous dates. |
| OB2.3 | Done | `7bb4d6e` | Added 3 built-in offline general-BI sample datasets (`RetailSales`, `SaasSubscriptions`, `RegionalBudget`) in `src/samples.rs`. |
| OB2.4 | Done | `a0f4ba2` | Added `tests/phase3/ob2_connectors.rs` covering real `.xlsx` round-trip, warnings, nested JSON/NDJSON, HTML tables, clipboard, folder append, date detection, sample datasets + Auto-explore, and Pivotry wording lint. Verified on MicroParquet (6/6) and Pivotry `--no-default-features` (7/7). |

## Milestone 1 — Phase OB3a (Shared 6-Panel Shell, Measures Metadata & 5-Level Nested Pivots)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB3a.1 | Done | `bcc0c38` | Created `src/shell6.rs`: shared 6-panel navigation model (`Panel6`: `Home`, `Data`, `Model`, `Measures`, `Visuals`, `DashboardStudio`, `ReportStudio`), `RailGroup` (`Prepare`/`Analyse`/`Present`), `AppMode` (`Author`/`Viewer`), studio insert guard (`studio_allows_insert` refusing raw data tables), and bounded `GlobalUndoStack`. |
| OB3a.2 | Done | `7241632` | Added `MeasureKind` (`Stock`/`Flow`/`Ratio` with `allows_date_sum()`), `TimePreset` (`MTD`/`QTD`/`YTD`/`SPLY`/`Rolling3m`/`Rolling12m`), `RagBand`/`RagStatus` evaluation, and `MeasureMeta` (folders & target bands) to `src/measures.rs`. |
| OB3a.3 | Done | `18b6284` | Created `src/ui/shell6.rs` on DS4 kit components: collapsible labelled rail (`168 px` ↔ `48 px`) with Author/Viewer toggle, Measures panel, Visuals filter bar & Tableau-style shelf strip (unlimited Rows), and Report studio A4 Portrait/Landscape preview. |
| OB3a.4 | Done | `25169b3` | Added `tests/phase3/ob3a_shell.rs` (5-level Nested pivot indenting levels `0..=4` + PDF & PPTX export, 6-panel Viewer mode, studio insert guard, `GlobalUndoStack`, `MeasureMeta`/`RagBand`) and `src/ui/ob3a_tests.rs` (light/dark at `800×560` & `1320×740`). Verified on MicroParquet (3/3 + 1/1) and Pivotry `--no-default-features` (3/3 + 1/1). |

## Milestone 1 — Phase OB3b (Chart Wave A)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB3b | Done | `d819acd` | Added `src/charts/wave_a.rs` (`WaveAChart::{Combo, Funnel, Gauge, Bullet, Radar, Pareto, SmallMultiples}`, `layout_wave_a`, `wave_a_echarts_option`), exported in `src/charts/mod.rs`, and verified `tests/phase3/ob3b_charts.rs` on MicroParquet (1/1, 0.01s) and Pivotry `--no-default-features` (1/1, 0.02s). |

## Milestone 1 — Phase OB3c (Paginated Report Studio)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB3c | Done | `ac61c65` | Added `src/report_studio.rs` (`PaperSize::{A4, Letter}`, `Orientation::{Portrait, Landscape}`, `ReportBlock::{SectionHeading, Narrative, KpiStrip, FlowTable, PageBreak}`, `ReportDocument`, `resolve_live_text` with missing-key reporting, `paginate_report` with repeated table headers and auto-generated TOC page numbers, and `export_report_pdf` vector PDF export via `printpdf` + DS1 palette + running headers/footers), exported in `src/lib.rs`, and verified `tests/phase3/ob3c_report_studio.rs` on MicroParquet (2/2, 0.38s) and Pivotry `--no-default-features` (2/2, 0.41s). |

## Milestone 1 — Phase OB4 (Pivotry v0.1 Release Packaging, Icons & Governance)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB4 | Done | `c5d1119` | Generated Pivotry deep-teal 2×2 turning-grid brand icons (`tools/gen_pivotry_icon.py` → `assets/icon/pivotry.{svg,ico,icns}`, `pivotry_256.png`, `pivotry_icon_256.rgba`) and wired them in `src/ui/theme.rs` & `build.rs`; added `README-PIVOTRY.md`, `CONTRIBUTING.md` (DCO sign-off), `CODE_OF_CONDUCT.md`, `docs/release-notes/pivotry-v0.1.0.md`, and updated `README.md` & `THIRD_PARTY_NOTICES.md`; updated `.github/workflows/main.yml` for dual-edition Windows portable zips + macOS `.app` bundles (`v*` and `pivotry-v*` tags) with notices and release binary guard; verified `tests/phase3/ob4_release.rs` on MicroParquet (2/2) and Pivotry (2/2) plus `cargo check --release --no-default-features --bin pivotry`. |

## Milestone 2 — Phase OB2p (Bangladesh Bank PDF Publication Recipes & Vintage Store)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB2p | Done | `7a5b0b1` | Added pure-Rust recipe-driven PDF publication importer (`src/pdf_publications.rs`: positioned text-layer extraction `extract_pdf_text_boxes`, `PdfTableRecipe` & `RowRules`, `run_recipe` refusing changed layouts loudly with `"Layout changed"`, canonical 9-column tidy `observations_to_df`, `VintageStore` with `latest_series()` + `revisions_view()`, and `check_components_vs_total` / `check_cross_table`), shipped 3 Bangladesh Bank JSON starter recipes under `assets/pdf_recipes/bangladesh_bank/` (`bb_major_economic_indicators.json`, `bb_economic_trends_ia.json`, `bb_remittance_inflows.json`), and verified `tests/phase3/ob2p_pdf_publications.rs` on MicroParquet (2/2, 0.48s) and Pivotry `--no-default-features` (2/2, 0.00s). |

## Milestone 3 — Phase OB3d (DAX-Style Formula Measures)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| OB3d | Done | `69561e2` | Added `src/formula_measures.rs` (tokenizer + recursive-descent parser `parse_formula`, memoized filter-context evaluator `FormulaEngine` with `SUM`/`AVG`/`MIN`/`MAX`/`COUNT`, `[MeasureRef]` with cycle detection, arithmetic, `CALCULATE(..., col = val, ALL(col), ALL())`, safe `DIVIDE` explaining zero denominators loudly or returning explicit fallback, `RANK`, `RUNNING_TOTAL`, and live editor tester `test_formula_live`), exported in `src/lib.rs`, and verified against hand-worked numbers in `tests/phase3/ob3d_formula_measures.rs` on MicroParquet (2/2, 0.01s) and Pivotry `--no-default-features` (2/2, 0.05s). |

## Growth Wave — Chart Waves B & C (HTML-First Extended Charts + Offline Maps)

| Task ID | Status | Commit | Summary |
| --- | --- | --- | --- |
| Wave B / C | Done | `dc4f98c` | Added `src/charts/wave_b.rs` (`Sunburst`, `CalendarHeatmap`, `Candlestick`, `SlopeChart`, `GanttTimeline` — explicitly labelled `"HTML-first (ECharts)"`, offline DS1-themed ECharts JSON + native `ChartLayout` preview) and `src/charts/maps.rs` (offline filled choropleth maps with pure-Rust RFC 7946 GeoJSON loader, external map-pack discovery via `discover_map_packs` with zero compiled-in boundary files, alias matching + loud unmatched-region reporting, ECharts map option + native polygon projection); added optional external map packs under `assets/map_packs/` (`bangladesh_divisions.geojson`, `world_regions.geojson`, `README.md`); verified `tests/phase3/ob_charts_bc.rs` on MicroParquet (2/2, 0.17s) and Pivotry `--no-default-features` (2/2, 0.02s). |

## Final Full-Suite Verification (`feat/pivotry-shared-core`)

| Gate | Command | Result |
| --- | --- | --- |
| MicroParquet (`lib` + `review` + `phase3`) | `cargo test --lib --test review --test phase3` | **Pass** — `33` lib + `60` review + `1,050` phase3 = **1,143 passed, 0 failed** (3 ignored) |
| Pivotry (`--no-default-features`, `lib` + `phase3`) | `cargo test --no-default-features --lib --test phase3` | **Pass** — `32` lib + `733` phase3 = **765 passed, 0 failed** (2 ignored) |
| Pivotry release binary guard | `cargo check --release --bin pivotry` | **Pass** — blocked at compile time with `Build pivotry with --no-default-features` |
| Pivotry release build check | `cargo check --release --no-default-features --bin pivotry` | **Pass** (`22.16s`) |
| Clippy | `cargo clippy --all-features` | **Pass** (exit 0, `31.61s`) |

## Overall Roadmap Status

- **Milestone 1 (Pivotry v0.1 Public Preview): COMPLETE** (`OB0`, `OB1`, `DS0`–`DS9`, `OB2`, `OB3a`, `OB3b`, `OB3c`, `OB4`).
- **Milestone 2 (Pivotry v0.2: Publications & Expanded Visuals): COMPLETE** (`OB2p`, `OB3b`).
- **Milestone 3 (Pivotry v0.3: Formula Measures & Polish): COMPLETE** (`OB3d`, `DS8`, `DS9`).
- **Growth Wave (Chart Waves B & C — Extended Charts & Offline Maps): COMPLETE** (DuckDB skipped by owner decision).
- **Optional Future Waves:** Workspace crate split (`OB6`) and SQLite/ODBC/PostgreSQL/MySQL snapshot connectors.

## Post-Review Remediation (from `ee203e2`)

| Group | Status | Summary |
| --- | --- | --- |
| **Group A** | Done | Measures panel (`JobKind::FormulaLive`), Report Studio (`JobKind::ReportMeasures`, `row_count = TabState.total_rows`), and Extended Chart Studio (`JobKind::ChartsAbc`) now evaluate on the tab's full `LazyFrame` off the UI thread (never `cached_slice` or 500-row cap) with progress indicators; `FormulaEngine` now caches single-pass streaming Polars `group_by` tables plus O(K log K) `RANK`/`RUNNING_TOTAL` maps. Verified by `group_a_50k_row_table_measures_charts_and_report_studio_match_full_polars_table` (50,000 rows) and `group_a_rank_1000_categories_on_1m_rows_under_5s` (1,000,000 rows × 1,000 categories). |
| **Group B** | Done | Deleted demo fallback in `src/ui/charts_abc.rs` (explicit empty state `"Pick a numeric column for Value"` when no numeric column or table is available); removed hardcoded 12-category cut-off in favor of all categories by default + selectable Top N + `"Other"` bucket; excluded null/blank values (never coerced to 0) with `"N blank values left out"` badge. Verified by `group_b_no_fake_data_top_n_other_and_null_exclusion`. |
| **Group C** | Done | Persisted formula measures + `MeasureMeta` (folder, kind, time presets, RAG target band) in `Model.formula_measures` and Extended Chart Studio charts in `Project.extended_charts` (all `#[serde(default)]`); wired Folder/RAG controls in Measures panel, Save & Add to Dashboard buttons in Extended Chart Studio, and project save/reopen sync. Verified by `group_c_project_roundtrip_saves_formula_measures_meta_and_wave_a_chart` and existing `.mpproj` round-trip tests. |
| **Group D** | Done | Added x-gap fragment merging + Unicode quote/dash normalization, `required_header_tokens` and `stop_keywords` in `src/pdf_publications.rs`; calibrated `bb_provisional_remittances_banks.json` on real `21Nov2026.pdf` and `bb_mei_money_credit` on real `10.Oct2026.pdf` Page 5 (removed invented recipes); refused unmatched PDFs loudly naming tried recipes; wired explicit **Inspect PDF Layout** on Home Hub; packaged `assets/pdf_recipes/` and `assets/map_packs/` in `.github/workflows/main.yml` and updated `default_recipe_dirs_from`. Verified on real PDFs in `tests/fixtures/pdf/` by `group_d_real_bb_remittance_pdf_21nov2026_imports_and_reconciles`, `group_d_real_bb_mei_oct2026_broad_money_matches_pdftotext_exactly`, and `group_d_unmatched_pdf_is_refused_loudly_and_exe_folder_finds_recipes`. |
| **Group E** | Done | Fixed `parse_temporal_style_indices` in `src/connectors.rs` to strip `[Red]`/bracketed sections and quoted literals, separate Date/Time/DateTime formats, preserve time on date-times, and support the 1904 date system (`workbookPr date1904`); added multi-sheet Excel picker modal, Import Warnings dialog, live Paste Table from Clipboard modal (`parse_clipboard_table`), and unique temp Parquet names + `import_source_path`/`import_sheet_name` provenance on `TabState`. Verified by `group_e_excel_red_currency_datetime_time_and_1904_system` and `group_e_sheet_picker_warnings_clipboard_and_two_sales_xlsx`. |
| **Group F** | Done | Made Visuals Rows (unlimited indented levels), Columns, Values, and Filters real interactive shelf targets wired to Chart Studio and Pivot Builder; enforced `AppMode::Viewer` read-only across commands, step shortcuts, project save, Measures, and Visuals; wired `Ctrl+Z`/`Ctrl+Y` across panels to `GlobalUndoStack`; exposed `"Switch to Classic layout"` (`use_shell6_rail`) in MicroParquet Settings; added screen tests for all 6 panels in light & dark mode at `1536×864` and `125%` scale (`group_f_visuals_shelves_viewer_mode_global_undo_and_all_panels_1536x864`). |
| **Group G** | Done | Replaced remaining hardcoded `"MicroParquet"` wording in Pivotry (`src/ui/steps.rs`, `src/ui/chart.rs`, `src/app.rs`, `src/ui/jobs.rs`, `src/pptx.rs`) with `edition::APP_NAME`; upgraded `RUNNING_TOTAL` in `src/formula_measures.rs` to sort `Jan`..`Dec` & `January`..`December` in calendar order and return an explicit error on mixed date/non-date order keys (`group_g_running_total_month_names_and_mixed_keys_error`); cleared mechanical and unused-code compiler warnings without blanket `#[allow]`. |




