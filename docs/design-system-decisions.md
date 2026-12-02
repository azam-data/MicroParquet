# Design System Decisions Log

Decisions recorded across phases DS0–DS9 (see [`docs/design-system-plan.md`](design-system-plan.md)).

## DS0 — Baseline & Measuring Tools (1 Dec 2026)

1. **Dual-edition screenshot harness**: `src/ui/ds0_harness.rs` renders all 16 canonical screens (light & dark) into `docs/design/shots/ds0/microparquet/` (banking loan data) and `docs/design/shots/ds0/pivotry/` (non-banking sales data). PNG writing is gated on `DS0_WRITE_SHOTS=1` so normal `cargo test` stays fast while still verifying every screen renders without panic.
2. **Python rasteriser fallback**: `ds0_harness.rs` probes `python3` then `/usr/bin/python3` so `tools/egui_mesh_png.py` and `tools/contact_sheet.py` work even when a `pyenv` shim precedes system `python3-numpy`/`python3-pil`.
3. **Tabular figures confirmed**: Source Sans 3 digits `0`–`9` have identical glyph advance widths at 12, 14, 20, and 32 pt (verified programmatically in `ds0_specimen_tabular_figures` and visually in `docs/design/shots/ds0/specimen-tabular-figures.png`). No monospace font is needed for numeric table columns or KPI numbers.
4. **Export visual-check split (DS0.5)**: App UI, PDF (`pdftoppm`), and HTML (`google-chrome --headless=new`) are visually pictured in the cloud container; PPTX and Excel are verified via XML/ZIP golden tests in the container and visually checked by the owner in real PowerPoint/Excel during DS7.
5. **Pivotry wording findings from DS0.1 baseline shots**: Visual inspection of `docs/design/shots/ds0/pivotry/contact-light.png` confirmed 4 remaining banking-wording strings in shared UI (S01 "core banking system", S10 assistant sample prompts, S11 "BDT Crore" default display label, S12 command palette "TRY TYPING" banking hints) — logged for the OB2 rename pass.

## DS1 — One Token Source & Theme Engine (1 Dec 2026)

1. **Pure-Rust token library (`src/design/`)**: `Rgb`/`Rgba`, `Palette` (all 6 role groups: surfaces, lines, text, brand, status, data), `type_scale`, `spacing`, `radius`, `stroke`, and `motion` live in `src/design/` with zero UI-framework dependency so app UI (`ui/theme.rs`), charts (`charts/tokens.rs`), HTML (`report_html.rs`), PDF (`dashboard_pdf.rs`), PowerPoint (`pptx.rs`), and Excel all read one source.
2. **Edition default brand hues**: MicroParquet defaults to Royal blue (`#2B5CE6`, 5.3:1 on white); Pivotry defaults to Deep teal (`#0D7377`, 5.5:1 on white). Both use the same cool-slate neutral family (`#F4F6F9` canvas / `#FFFFFF` surface in light; `#11161F` / `#181F2B` in dark).
3. **CVD-safe dynamic series derivation**: When a custom/preset brand hue (such as Teal or Emerald) collides with a default categorical series slot under protanopia/deuteranopia/tritanopia (perceptual distance < 65), `derive_palette` drops the colliding slot and backfills from the default blue slot so all 6 colour presets pass colour-blind distance checks.
4. **Thread-local theme override (`with_theme_override`)**: Enables deterministic parallel tests of brand propagation across Chart/HTML/PDF/PPTX without global lock races, while keeping the validated Phase 7–10 default chart series colours and golden replay hashes intact unless a custom theme is active.
5. **Power BI theme JSON import (`src/design/pbi.rs`)**: Maps `name`, `tableAccent`, `dataColors` (first 8), `good`, `neutral`, `bad` into `ThemeSpec`, runs WCAG 4.5:1 auto-nudging + CVD checks, and explicitly lists every unsupported key (`visualStyles`, `textClasses`, etc.) so nothing is silently ignored.

## DS2 — The Dashboard Look (1 Dec 2026)

1. **Chart style v2 (`src/ui/chart_render.rs`)**: Horizontal gridlines painted at 60% alpha with no vertical gridlines; translucent area fills painted with a soft vertical alpha gradient (top to zero at baseline); dashboard chart tiles render with `bare: true` so the tile header is the sole title/subtitle and charts never duplicate headings.
2. **Unified `tile()` primitive (`src/ui/tile.rs`)**: Every dashboard tile frame, border, shadow, responsive padding (`16`/`12`/`8`), canonical header (`tile_header`), invisible top-edge move grab (`tile_move_grab`), and cool-slate page canvas (`page_canvas`) lives in `src/ui/tile.rs`. A source lint (`ds2_tile_borders_are_drawn_only_through_ui_tile`) enforces that `src/ui/dashboard.rs` never draws ad-hoc tile borders.
3. **KPI card v2 (`src/ui/dashboard.rs::draw_kpi`)**: Responsive hero font scaling prevents horizontal clipping across small (`180×110`), medium (`280×160`), and large (`420×220`) tiles; delta uses a soft-tinted pill with directional arrow + words (never colour alone); full-width sparkline renders with soft vertical gradient fill and end-point dot.
4. **Table v2 & Presentation mode (`src/ui/dashboard.rs`)**: Dashboard tables drop zebra striping (`striped(false)`), right-align numeric columns with tabular figures, and emphasise totals/subtotals rows. `DashboardUi::presentation_mode` adds a `Present` toggle button in the page bar with `Esc` to exit.
5. **Built-in template gallery (`src/design/templates.rs`)**: 7 non-overlapping layout templates (`kpi_2x2`, `filter_hero`, `variance_bridge`, `regional_mix`, `executive_summary`, `board_pack_a4_landscape`, `monthly_brief_a4_portrait`) covering 16:10 screen, A4 landscape, and A4 portrait, validated by `validate_template`.

## DS3 — Speed & Smoothness (1 Dec 2026)

1. **Zero-clone chart layout cache (`src/ui/chart_render.rs`)**: `ChartShown.layout` uses `Arc<ChartLayout>`, backed by a thread-local cache keyed by structural hashes of `ChartData`, `LayoutOpts`, active theme palette, quantized rect, and `pixels_per_point`. Steady-state idle and hover frames make 0 `layout_chart` calls.
2. **Zero-allocation `dashboard_tick` fingerprint (`src/ui/dashboard.rs`)**: Idle frames hash active page items/filters/state, model measures/as-of/what-if, and active tab steps via a stack `HashWriter` with zero heap allocations, skipping `Dashboard`/`DashPage` cloning and signature rebuilds whenever nothing changed.
3. **Dense line down-sampling, polyline batching & X-axis striding (`src/charts/layout.rs`, `src/ui/chart_render.rs`)**: Line/area series with > 2 points per plot pixel use min-max bucket decimation (preserving every peak/trough) and skip sub-pixel join/marker circles while keeping full-resolution `crosshairs` for tooltips; consecutive connected `Prim::Line` segments batch into a single `egui::Shape::line`; horizontal axes with > 40 categories and < 24 px band width stride labels. Result: `5,000-mark chart` dropped from 215.48 ms / 15,109 shapes to 4.99 ms / 131 shapes (**43× faster**).
4. **Visible-window table cell cache & idle repaint discipline (`src/ui/table.rs`, `src/ui/project.rs`)**: `cached_cell_text` caches `(Arc<str>, is_null)` for visible table cells and eliminates duplicate `Series::get` calls. Removed the unconditional 500 ms `request_repaint_after` loop in `src/ui/project.rs` so idle open projects request 0 repaints (0% idle CPU).
5. **Paint-path release optimization (`Cargo.toml`)**: Added `[profile.release.package.{epaint,egui,emath}] opt-level = 3` while keeping Polars and remaining crates at `opt-level = "z"`.
6. **Motion layer & Reduce motion (`src/ui/motion.rs`, `src/settings.rs`, `src/ui/settings_dialog.rs`)**: Added `ease_out_cubic`, `progress`, and `draw_skeleton_tile` (wired into pending dashboard tiles) honoring persisted `Settings::reduce_motion`.

## DS4 — Component Kit & App Chrome (1 Dec 2026)

1. **Unified component kit (`src/ui/kit/`)**: Created modular, token-driven widgets in `buttons.rs` (DS4.1), `fields.rs` (DS4.2), `chips.rs` (DS4.3), `nav.rs` (DS4.4), `overlays.rs` (DS4.5), `dialogs.rs` (DS4.6), and `gallery.rs` (DS4.7), documented in [`docs/design/kit.md`](design/kit.md).
2. **Focus ring & disabled-reason guarantees**: Every interactive kit widget paints a 2 px brand focus ring (`pal.lines.focus_ring`) via `kit::paint_focus_ring`, and disabled controls accept `disabled_reason: Option<&str>` surfaced on hover via `kit::apply_disabled_reason`.
3. **Zero raw colours in kit**: Enforced by `tests/phase3/ds4_kit.rs` (`ds4_kit_modules_contain_zero_raw_rgb_literals`) — every kit file reads exclusively from `micro_parquet::design`.
4. **Design Kit gallery (`Help > Design kit`)**: Live interactive showcase modal (`DialogSize::Large`, 960 px clamped to `800×560` and `1320×740`, `Esc` closes) wired into `top_bar.rs` and `app.rs`.

## DS5 — Every Other View on the Same Kit (1 Dec 2026)

1. **Data grid (`src/ui/table.rs`)**: Switched to Table v2 no-zebra styling (`striped(false)`) and visually distinguished `Null` (muted `—`), empty/blank strings (italic muted `(blank)`), and numeric `0` (crisp primary ink).
2. **Chart tabs (`src/ui/chart.rs`, `src/ui/tile.rs`)**: Added `tile::card_frame(dark)` matching `tile_frame` token-for-token and wrapped Chart tabs on `tile::page_canvas` so charts look identical in a tab, a dashboard tile, and PDF.
3. **Model ER view (`src/ui/model_page.rs`)**: Upgraded table nodes to DS1/DS2 cards with top header tint band + brand key dot, switched relationship links to orthogonal routing (`*` → `1` cardinality markers), and moved summary cards onto `tile::card_frame`.
4. **Assistant panel (`src/ui/assistant.rs`)**: Added a mode status badge (`Offline guide` / `Local model` / `Starting`), rendered non-guide warnings as `kit::chips::status_badge(..., BadgeTone::Warn)`, and added `kit::dialogs::skeleton` shimmer while waiting for the local model.
5. **Start screen & empty states (`src/ui/shell.rs`)**: Unified `render_hint` onto `tile::page_canvas`, `tile::card_frame`, and `kit::buttons::button` (`Primary` / `Secondary`) so every empty view and the Start screen share the same card language.
6. **Status bar (`src/ui/status.rs`)**: Made model link counts and as-of provenance clickable to jump directly to Model view, and styled the job progress bar with DS1 brand fill + pill rounding.

## DS6 — Auto-Explore / X-Ray (1 Dec 2026)

1. **Offline, deterministic profiler (`src/explore.rs`)**: `explore_table(df, name)` profiles column roles (`Date`, `Measure`, `Rate`, `Dimension`, `Identifier`, `Flag`, `Text`, `MixedBad`), scores dimensions by cardinality (3–20 ideal) and analytical name hints, recognises banking shapes (`Deposit`, `Advances`, `TrialBalance`, `Investment`, `MaturityLadder`) or `Generic`, and produces 6–12 reconciled tiles with deterministic JSON output.
2. **Reconciliation & loud failure**: Every grouped bar/donut/top-3 share tile is checked against the DataFrame column sum and dropped + reported if mismatched; mixed-type or 100%-null columns emit explicit `ExploreTileKind::Notice` tiles.
3. **One-step undo & tab entry point (`src/ui/tabs.rs`, `src/ui/dashboard.rs`)**: Added `"Explore this table"` to data-tab context menus, converting plans into editable `DashPage`s via `explore_plan_to_dashboard_page` with `undo_explore` snapshot restore.

## DS7 — Export Fidelity (1 Dec 2026)

1. **HTML responsive, reduced-motion & focus rules (`assets/report/page.css`)**: Added `@media (max-width:900px)` single-column reflow, `@media (prefers-reduced-motion:reduce)`, and `:focus-visible` 2 px `var(--brand)` outline alongside DS1 CSS custom properties.
2. **Parameterized PDF page engine (`src/dashboard_pdf.rs`)**: Added `PdfPageConfig` (`a4_landscape()`, `a4_portrait()`, custom `page_w_mm`/`page_h_mm`/`margin_mm`, optional `confidentiality` text, `show_page_numbers`) and `export_dashboard_pdf_with_config` so Pivotry's `OB3c` Report Studio composes directly on the same vector PDF engine.
3. **Cross-format parity tests (`tests/phase3/ds7_exports.rs`)**: Verifies HTML CSS rules + DS1 vars, A4 landscape & portrait PDF generation with confidentiality footer, and PPTX `ppt/theme/theme1.xml` with `Segoe UI` and active DS1 brand hex under custom theme override.

## DS8 — Bank Themes, Accessibility & Density (1 Dec 2026)

1. **Live 6-colour preset picker & density switch (`src/ui/settings_dialog.rs`, `src/settings.rs`)**: Added colour-named preset chips (`Royal blue`, `Teal`, `Emerald`, `Crimson`, `Navy and gold`, `Graphite`), a live mini-dashboard preview strip, and `Comfortable` / `Compact` density switch in `Settings > Display`. Switching a preset updates `design::set_active_theme`, clears the chart layout cache, and repaints immediately without restart.
2. **Chart screen-reader summary (`src/ui/chart_render.rs`)**: Added `chart_accessible_summary(data)` wired via `resp.widget_info(...)` so every painted chart exposes kind, title/measure, categories, series, and row count to assistive technologies.
3. **Dark-mode CVD fix (`src/design/tokens.rs`)**: Shifted `DEFAULT_SERIES_DARK[3]` from `#F87171` to `#E13D5A` after DS8.4 caught a dark-mode tritanopia collision (distance 23.7) against `#FBBF24` amber. All 6 presets now pass WCAG ≥ 4.5:1 contrast and all 3 CVD simulations in both light and dark modes (`src/ui/ds8_tests.rs`).







