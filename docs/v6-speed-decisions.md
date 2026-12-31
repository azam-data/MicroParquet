# Speed and memory: decisions

The owner chose on 31 Dec 2026 to build all four fixes that the measurements pointed to, each checked to give the same numbers as before.

## The causes
- A CSV was read whole and typed again for every chart, dashboard tile, sort and summary, one after another.
- About 5 of the 6 seconds of opening a 1-million-row file went on the check for Dr/Cr amounts and for values that do not convert. It looked at each value up to three times.
- The Excel export kept every cell in memory.
- The program was built for small size, not for speed.

## What was built
1. **One working copy** (`src/source_copy.rs`). The first job of the screen after a file is open writes its typed rows, before any step, as a Parquet file in the app's temp folder. Every later chart, tile, sort, filter, summary, SQL check and data-quality check reads only the columns it needs from it. Pivots whose steps work row by row read the same copy instead of writing their own.
2. **A faster opening check** (`run_typed_scan` in `src/engine.rs`). One look at each value answers all the questions. A number written plainly is read straight from the file's text; the rules for currency marks, brackets and Dr/Cr run only on the values that need them.
3. **A lighter Excel export** (`src/exporters.rs`). The sheets of data go to a temp file row by row.
4. **A speed build** (`Cargo.toml`): `opt-level = 3` for the whole program instead of `"z"`.

## Choices
- **The queue decides who uses the copy** (`JobKind::is_for_the_screen`), in one place. Exports, packs, batch runs, report files, opening and saving read the files themselves.
- **Opening writes no copy,** so the table shows as soon as before. The job after it writes the copy.
- **Old numbers are never shown.** A copy is named after the file, its size and time and the schema. A changed file gets a new copy.
- **The copy goes when the app closes,** as for pivots (owner decision, 30 Dec 2026). A run keeps at most 12 copies (4 before, for pivots only); the ones read longest ago go first, never one the running job reads.
- **Files under 4 MB** and Parquet files get no copy. If a copy cannot be written, the file is read as before.
- **Masked columns are masked in the copy too.**
- **The copy is read without its row-group statistics,** so every row is looked at, as in the file.
- **Sums** can differ from the old ones in their 15th or 16th digit, because the rows are added up in other groups.
- **Excel:** the library's own `constant_memory` feature is switched on, which brings in the `tempfile` crate (already used by other parts). The strings stay shared, so the files are as small as before. The labels of the totals are now written before the totals under them, because a row that has been passed takes no more cells. A full or closed temp folder is said in plain words.
- **mimalloc** (another memory manager) was tried and left out: about 10% faster, but it holds up to 1.3 GB.
- The file format did not change.

## Measured
Made-up data, 1 million rows x 33 columns (323 MB CSV), Windows, 4 processor cores, seconds.

| | Before | Now |
|---|---|---|
| Opening the file | 6.4 | 1.8 |
| Dashboard of 12 tiles, the first thing after opening (it also writes the copy) | 21.6 | 5.3 |
| Dashboard of 12 tiles, after that | 21.6 | 2.8 |
| One chart | 2.2 | 0.2 |
| Sort by an amount | 4.0 | 0.5 |
| Quick analytics | 9.5 | 1.6 |
| Column quality | 9.9 | 1.1 |
| Export to Parquet | 6.3 | 2.7 |
| Export to CSV | 6.3 | 5.0 |
| Export to Excel | 60 | 62 |
| Most memory during the Excel export | 6.8 GB | 1.3 GB |
| Most memory elsewhere (reached while the copy is written) | 1.4 GB | 1.4 GB |

The tile, chart, sort and check times are those of a table whose copy is written. With 3 million rows (Linux): opening 17 s before, 5 s now; most memory at the first summary 3.9 GB before, 2.4 GB now.

## Checked
`tests/v6_speed.rs`: a messy 130,000-row file, also masked and stacked with another, gives exactly the same rows from the file and from the copy for each kind of step and for a join; a replaced file, a missing file, a Dr/Cr column with no sign chosen and a folder that cannot be written to behave as before; 200,000 random amounts are read the same way by the quick path and by the full rules; the opening check finds the bad values a value-by-value look finds; every cell of an Excel sheet is there. Proved by breaking the code: totals written before their labels, and a trailing minus taken for a plain number, both fail.

## Left
- The Excel export is about as slow as before; the time goes on writing the cells.
