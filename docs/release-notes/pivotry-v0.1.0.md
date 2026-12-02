# Pivotry v0.1.0 — Public Preview

First public preview of **Pivotry** (*offline BI for people who outgrew Excel pivots*), built from the shared Rust core alongside **MicroParquet**.

## Highlights

- **100% offline, single portable executable** — no installer, no server, no telemetry; runs smoothly on an 8 GB laptop.
- **General data connectors (pure Rust, zero external services)** — CSV, Parquet, Excel (`.xlsx` with sheet picker, header detection, merged-cell & text-number warnings), JSON & NDJSON with nested flattening, HTML `<table>` extraction, clipboard TSV/CSV/pipe paste, folder append with `_source_file`, locale-neutral date detection, plus 3 built-in offline sample datasets (`RetailSales`, `SaasSubscriptions`, `RegionalBudget`).
- **Auto-Explore (X-Ray)** — one-click reconciled 6–12 tile starter dashboard from any table, with 1-step undo.
- **Unified 6-panel BI shell** — Home, Data, Model, Measures (Stock/Flow/Ratio, time-intelligence presets, RAG target bands), Visuals (unlimited-Rows 5+-level Nested pivots, Tableau-style shelves, Chart Wave A: Combo, Funnel, Gauge, Bullet, Radar, Pareto, Small Multiples), Dashboard studio, and Report studio, plus Author / Viewer modes and global undo.
- **Paginated Report Studio** — A4/Letter portrait & landscape paper pages, flowing tables with repeated headers, live `{{measure}}` numbers in narrative text, auto-generated Table of Contents, and print-safe vector PDF export.
- **Calm, accessible design system** — Deep Teal Pivotry palette (plus 5 additional WCAG 4.5:1 & colour-blind-safe presets), Power BI theme JSON import, Comfortable/Compact density, and fast decimated rendering.
- **Lossless `.mpproj` compatibility** — opens MicroParquet projects cleanly, preserving any banking-specific steps verbatim as greyed-out unavailable steps.

## Downloads

- **Windows (x64 portable):** `Pivotry-Windows-x64-Portable.zip`
- **macOS (Apple Silicon):** `Pivotry-macOS-AppleSilicon-App.zip`
