# Pivot columns that fit (29 Dec 2026)

The owner, testing the final build: "the table has somehow lost its form ... most of the time i need compact form for better
visibility." One field in Rows, Bank in Columns, one value.

## What was found
- **The layouts were not broken.** Compact, Outline and Tabular differ only in how several Rows fields are shown. With one field
  there is nothing to nest, so all three look the same (Excel does this too, and so does the prototype).
- **The columns were too wide**, in all three. A pivot column was measured as a Data page column: its heading at 14 px instead of
  11, with room for a sort mark and a type badge it does not have, and padding counted twice. "Balance (Closing balance)" took 278
  points where 144 are enough, so the third bank was cut off.

## What was chosen
- **A column is as wide as what is in it**: the heading or its widest number, in the sizes they are drawn in, plus the prototype's
  padding. A Columns value ("Conventional") uses the room of all its columns together.
- **No number is cut.** The first 100 lines and the largest and smallest number of the whole column are measured, so a Grand total
  below line 100 counts.
- **Widths follow a change** of fields, layout, units or decimals. Folding a group keeps a width set by hand.
- **The frame ends with the last column**, as the flat table's does since U2.
- **The layout switch says so** when you point at it with one field in Rows.

## Not matched to the prototype
- The prototype stretches the matrix over the whole card (`w-full`). The app fits it to its contents (owner's wish; chosen in U2).
- The prototype draws Outline as Compact; the app gives each field its own column (chosen in T3).

Tests: `t3_columns_fit_...`, `t3_a_total_far_down_...`, `t3_the_layouts_differ_...` in `src/ui/v6_t3_tests.rs`. The first and third
failed on the old code. Pictures: `V6T3_WRITE_SHOTS=1`.
