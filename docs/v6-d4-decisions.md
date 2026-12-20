# v6 D4: PDF import page: decisions

Session D4 of the Pivotry v6 build plan ("PDF import page: recipes sidebar, 4 modes, pop-out, period read from the page").
Checked against `Pivotry-v6.html` (`openPdfImportWorkspace`, `renderPdfImportModal`), measured from a Tailwind 3 build at 1536 x 864.
Pictures: `pivotry/v6-shots/d4/` (`compare_PDF-import.png`, `compare_PDF-import-read.png`).

## What changed
- **One page replaces the old four-step PDF wizard** (`src/ui/v6/pdf_import.rs`; the old steps, `render_pdf_wizard`, the step
  buttons and their page preview are deleted from `pdf_wizard.rs`, which now only holds the page's state and its import actions).
  The page is 96vw x 94vh with the prototype's 44 px header, a 2 / 6 / 4 column body (recipes, page, table) and its sizes in
  `src/ui/theme_pdf.rs` (every `PDF_*` constant moved there from `theme.rs`, with the prototype's class in each comment).
- **Header**: "PDF Import" badge, file name, "Page n of m", the four modes, the zoom group (− 100% +), Auto-Detect Guides, Pop out
  page, Save recipe, Load Table into Data Studio, and the cross.
- **Four modes** (one switch, `PdfMode`): Column guides = the box and its column lines (numbered guide circles as in the prototype);
  Lines & edges = the row lines (split / join / leave out) and the box's edges; Picked values = single cells picked in the table read
  from the box; Values from sentences = S3's sentence reading. Clicking a mode on a file a recipe already reads starts marking it.
- **Recipes sidebar**: "SAVED RECIPES" lists the user's own recipes, grouped by publication ("2 tables · column guides"); the one in use
  is highlighted. "Edit recipes…" opens the rename / delete / open list (the old R16c list, restyled). "This recipe makes" lists the
  tables of the recipe being made or read, with "+ Add another table".
- **Live Extracted Table Preview**: what the box (or the saved recipe) reads, with "Guides at: 24% · 52% …", the "n rows · n cols"
  pill, the first 12 rows (all rows are imported) and the **Extraction Quality Checks** card. Check lines come from the engine
  (`src/pdf_checks.rs`): the period read from the page (`Period read from the page: P → period_date dd/mm/yyyy (never typed into the
  recipe)`, or the list of periods when the table has several), every value found once, numbers read and separators taken out, blanks,
  Total rows kept and marked, unit.
- **Period read from the page**: the period is never typed into a recipe; the check line says which period the page gave and the
  `period_date` it becomes, or that `period_date` stays empty when the page names no single date (owner's rule of 16 Dec).
- **Save recipe** only saves (the page stays open, the sidebar lists it); **Load Table into Data Studio** imports. Before, saving also
  imported.
- **Zoom**: 100% is the PDF's true size (1 pt = 1 px, as the prototype's 590 px page), 70% to 150% in steps of 15 (prototype's control).

## What does not match the prototype (told to the owner)
1. **Page arrows**: the prototype has none (its page is fixed); the app needs them, so "‹ ›" float at the foot of the page pane.
2. **A click on the dimmed backdrop does not close the page**, so a half-marked table is never lost by a stray click. Esc and ✕ close it.
3. **Icons**: ⧉ (Pop out) and ✕ are drawn with the app's Phosphor icon font; the app's text font has no such glyphs.
4. **Extra items**: "Inspect layout…" (opens the PDF's positioned text as a table, kept from R16), a "Settings for this table" card
   under the checks (heading lines, rows, pages, rules, the recipe's names; the prototype has no place for them) and tick boxes in
   "This recipe makes" (which read tables to load).
5. **No "Sum matches PDF footer" check**: the engine has no footer-total check yet. The checks shown are the ones the engine makes.
   "Percentage strings parsed to Float64" is folded into "n numbers read, thousands separators taken out".
6. **Wide (landscape) pages** at 100% are wider than the page pane: the pane scrolls sideways. Zoom to 70% to see the whole page.
7. **The table to pick from** (Picked values) shows in the page pane with a "Table to pick from / Page" switch, as S2 built it; the
   prototype shows only the page.
8. **No backdrop blur** (egui can't blur).
9. **Recipes list** (Edit recipes…) is its own small window over the page, not a panel inside it.
10. **The page stays paper-white in dark mode** (as the prototype).

## Tests
`src/ui/v6_d4_tests.rs` (header row on the prototype's line, the four modes, the period check on a read table, zoom steps) and
`pdf_checks` unit tests; the R16/R16b/R16c/R21/S1/S2/S3 tests now drive the new page. `D4_WRITE_SHOTS=1 cargo test --bin MicroParquet
d4_write` writes the pictures to `target/v6-d4-shots/`.
