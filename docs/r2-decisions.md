# R2 decisions: Auto-Explore numbers from the engine

## What changed
- **Whole table, on the worker.** `explore_tab` no longer reads `cached_slice`. It submits a background job (`JobKind::Explore`, `tab_jobs::explore_job`) that compiles the tab's source with its steps (`compile_tab_lazy`), leaves out total rows (`without_total_rows`, as charts do), and profiles every row (`explore::explore_lazy`). The dashboard appears when the job is done. The R1 debt mark on Auto-Explore is gone and `MAX_DEBT` is now 1 (only the report's Data Summary is left).
- **Group sums by Polars.** `group_sum` and `latest_date_label` were row-by-row loops over `AnyValue`; they are now one Polars group-by / max (`explore::group_sums`, `top_share_pct`), so a 1,000,000-row table is no slower than the old 100-row slice per tile.
- **Live cards, not fixed text.** Total, average, row count, top-3 share and data quality are KPI cards with a new `KpiSpec.table_stat` (`#[serde(default)]`, so old cards and projects load as before). The card is worked out each time the item is calculated, from the tab after its steps and the page's filters, so adding a filter step or picking a page filter changes it. `table_stat` is part of the card's signature.
- **KPI cards on a plain file.** The error "This step uses the model of a project (link 'a KPI card')" came from `compute_kpi`, which needs the model calendar and an as-of period. A card with `table_stat` skips that path: it has no period, so it needs no project, model or calendar. Phase 10 period cards are unchanged.
- **Home "Load sample + explore".** The sample's plan was made from the in-memory frame before the tab existed, with a fallback tab key ("sample_tab") that no card could resolve. It now waits for the tab to open (`pending_explore`) and runs the same job as any file.

## Choices
- The card's period line says what it counts: "All 2,500 rows" (after filters). There is no as-of date for a whole-table card.
- Units: a total uses the dashboard's money default (as before); an average uses "As is" (a rate stored as 9.5 shows 9.50, never in Crore); row and blank-cell counts are "As is" with 0 decimals; top-3 share is Percent with 1 decimal.
- Data quality is a card whose number is the blank cells across all columns, with the columns that have blanks in its notes ("Group Name: 2,000 of 2,000 blank"). The card shows the first two notes.
- Wrong types fail loudly: Sum/Average/Min/Max of a text column, or a column no longer in the table, stops with a plain message. A column with no values gives a blank with its reason, never 0.
- Weighted average is refused on a whole-table card (Auto-Explore never makes one).
- "Show rows" on a whole-table card opens the rows the page's filters keep.

## Not in R2 (left for later sessions)
- Trend, bar, donut and histogram tiles are still text placeholders: R3 turns them into chart items.
- Notice tiles ("Column 'Group Name' is 100% null (2,000 rows)") are worked out once, when the table is explored; explore again after changing the steps. They are the only text tiles besides the banner, as the R3 plan allows.
- A total card in Pivotry still defaults to Crore through the dashboard's money default; currency and scale per edition is a later session.

## Tests (`tests/r2_explore_engine.rs`)
A 2,500-row CSV written by the test (no user file): row count, nulls, notice text, every card equals Polars, a filter step and a page filter change the cards, an old card JSON loads. Stub proof: making the cards read only the first 100 rows failed two tests; restored. A 1,000,000-row speed test is `#[ignore]` (run with `cargo test --release --test r2_explore_engine -- --ignored`).

The owner's test files are never committed; the end-to-end check on them is manual (see the PR).
