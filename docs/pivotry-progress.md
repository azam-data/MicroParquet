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
| DS1.6 | Done | *(this commit)* | Added `tests/phase3/ds1_tokens.rs` (brand propagation across Chart/HTML/PDF/PPTX via thread-local `with_theme_override`, no off-white chart box, WCAG 4.5:1 & CVD checks across all 6 presets, Power BI import, zero hand-typed hex in `page.css`), fixed CVD series-0 collision for Teal/Emerald presets, and verified 1,117/1,117 MicroParquet tests + Pivotry DS1 tests pass with zero regressions. |

## Next Phase

- **DS2** (The dashboard look: Chart style v2, unified `tile()` frame, KPI card v2, Table v2, template gallery) — ready to start once DS1 is reviewed.
