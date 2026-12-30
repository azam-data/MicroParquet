# Instant pivots: decisions

The owner asked (30 Dec 2026) that only the first pivot takes time and every change after it shows at once, as in Excel and Power BI.

## The cause
Each change of a pivot read the whole file again, about five times: the check of the steps, the table, the summary, the step counts and the nested view each built the pivot from the file.

## What was built
- The first pivot of a table writes one copy of its rows (Parquet, after the steps before the pivot) to the app's temp folder. Later changes read from the copy only the columns that are new to the pivot, and keep them in memory (`src/fast_rows.rs`).
- Labels are kept as numbers and the rows are added up once, for the smallest cells; subtotals and totals come from those cells (`src/fast_group.rs`, `src/fast_pivot.rs`). The daily figures behind closing and average balances come the same way.
- The last 8 finished pivots are kept, so the five jobs of one change build it once.
- The labels, their order, the layout, the notes and the refusals are the same code as before. Only the adding up is new.

## Choices
- **Only the jobs of the screen use it.** Exports, packs, batch runs and charts read the file as before.
- **Memory:** the kept columns stop at 768 MB for 3 tables together; the ones used longest ago go first and are read again when needed. A file under 32 MB is kept whole, with no copy.
- **Old numbers are never shown.** A copy or a finished pivot is used only while the file (its size and time), the steps, the model, the measures, the reporting date and the rule files are the same.
- **The copy holds the table's rows, so it goes when the app closes** (owner decision, 30 Dec 2026). The first pivot after opening the app is then the slow one again. Each run of the app keeps its copies (at most 4) in a folder of its own with a locked file in it (`src/fast_copies.rs`). After a crash the lock is gone, and the next start deletes the folder. A folder that another open window or the other app is using stays. If the app closes while a copy is being written, Windows may keep that file until the next start.
- **No room for the copy:** the pivot is built from the file, as before.
- **Long sums carry their rounding error along,** so a total can differ from the old one in its 15th or 16th digit.
- The file format did not change.

## Measured
Made-up data, 5 million rows x 50 columns (2.5 GB CSV), 4 processor cores, a pivot of 1,600 rows x 40 columns x 2 values.

| | Before | Now |
|---|---|---|
| First pivot | 27 s | 32 to 36 s (it also writes the copy, 1 GB) |
| A change shows after | 27 s | 0.1 to 0.5 s |
| First distinct count of customers | 27 s | 1.3 s |
| Closing balance by month | not measured | 0.3 s |
| Closing balance over the whole period, 64,000 cells | not measured | 1.1 to 2.1 s |
| Most memory while opening and at the first pivot | 3.2 GB | 3.1 GB |
| Memory held after a few changes | not measured | 0.3 to 0.7 GB |

## Checked
`tests/v6_fast_pivots.rs` builds random pivots from the file and from the kept rows and compares every number, label, note and refusal, and checks a closing balance and a balance-weighted rate worked by hand. Proved by breaking the code: a weighted rate that ignores missing rates, and a finished pivot kept after the reporting date changed, both fail.

## Left
- Opening a big CSV file (46 s here) and the first pivot are as slow as before.
