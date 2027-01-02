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

## `polars-sql`

The published `polars-sql` 0.43.1 (MIT, `polars-sql/LICENSE`) with corrections in `src/context.rs` and one in `src/sql_expr.rs`,
each marked "Changed from 0.43.1".

**The fault.** In a query with `GROUP BY`, Polars worked out `HAVING` and `ORDER BY` on the finished result, not on the rows of each group.

| Query (with `GROUP BY Branch`) | Before |
|---|---|
| `SUM(Units) AS Total … HAVING SUM(Units) > 1500` | refused: column Units does not exist |
| `SUM(Units) … HAVING SUM(Units) > 1500` (no new name, or named Units), also AVG | **wrong rows**: the total (or average) of all groups was compared, so all groups stayed or all went |
| `HAVING COUNT(*) > 1` | **wrong rows**: the number of groups was compared |
| `ORDER BY SUM(Units)` | refused, or **not sorted** (so `LIMIT` gave the wrong top rows) |
| `HAVING` without `GROUP BY` | **left out**; it is refused now |
| `SELECT Rate - 1 … GROUP BY Rate - 1` | **wrong group names**: the calculation was done twice |
| `WHERE nosuch = 'x'` | the query stopped with a program fault; it says now that the column does not exist |

`HAVING Total > 1500` and `ORDER BY Total`, by the name given with `AS`, were always right.

Also changed, for any query: `SUM` over only blanks (or no rows) is blank, as the SQL standard says, not 0; and a division by 0 is blank, not inf.
`tests/v6_blank_results.rs` fails without it.

**The correction.** Totals in `HAVING` and `ORDER BY` are worked out per group, as hidden columns. `tests/v6_sql_totals.rs` fails without it.

## `polars-expr`

The published `polars-expr` 0.43.1 (MIT, `polars-expr/LICENSE`) with one correction in `src/expressions/aggregation.rs` (`finalize`, the
average), marked "Changed from 0.43.1". (`src/lib.rs` also hides the library's own compiler warnings.)

**The fault.** With few groups in many rows, Polars averages in parts and joins them. A group with only blanks then gave 0 / 0 = NaN, where
every other way of grouping gives a blank. NaN counts as larger than any number, so `HAVING AVG(Rate) > 0` and a filter "greater than" kept such
a group, and a descending sort put it on top.

**The correction.** No values, no average: blank. `tests/v6_review.rs` (`the_average_of_a_group_with_only_blanks_is_blank`) fails without it.

**When Polars is upgraded:** delete this folder and the `[patch.crates-io]` lines in `Cargo.toml`, and keep the tests.
