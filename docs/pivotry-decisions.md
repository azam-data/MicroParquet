# Pivotry & MicroParquet — Product & Architecture Decisions Log (OB0–OB4, OB2p, OB3a–OB3d)

This log records all settled decisions for the shared-core Pivotry + MicroParquet roadmap (companion to [`docs/design-system-decisions.md`](design-system-decisions.md)).

| ID | Date | Decision | Rationale |
| --- | --- | --- | --- |
| **OB0.1** | 1 Dec 2026 | Product name is **Pivotry** (general BI edition); **MicroParquet** remains the banking edition. | Coined, memorable, 0 GitHub/crates.io collisions, immediately signals pivot/BI analysis to managers. |
| **OB0.2** | 1 Dec 2026 | Single additive `banking` Cargo feature (`default = ["banking"]`) with binary-only release `compile_error!` guard in `src/bin/pivotry.rs`. | Keeps `cargo test`, `cargo clippy --all-features`, and `rust-analyzer` Cargo-idiomatic while guaranteeing Pivotry release binaries never include banking code. |
| **OB0.3** | 1 Dec 2026 | Both MicroParquet and Pivotry share the same **6-panel shell** (`Home`, `Data`, `Model`, `Measures`, `Visuals`, `Dashboard studio`, `Report studio`) with one merged **Visuals** panel. | One navigation UX to maintain; users moving between Pivotry and MicroParquet face zero layout mismatch. |
| **OB0.4** | 1 Dec 2026 | **Report studio** targets A4/Letter portrait & landscape paginated vector PDF output with flowing tables and repeated headers. | Separates fixed-page print composition from interactive screen dashboards. |
| **OB0.5** | 1 Dec 2026 | Files-first sharing (self-contained HTML, editable PPTX, vector PDF, Excel, `.pvproj`/`.mpproj`), plus read-only Viewer mode. | Preserves the 100% offline, zero-server, "nothing leaves the machine" promise. |
| **OB1.1** | 1 Dec 2026 | Lossless `TransformStep::Unavailable { kind, raw }` catch-all for `.mpproj` banking steps opened in Pivotry. | MicroParquet projects open in Pivotry and save back verbatim without silently dropping banking steps. |
| **OB2.1** | 2 Dec 2026 | Excel connector upgraded to handle Excel date serials (via cell styles) and fail loudly on Excel error cells (`#REF!`, `#DIV/0!`, `#N/A`), never coercing errors to text/zero. | Upholds the strict "fail loudly" rule on real-world spreadsheets. |
| **OB3d.1** | 2 Dec 2026 | Formula measures follow Power BI / DAX `BLANK` semantics in `+`/`-` (`BLANK + 5 = 5`), sort `RUNNING_TOTAL` numerically/chronologically (never lexicographically for numbers/dates), and cache distinct `(expr, context)` evaluations. | Prevents silent wrong numbers on `D/M/Y` dates, multi-digit numbers, and sparse periods. |
| **Growth.1** | 2 Dec 2026 | **DuckDB Full build skipped** by owner decision ("duckdb is not required"). | Avoids C++ build-time and binary-size bloat; Polars SQL + Parquet snapshots cover analytical needs. |
| **Growth.2** | 2 Dec 2026 | **Chart Wave C (Offline Maps)** ships boundary `.geojson` files as optional external data packs beside the executable (`map_packs/`), never compiled into the binary. | Keeps the portable executable small and fast on 8 GB laptops while supporting Bangladesh district and custom GeoJSON maps. |
