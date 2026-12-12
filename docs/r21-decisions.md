# R21: PDF import, a page picture like the PDF, and recipes with several tables (decisions)

Scope: the owner's points 2 and 3 after testing the R20 build (12 Dec 2026), on the Weekly Selected Economic
Indicators (25 October 2026 issue): in "Mark a table" the page's text ran into each other, so column lines were
hard to place; and a recipe held one table, so a file with many tables had to be marked and imported one table at a
time. Both editions.

## 1. The page picture
- **Text at the PDF's own size, inside its own width.** Each text box now carries the size it is printed at
  (`PdfTextBox.size`, `#[serde(default)]`). Its width comes from the font's own glyph widths (`/Widths` and
  `/FirstChar` of a simple font, `/W` and `/DW` of a composite one, with character spacing, word spacing, horizontal
  scaling and the TJ kerning), no longer from an estimate of the font size. Fonts without widths keep the estimate.
  The picture draws each piece at its size, sitting on its baseline (it was anchored by the bottom of the line,
  so text sat a little high), and a piece that would run past its printed width (the app's font is not the PDF's)
  is drawn smaller. The old picture drew every piece at 7 pt; the weekly indicators print at 4.6 to 5.9 pt, which
  is why the headings ran into each other.
- **The PDF's cell borders are drawn.** `extract_pdf_rules` reads the ruled lines of each page: stroked lines and
  rectangles, and thin filled rectangles (up to 2 pt thick), which is how Excel draws borders. Wider filled
  rectangles are shading and are left out. Nothing is read from the lines: they are only drawn (`PdfScan.rules`),
  in the border colour of the theme, so the picture works in light and dark. At most 6,000 lines a page.
- **Column lines snap to a border.** A column line dragged, or added with a click, within the grab distance of a
  vertical border that crosses the box is put exactly on it.
- Not done: rendering the page as an image (it would need PDFium, a DLL beside the program, as R16 decided).
  Shading and colours of the PDF are not drawn.
- The text engine changes how pieces of text are joined, so it was checked again on every real file in the tests
  (R16, R16b, R16c, the owner's 31 July issue and the ob2p tests): all pass unchanged. Two consequences:
  - the text cursor now moves past each string (before, several strings in one text block all started where the
    first one did);
  - a space drawn on its own between two words is kept ("(BDT in Crore)" read as "(BDTin Crore)" once the
    widths were true). Stub proof: without it, `r21_widths_and_sizes_are_the_fonts_own` fails.

## 2. Several tables in one recipe
- **In the editor**: "+ Add another table" keeps the table being marked (it must read) and starts another on the
  page shown; the user moves to any page and draws the next box. The tables are listed above the controls
  ("Tables in this recipe (n)"), stay in view while the controls scroll, and a click on one marks it again with
  everything as it was left. "Take this table out" removes the one being marked. The other tables are outlined
  and named on the page, so the next box is drawn beside them.
- **Names**: a table added without a name gets one from its first line of words (`suggest_table_name`: the first
  text in the box with three letters and no digits, without "1." or "a)" in front). The publication is one field
  for the whole recipe; the unit is per table (the weekly indicators mix US$, crore and percent).
- **Saved as one file per table, all together.** Each table is saved as its own `user_<publication>_<table>.json`
  (the format of R16b), so old recipes load as they are, every table is matched and read on its own, and one table
  whose layout changed is refused and named on step 2 while the others still import (R16's rule). `save_recipe_set`
  writes nothing unless every table can be written: two tables with one name, or a name another recipe has, refuse
  the whole save, and every table must read the file back exactly first (as before).
  Considered and not chosen: one file holding all tables. It would need a second recipe format, and "Open in the
  editor", rename and delete of R16c would have to reach inside it.
- **Next time**: every table of the recipe matches and is ticked on step 2, so one Import opens them all. Tables
  kept as printed open as a tab each; tables in long format share one tab named after the file.
- **Import once / save**: the footer says "Import these n tables once" and "Save recipe (n tables) and import".
- **Saved recipes** lists the tables of one publication together under a heading ("Weekly ... · 2 tables, read
  together"), sorted by publication. "Open in the editor" opens all tables of that publication, on the one clicked.
  Rename and delete stay per table. A table taken out while editing has its file removed when the recipe is saved.

## 3. Fixed words of a recipe (found while checking a 22 November recipe on the 25 October issue)
- Ranges of months ("July-October,", "Jul/Sep") are no longer taken as words that stay the same from issue to issue.
  They were: the share-index table's end line was "July-October," and the L/C table's anchors held "over
  July-September,", so the 25 October issue was refused.
- The line that ends a table, and the line that moves its box up or down, must have at least three letters of
  fixed words. A superscript "P" under the share-index table matched lines inside the table on the next issue,
  which would have read 1 row of 2. Without such a line the table keeps the box's height and a row of numbers just
  under it refuses the table (R16b's rule). Stub proof: without the three-letter rule, the recipe-set test fails
  ("finds page 1 with 1 rows; the box has 2").

## Checked
- `tests/r21_pdf_layout.rs`: start and end of four pieces of text equal `pdftotext -bbox` to 0.6 pt; ruled lines of
  page 1 (column border at x = 185.9); suggested names; a set refused whole when a name is taken; both tables read
  back with pdftotext's numbers (DSEX 4,901.38; L/C Total 18.432). With `R21_OCT_PDF=<the owner's 25 October file>`
  (not committed; project folder `pivotry/r21/`), the recipe made on 22 November reads 25 October: DSEX 5,044.34 ...
  4.26 and L/C Total 11.822 ... 0.09, as `pdftotext -layout` prints them.
- `src/ui/r21_tests.rs`, driven with the pointer on the 22 November issue: text drawn at its size and inside its
  width, the two "19 Nov ... over ..." headings side by side without overlap, rows 10 pt apart as printed; two
  tables on two pages added, switched, saved with one button, imported (values read back through Polars); the file
  opened again matches and ticks both; the saved list groups them and opens both in the editor; a set with two
  tables of one name is not saved.
- Pictures: `R21_WRITE_SHOTS=1 cargo test --bin MicroParquet r21_write_shots` (add `R21_PDF=<pdf>` for an own file)
  writes the Mark step with two tables, fit and zoomed, light and dark, to `target/r21-shots/`.
