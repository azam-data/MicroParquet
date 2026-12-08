# R16c decisions: making a PDF recipe in the app (part 2 of 2)

R16b added "Mark a table" to the PDF wizard. R16c does the five things R16b left (its item 9).

1. **Zoom and edge handles.** The page sits in a window of its own (`PDF_MARK_VIEW_H`, 440 px) with
   "−", "+" (×1.5 each, up to ×6) and "Fit page". Zoomed in, the page scrolls inside the window; the
   window and the controls beside it keep their size, and the controls scroll on their own, so the
   dialog fits 1536 × 864 at 125 % without scrolling to reach the page. With "Lines and edges" (was
   "Column lines") the box has a square handle in the middle of each edge: drag one to move that edge.
   Near the top or bottom edge the edge's handle wins over a column line. The rest of a table on the
   next page has the same handles.
2. **Column names.** "Column names" (folded, under Rules) lists every column with its printed heading
   as the hint; a name typed there is the column's name in the import and in later issues
   (`BoxTable.names`, by column). The printed headings are kept (`TableGrid.printed`) so the editor
   can show them. With "Columns follow the headings" (3) only the text columns on the left can be
   renamed: the columns of numbers take each issue's own headings.
3. **Group headings.** A heading printed over several columns heads each of them ("WAIR for Deposits"
   → columns 1 to 3, "WAIR for Loans and Advances" → 4 to 7; "Spread" stays alone). The columns are the
   run whose printed width is centred under the heading and at least as wide as it, each with a
   heading of its own lower down, none with a heading on the group heading's own line, and all of one
   sort (all columns of numbers, or none: so the remittance report's "State Owned Commercial" over the
   name column never joins the "June" column). The PDF itself sometimes prints two headings as one
   piece of text ("Below 1 year 1 year & above" in the WAIR file); that piece still goes to both
   columns, and the user renames them.
4. **Columns that follow the headings** (`BoxTable.follow_headings`, a tick box). On each issue the
   heading lines and the column lines are found afresh, the way the app first suggests them. The table
   is read only if: the text columns on the left are as many as when the recipe was made and carry the
   same headings; every column after them is a column of numbers with a heading; no two of those
   headings are the same (two "July" columns mean a heading line was cut off); and no number on a row
   lies outside the box (the table grew wider). Anything else refuses the table with "Layout changed".
   Because the app finds the lines itself, saving checks that it finds them the way the user marked
   them on this file; if not, the save is refused and says to press "Suggest again" or untick the box.
   - Suggested column lines now leave out a line that would make a column with nothing in it (the
     21 Nov remittance box had an empty column between "October," and "October, 2026").
   - The start line (which moves the box up or down on a later issue) is now the first line of the box
     with words that stay the same; the month-end remittance's first heading line ("June, 01-04, ...")
     has none, so its recipe used to keep the box where it was drawn.
   - Checked on the owner's 31 Jul 2026 issue (7 columns) and the 21 Nov issue (5 columns): one recipe
     made from either reads the other (`R16_JUL_PDF`, test `r16c_month_end_and_the_21st_...`).
     In CI the same rule is checked on the 21 Nov issue with one week's column taken out.
5. **Tables over two pages** (`BoxTable.next_area`). "The table goes on to the next page" asks for a
   second box on the next page; the column lines are shared. When the second page prints the headings
   again (the start line found among its first lines), those lines are not rows. On a later issue the
   table ends at the line that ended it when the recipe was made ("Source: ..."); found on the first
   page, the table had no rest this time; found on neither page, the table is refused. With nothing
   below the table, a row of numbers right under either box refuses it. Checked on the WAIR page split
   in two after different banks (no real two-page table was at hand).
6. **Every matching page** (`BoxTable.every_page`, "Read every page like this one"). Every page that
   has the anchor words is read with the same marking, into one table that starts with a Page column and,
   when the title line above the box names the period (`title_text`, the title's unchanging words), a
   Period column ("August, 2026"). Anchor words need not pick out the page alone (the WAIR file has the
   same title on 13 pages); the series page 14 does not have them. A page with the words that does not
   read, or whose headings or column kinds differ from the first page's, refuses the whole table and
   names the page. In long format the period is the title's and the column heading goes with the
   indicator ("WAIR by bank · Spread (7) - (3)"). "Every page" and "goes on to the next page" cannot be
   ticked together.
7. **Saved recipes.** "Saved recipes…" on step 1 and step 2 opens a list of the user's own recipes
   (`<data folder>/pdf_recipes/user_*.json`; the built-in ones are not listed). Each shows its table
   name, publication, unit and options, and offers:
   - **Open in the editor** (needs a PDF read): the marking is put where the recipe finds the table on
     this file, or where it was made, with the reason, when the file does not read. "Save recipe and
     import" then writes the same file again (`save_recipe_over`); a new table name saves under the new
     name and removes the old file; a name another recipe has is refused.
   - **Rename…**: table name and publication (the file name follows); a name already taken is refused.
   - **Delete…**: asks first ("This cannot be undone"); only `user_*.json` files can be deleted.
   A recipe file that does not load is listed with the reason, so it can be deleted.
8. **Old recipes.** The new fields are `#[serde(default)]`; an R16b recipe loads and reads the same
   (test `r16c_an_r16b_recipe_still_loads`).
9. **Step 2's page picture** now marks a hand-marked table's rows (before, its band had no width).
10. **Tests.** `tests/r16c_recipe_editor.rs` (engine, real files, values from `pdftotext -layout`) and
    `src/ui/r16c_tests.rs` (pointer-driven: edge handles, zoom, every page imported through Polars,
    saved recipe opened, saved over itself, renamed and deleted). Stub proofs: without group headings
    the group-heading test fails; without dropping the repeated headings the two-page test fails.
    Pictures: `R16C_WRITE_SHOTS=1 cargo test --bin MicroParquet r16c_write_shots` writes the Mark step,
    zoomed, and the saved-recipe list, light and dark, to `target/r16c-shots/`.
