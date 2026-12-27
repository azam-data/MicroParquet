# The design gallery

Project format 29 (a chart keeps its design). Asked for by the owner on 26 and 27 Dec 2026: ready-made designs that fill themselves with
the user's own columns, all 38 designs and 8 whole pages in this release. The approved sample is the "Design gallery sample" artifact.

One window with four tabs: **Designs** (38), **Whole pages** (8), **All charts** (the old chart gallery) and **Recipes** (the old recipe window).
It opens from Visuals ▸ More charts… (Build tab), Dashboard ▸ Templates ▸ Ready-made pages / Ready-made charts, and Ctrl+K ▸ Design gallery.

## How a design works
- The engine (`src/designs/data.rs`) reads and totals the columns with Polars, from every row the table keeps after its steps. The drawing and the
  sentence above it are the sample's own code (`assets/designs/designs.js`), run in the small script engine the recipes brought, then turned into the
  app's shapes. So the screen, dashboard, report, slides, PDF, PowerPoint, web page and Excel all show one drawing.
- A design is an extended chart of the kind "Design", kept in the project with its columns, its "only rows where" and its look.
- Picking columns: by what a column holds first, by its name second (`src/designs/fit.rs`). Where nothing fits, the window says what is missing and
  names the open tables that have it. A page puts each design on the first open table whose numbers can be worked out.
- A rate is weighted by its balance. With no amount to weigh it by, the design refuses and says so.
- A balance is read on its last date. Part weeks at the two ends are left out of weekly figures.
- The heading is worked out from the numbers, so it changes with them. A dashboard card shows it as its title until the user types another.
- "Save as my design" keeps a small file in `my_designs` next to the program: columns and look, no numbers.
- Pivotry has neutral names for the same designs and pages.

## Changed on the way
- **A dashboard page longer than its shape lost its last cards in the PDF.** This was so for any 12-column page before this work. The whole page is now made to fit the sheet.
- In All charts a click shows the chart at the right; "Use this chart" or a double click takes it. Before, one click took it.
- Pick a recipe under More charts opens the Recipes tab; the separate recipe window is gone.
- Vertical space in the card settings: the scroll bar now runs beside the fields, not over them.

## Not the same as the sample
- The blue look is pale blue cards with dark blue text, not the sample's royal blue with white text: the owner found that harsh and picked this
  one of three (27 Dec 2026). Look ▸ Pale blue.
- + New Visual makes a plain chart to fill, as before the gallery; More charts… on its Build tab opens the gallery, on Designs (owner, 27 Dec 2026,
  after using the first build: the bar, line and donut were hard to find under All charts). This takes back the earlier choice that + New Visual opens
  the gallery. A design that is added from there takes the place of the new visual if nothing was put on it yet.
- The window has the app's own window corner, shadow and close button, so it moves and closes like every other window. A click outside does not close it.
- No light/dark button in the window's head: the app's own is in the top bar.
- No "New" filter and no "new" marks: in the first release that has them, all the designs are new.
- "Change design…" changes the design in its place. The sample added a second one.
- The Templates menu keeps the app's own page layouts under the two new lines, in place of "Empty layouts…".
- Send to Report and Send to Slides stand beside Send to Dashboard; the sample had only the last.
- Text is drawn by egui, so letter edges differ slightly from a browser's.

## Corrected after the owner's check (27 Dec 2026)
- **Value ridges / Rate ridges**: the tallest ridge lost its top when it stood on the first line. The first line now stands as low as the ridges need.
  Every other design was drawn with uneven numbers at three sizes, and those that reached past
  their room were corrected too: Rate bubbles, Bond timeline, the cash tide, Maturity wall, Limits on one line and District spikes. Words are moved in
  from the edge in every design. `no_design_is_cut_off_whatever_its_numbers_are` keeps it so.
- Stub proofs: with the old ridge height that test fails (17.8 points cut); without the line break `nothing_on_the_left_is_cut_at_its_right_edge` fails.
- **The gallery's left side** was cut on a screen of 1280 points: "Only what fits it" did not go to the next line, and made the cards wider than the list.

## Limits
- The district map knows Bangladesh's districts only.
- Excel gets a design's numbers as a table, not as a picture or an Excel chart.
- In PowerPoint a design is made of shapes that can be moved and recoloured; it is not a PowerPoint chart with a data sheet.
- Clicking a mark in a design does not filter the other cards. The page's filters do reach the designs.
- PowerPoint files were opened in LibreOffice, not in Microsoft Office.

## Checked
- `tests/v6_designs.rs`: every design draws its sample in both looks at three sizes; the pages' figures against totals worked out by hand; odd data.
- `src/ui/v6_designs_tests.rs`: gallery to Visuals and Dashboard, change, Undo and Redo, a whole page, the four files, "Save as my design".
  `DESIGNS_WRITE_SHOTS=1` writes the pictures to `target/designs-shots/<edition>/`.
- `src/dash_export.rs`: a page longer than its shape keeps its last cards.
- Stub proofs: with the balance weighting taken out, `the_pages_figures_add_up` fails (7.92% against 8.09%); with the page height taken from the
  shape alone, `a_page_longer_than_its_shape_is_exported_whole_unless_a_picture_sets_the_shape` fails. Both restored.
