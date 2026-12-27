# Review before the first release (27 Dec 2026)

A read of the engine, project, import and export code, and random checks against numbers worked out another way. Each fault below was
reproduced on the old code (`tests/v6_review.rs` fails there). The saved file format is not changed (29).

## Corrected

| Where | Before | Now |
|---|---|---|
| Two CSVs with one name in two folders, with "Heal broken lines" or Windows-1252 | the second file's rows were read for both, silently | each file has its own working copy (`src/csv_copies.rs`), written whole before it is read |
| Copied project folder | read the files of the folder it was copied from, when they were still there | reads its own files first (path relative to the project), then the saved path |
| Filter "Contains" | the text was a pattern: "(FDR)" also kept "FDR", "1.5" kept "125" | the text as it is typed |
| Typed "In list" on numbers | never matched (5 against 5.0) | compared as numbers; a value that is no number is refused |
| "Take out" with the single filter step | took the blank rows out too | blank rows stay, as in a filter group |
| "=" on whole numbers | through a decimal number: 17-digit account numbers that differ in the last digit were equal | digit by digit |
| Conditional column, "The result is a number" | "1,000" or "Other" became 0 | 1,000 is read; a word is refused; empty is blank |
| Average of a group with only blanks | NaN, larger than any number | blank (`vendor/README.md`, `polars-expr`) |
| Group by, "Top N" | blank results came first | blanks last |
| A recipe or shared schema on a Parquet file | masks, turned signs, new names and left-out columns were dropped for columns that are not text | kept |
| Excel export of decimal and small whole-number columns of a Parquet file | written as text, so SUM gave 0 | numbers (text only over 15 digits, and said) |
| Pasted, web page, JSON and folder tables | "00123" became 123, 17-digit numbers lost digits, "1E5" became 100000 | stay text |
| CSV, a column of 16 or more digits under any name | a number, last digits lost | text |
| Pasted cells with quotes or line breaks; web cells over several columns or rows | later cells moved under another heading | stay in place |
| Excel import, workbook with an empty text written short (`<si/>`) | every later text moved by one cell | right; a missing text is refused |
| Folder import | a file that could not be read was left out without a word; only commas | listed in Import Warnings; the file's own separator |
| Web page with several tables | the first was opened | the largest, and said |
| Next month, with a typed as-of date | the date stayed on last month without a word | said in the confirmation |

Found on 28 Dec, by a screen test that failed once on GitHub:

| Where | Before | Now |
|---|---|---|
| The grid, after a page, filter, sort or refresh | it could show the texts of the page before, when the new page landed in the same memory | the kept texts belong to one page only |
| Formula measures worked out one after another | a table of the same size could get the answer of the table before it | the kept answers belong to one table only |

Both came with the new design; no published version has them. Exports, pivots and totals were not touched by the first one.

## Choices
- The relative path comes before the saved one: both are the same place until a folder is copied or moved.
- Working copies are kept for a week and used again while the file is unchanged; they are made again when needed.
- A pasted table whose rows have more cells than its first row is refused (the extra cells were left out before).
- The correction of the average is in Polars itself, because pivots, charts, KPI cards, steps and SQL all use it.

## Checked and found right
- Steps: 2,800 random chains, read four ways (on screen by page, all at once, streamed, exported). SQL: 9,400 random queries against SQLite.
- Pivots: 33,000 random cells, each against its own "Show rows".
- A 400,000-row CSV with quotes, line breaks in cells, brackets and commas: rows, blanks, dates and total against Python.

## Can wait
- Math column divided by 0 gives "inf"; it is visible. The encoding of a CSV is judged from its first 64 KB.
- SQL: the SUM of only blanks is 0, where other databases give a blank.
- A split can't be changed afterwards; a KPI card on a slide is a copy; "Remove rows with errors" stays greyed; no code signing.

## Proved against a stub
Every test of `tests/v6_review.rs` was run on the old code and failed there, but `a_changed_file_gets_a_new_working_copy`, which guards the new copies.
