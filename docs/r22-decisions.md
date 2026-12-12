# R22: PDF import, merged headings and numbers in their own cells (decisions)

Scope: the owner's points 3 and 4 after testing the R21 build (12 Dec 2026), on the Weekly Selected Economic
Indicators: a heading printed once over two columns (a merged cell) named one column and left the other as
"Column n", so the data could not be told apart; and some numbers landed in another cell or ran into another cell's
text. The owner asked for rules that still work on next month's issue, not per-cell fixes. Both editions.

## What was wrong (found on the 22 November and 25 October issues)
- **Rows by the first piece of a line.** A line was everything within the row gap (4.5 pt) of its first piece. An
  item number printed between two rows ("12." centred on rows a and b) started a line, took the row's name with it
  and left its numbers on a row of their own. The same happened to heading cells printed at different heights (item
  11: "June'26 over June'25" became a row).
- **Raised marks.** A small raised "P" (provisional) after a heading was a line of its own, so a heading line was
  split in two and its pieces ended up as a row of words.
- **Merged headings.** A heading over two columns with nothing printed under it named only the column its middle
  fell in.

## The rules (new tables; `BoxTable.cell_rules = 1`)
- **Raised marks stay with their text.** A piece of at most two characters, no digits, printed at under 0.8 of the
  size of the text it follows, raised above that text's baseline and starting within 2 pt of its end, is joined to
  it: "August, 2026P", "FY26P". A number marked this way ("8.59P") keeps its mark as before: in long format the mark
  is the status; as printed, a column holding such numbers stays text.
- **Rows by their baselines.** Text on one baseline (within 1.2 pt) is one line. Lines within the row gap are one
  line only when no text of one sits above text of the other (two rows of one column are never one row). An item
  number alone ("11.", "4", "iv)") goes with the line below it. Names wrapped round their numbers are left to the
  rule that joins wrapped names (unchanged). Small marks go with the nearest line.
- **Numbers by their right edge.** A number goes to the column its right edge is in (numbers line up on the right).
- **A heading over several columns heads each of them.** When the PDF draws its cell borders (Bangladesh Bank's
  Excel PDFs do), the cell round the heading says which columns it covers. Without borders, a heading centred over a
  run of columns of numbers with no heading on its own line over them does (allowed down to 0.3 of the run's width).
  - With a heading under each column: joined with " · ": "Percentage change · July-September, FY27 over
    July-September, FY26 · Opening".
  - With nothing under them: numbered: "19 October 2025 · 1", "19 October 2025 · 2" (the owner's idea, kept as the
    fallback).
  - Text columns (names) are never numbered.
- **A value printed across merged columns** (the exchange rate under "19 October 2025", one cell over both columns)
  goes under the first of them, and the check points at it. With borders: the cell round the number covers several
  columns. Without: it is the only number in the group on its row, centred on the group within 2 pt, and its right
  edge lines up with neither column's numbers.
- **The page's lines reach the reader** through `with_page_rules`, a scope set by the scan, the editor's preview,
  finalize and saving. Considered: a new argument on `read_table`, `read_recipe`, `run_recipe` and their callers
  (about 30 call sites in tests); not chosen. The scope falls back to the text's positions when a page has no lines.
- **Considered and left out:** column lines from the PDF's borders. Tried in `suggest`; on boxes that hold two
  sections with different columns it added empty columns and moved numbers, so the borders only say which columns a
  heading or a value spans.
- **"26.34 (BPM6)"** (a number with a note) stays as printed in a text column. The check names it; the note is not
  dropped silently.

## Row changes found by their words
A row change (R20: split, join, leave out) at a line with words is found by those words, nearest where it was, so
a row that moved up or down on a later issue is still found. A line of numbers only is still found by its place.
This applies to every recipe.

## The check after reading
`check_cells` runs on the table the editor reads and on the import preview, and changes nothing. It marks a cell in
amber with the reason on hover, and lists up to 12 under "What the check found":
- a value printed in one cell across several columns (put under the first);
- a spreadsheet error printed in the PDF (#VALUE!, #REF!, #N/A, #DIV/0!);
- two numbers in one cell, or numbers run together ("36.3275." on 22 November): a column line is missing;
- words in a column of numbers (a heading line read as a row), or a number with words after it;
- a row with numbers and no name under a row with a name and no numbers (one row read as two).
The point is to fix the marking (column lines, heading lines, rows), which carries over to next month, not the cell.

## Recipes saved before R22
They have no `cell_rules` (0) and read exactly as they were made, so nothing saved changes under the owner. In the
editor they show "This recipe reads with the rules it was saved with" and a "Use the newer rules" button, which
switches the table and suggests the heading lines again; the preview shows the result before saving.

## Changes to earlier tests (new tables are read with the new rules)
- WAIR: 4 heading lines, not 5 ("Sl. Bank name" and "Overall" are one line with "Below 1 year"); group headings
  read "WAIR for Deposits · Overall (3)".
- L/C table of 22 November: 10 rows, not 11 ("13." was a row of its own).
- R20's split test sets `cell_rules = 0`: with the new rules two names in one column are never read as one row.

## Checked
- `tests/r22_pdf_cells.rs` on the 22 November issue (committed): merged dates numbered and the exchange rate under
  "· 1"; the L/C headings joined over three levels with Consumer Goods 1.605 ... -6.92 as pdftotext prints them; the
  same names without the PDF's lines; items 11-12 read 6 rows with "Other Public Sector" 47517.30 ... -10.72 on its
  own row, and no cell for the check; the raised P's joined; the check's reasons on a made-up table; an old recipe
  file keeps its rules; a row change found by its words when the row moved 10 pt.
- With `R21_OCT_PDF=<the owner's 25 October file>` (project folder `pivotry/r21/`, not committed): recipes made on
  22 November read 25 October with its own periods and numbers ("Other Public Sector" 48525.20 ... -10.72, L/C Total
  11.822 ... 0.09); a recipe made on 25 October reads it back (32.10, "26.34 (BPM6)", 121.87 under "19 October
  2025 · 1") and refuses 22 November, which prints "36.3275." where a number belongs.
- All earlier PDF tests (R16, R16b, R16c, R20, R21, the owner's 31 July file) and the PDF screen tests pass.
- Stub proofs: without joining marks, `r22_rows_are_found_by_their_baselines_and_marks_stay_with_their_text` fails;
  with lines found the old way, the same test fails ("Other Public Sector" read as two rows).
