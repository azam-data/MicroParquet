# R1 decisions: green CI and the cached_slice lint

## CI failure
`ui::render_tests_p9::m1_...` timed out in `pump_until` (render_tests_p8.rs). The loop gave up after 2000 frames, so a slower runner drew fewer frames per second and gave up while the worker was still busy. It now waits up to 120 s of wall-clock time and still stops at once when the condition holds. Other fixed-count loops (200 to 600 frames) were left alone; they have not failed in CI.

## cached_slice lint (`tests/r1_slice_lint.rs`)
`TabState.cached_slice` is the ~100 rows on screen. A total, chart, formula, report or Auto-Explore built from it is silently wrong on any table over a page.
- Library modules (outside `src/ui/`, `app.rs`, `models.rs`, `tab_jobs.rs`) may not name it except to set it.
- Elsewhere a use must read only the schema (columns, types, width, height), or carry `// slice-ok: <reason>` (display or column picking), or `// slice-debt: <what>`.
- Debt may not grow: `MAX_DEBT` must equal the number of `slice-debt` marks. Fixing one means lowering it.
- Runs in the normal `cargo test`, so CI fails on a new violation. Proved by removing one `slice-ok` mark: the test failed and named the line.

## Known debt (not fixed in R1; the lint only stops new ones)
1. `src/ui/dashboard.rs` `explore_tab`: Auto-Explore profiles the on-screen rows only.
2. `src/app.rs` report "Data Summary" table: the first 40 on-screen rows, not the data.
Both need the data engine's full LazyFrame; fix them in a later session and lower `MAX_DEBT`.
