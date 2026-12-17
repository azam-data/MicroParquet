# S2: picking single values from a PDF table (decisions)

Scope: the owner's point 3 of 16 Dec 2026, first half. Sometimes only one number of a table is needed, with a row name
and a column name printed elsewhere in the table: "Private sector credit growth" (row name, first column),
"October 2026" (column name, third heading line), 4.07 (value, fifth column). The second half (a value read from a
sentence, "reserve is adequate for 4.5 months") is S3. Both editions.

## How it is used
- In "Mark a table", draw the box round the table as before (headings included), then under **Output** choose
  **Picked values (only the numbers you pick)**. The table to pick from takes the page's place ("Table to pick from" /
  "Page" switch it back), with every heading line shown on its own row (H1, H2, ...).
- **Click a number.** The app suggests the row name (the first text cell of that row with words in it) and the column
  name (the lowest heading line printed over that column). Click another text cell of the same row to change the row
  name, or any heading cell, of any column, to change the column name. **Add this value** keeps it.
- Picked values are listed under Output, each with a box for the name it is imported under (empty: the row name
  without "c)" or "12." in front) and a button to take it out. Picked cells are ticked in the table.
- Import once or save the recipe, like any table. A recipe can mix picked tables with whole tables.

## What is saved and how a later issue is read
- A pick is part of the marked table (`BoxTable::picks`, shape `TableShape::Picks`), so the box, anchor words, start and
  stop lines, row changes and every refusal of R16b-R22 apply unchanged: the whole marked table must read, or the
  picks are refused. Old recipes load as they were (`#[serde(default)]`; a table without picks saves no `picks` key).
- **The row** is found by its name's words that stay the same from issue to issue (`stable_words`: no digits, no
  months), compared whole (so "Credit to the Private Sector" never matches "Total credit to the Private Sector").
  When the same name is printed more than once in the table, the pick keeps which one it was and how many there were;
  a later issue with a different number of them is refused.
- **The value's column** is found by its place (the column lines of the marking). With "Columns follow the headings"
  it is found by its heading's fixed words instead, and the column name must then be printed over the value's own
  column; a heading with no fixed words of its own is refused when the pick is made.
- **The column name is read afresh from each issue**: the text of the picked heading line over the picked column.
  "September, 2026" in the 22 November issue becomes "October, 2026" in the next one, with no change to the recipe.
  ("Add the year from the title to headings" applies to it too.)
- Refused, in words, never guessed: a row name printed a different number of times, an empty cell, text where the
  number was, an empty heading where the column name was, two picks with the same name and period, a table read on
  every page (picks need one table).
- Refused when the pick is made: a value that is not in a column of numbers, a row name with fewer than three letters
  of fixed words ("11.", "a)"), a row name from another row.

## Output
- One row per pick in the long format's columns: `indicator` (the pick's name), `period` (the column name as printed),
  `value`, `unit`, `status`, `publication`, `issue`, `page`; `breakdown` is empty.
- **`period_date`, new for every long-format table** (owner's decision, 16 Dec: "both"): the date the period names, a
  Date column next to `period`. A day ("22 November 2026", "31/10/2026", day first as in CBS files) is that day; a month
  with its year ("September, 2026", "Oct-26", "June'26") is the month's last day. A period that names no single date
  (two months such as "Sep'26 over Sep'25", no year, a fiscal year, a range) has none: the cell is empty and the period
  is still there as printed. Considered and not chosen: refusing such periods (most growth columns are "X over Y").
- The tidy tables of whole tables in long format get the column too (the picks and long tables share one tab).

## Not done here
- Picking by clicking on the page picture itself (the table under the page is exact and needs no new hit testing).
  The dialog's size and a pop-out page are S1 (separate thread); the picking table uses the page's place in the
  meantime, so it fits at 1536 x 864 at 125 %.
- S3: a value from a sentence, with the row name typed or taken from it and the period from another spot on the page.

## Checked
- `tests/s2_pdf_picks.rs` (weekly indicators, 22 November 2026, table 11-12 on page 1): "c) Credit to the Private
  Sector" gives 4.09 under "Sep'26 over Sep'25" and 1827941.70 under "September, 2026" (pdftotext -layout prints the
  same), named and dated; a later issue's heading is read afresh; refusals for a doubled row name, an empty value, two
  picks with one name, and picks that could not be found again; period dates.
- `src/ui/s2_tests.rs`: the same two picks clicked in the app at 1536 x 864 at 125 %, saved and imported into one tab,
  and matched and ticked when the file is opened again. `S2_WRITE_SHOTS=1` writes light and dark pictures to
  `target/s2-shots/`.
- Stub proofs: with `read_picks` taking the first matching row whatever the count, `s2_a_row_name_printed_twice_refuses_the_table`
  fails; with `head_cells` empty, `s2_picked_values_read_with_their_row_and_column_names` fails.
