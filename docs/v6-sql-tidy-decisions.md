# SQL Tidy / Format: splits long queries and corrects the indentation

Asked for by the owner on 28 Dec 2026. The SQL editor only, in both apps; the Python editor's Tidy is for the next release.
Code: `src/sql_tidy.rs`. Tests: `tests/v6_sql_tidy.rs`, and two in `src/ui/v6_e4_tests.rs`.

## What it does
- Each main part (WITH, SELECT, FROM, each JOIN, WHERE, GROUP BY, HAVING, ORDER BY, LIMIT, UNION) starts a line.
- A part longer than 80 characters is split: one column per line, one AND / OR per line, one WHEN per line, 4 spaces in. A long
  list of plain values (IN (101, 102 ...)) fills its lines.
- A query inside brackets is always laid out the same way, one level in.
- Keywords are in capitals, and function names too since 29 Dec 2026 (the owner's point): a word followed by a bracket is a
  function. Table names and column names are as typed, also a column that is called `sum`. Left as typed: a table's new name
  with its columns (`WITH p(a, b)`), a type's size (`decimal(10, 2)`) and `read_csv(...)`, which the engine takes in small
  letters only.
- One empty line that the user left before a main part or an item is kept.

## What it never changes
- 'text', "column names", `names` and notes (`--` and `/* */`), except spaces after the end of a `--` note, as before.
- Which code is inside a note: whatever follows a `--` note goes on a new line.
- The case of a word that may be a name: after AS, beside a dot, or where a value is expected. Column names are
  case-sensitive in Polars, so `AS desc` in capitals would rename the result's column. The old Tidy could do this.
- After the layout the query is read again and compared piece by piece; if anything but spaces and the case of keywords and function names differs, the
  text is left as it was.

## When it does nothing
A quote, bracket, `/*` note or CASE that is not closed, a `$` outside quotes, or brackets more than 60 deep. The query stays as
typed and the result pane says why, in one line.

## How it is checked
22 queries, and 500 copies of them with random spaces, line breaks and notes, are run in the real engine before and after: same
rows, same column names, and a second press changes nothing. 20,000 random texts are tidied or refused without a crash.
