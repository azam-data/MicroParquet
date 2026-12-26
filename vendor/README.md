# Changed libraries

`polars-io` is the published `polars-io` 0.43.1 (MIT, `polars-io/LICENSE`) with **one correction** in `src/parquet/read/read_impl.rs`
(`rg_to_dfs_par_over_rg`).

**The fault.** A Parquet file is stored in row groups (about 100,000 to 260,000 rows in each when this app writes it). When Polars shares the row groups
between the cores, it took row group 1, 2, 3… of the *file* for every batch, instead of the batch's own.

| How it is read | Wrong when | What it touched |
|---|---|---|
| Streamed | the file has more row groups than the computer has cores | the row count and total of a table, exports to Parquet and CSV (also one file per branch), formula measures, Burst PDF |
| A range of rows | the range starts after the first row group, and there are more row groups than columns read or than cores | pages of the grid, Keep rows (a range, the last rows), `LIMIT … OFFSET` in SQL |
| All at once | never | pivots, charts, KPI cards, other SQL, Excel exports, Python tables |

A CSV, and a Parquet file written from a CSV, were always right. The fault is in every release from v1.6.0 to v1.14.0.

**The correction.** Each batch reads its own row groups. (`src/lib.rs` also hides the library's own compiler warnings.)
`tests/v6_large_parquet.rs` compares every cell of a page, of both exports and of a streamed read, and the totals; it fails
without it.

**When Polars is upgraded:** delete this folder and the `[patch.crates-io]` lines in `Cargo.toml`, and keep the test.
