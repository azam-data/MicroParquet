# v6 D6: the Data page body to the prototype, and the size of the whole app: decisions

The owner opened the C3 Windows build and found that the Data page was not the approved design. The top bar, rail and ribbon matched,
but the body still had the old tall grid with its dark summary band, the Filters / Control column / Rows bar, the tab strip, and the old
Steps list. The owner also said the app looks "small and pixelated" next to the prototype. D1 had built only the ribbon. Its decisions
file lists the Sources pane as "not built", and no session was planned for the grid or the step cards. Checked against `Pivotry-v6.html`
(`renderDataStudio`, `renderDataRightInspector`, `computeColSummary`), measured in Chromium at 1920 x 1040, the owner's window. Sizes
are `DP_*` in `src/ui/theme_datapage.rs`, each with the prototype's class.

**Measuring note.** Earlier sessions put the Tailwind build's styles before the page's own `<style>`. The Tailwind CDN puts them
after, so in the owner's browser `grid` beats `.pv-seg`'s `inline-flex`, and the line heights differ by a pixel or two. D6 measured
with the CDN's order: a row is 25.3 px, the heading 34, the summary row 24.8, a sources entry 42.4.

## Why the app looked small and soft
- **Size.** At the same zoom the app and the prototype are the same size: the prototype's root font is 12.5 px and the app draws
  12.5 pt at 100%. But every prototype picture we compared against was taken at **125%** (the office laptop's scaling), while the
  owner's 1920 x 1040 screen runs Windows at 100% and the app at "App 100%". So the approved look is 25% larger than what the owner
  saw. Picture: `pivotry/v6-shots/d6/size-compare.png`.
- **First start now picks the size.** When no zoom is saved, the first frame that knows the system's scale (`native_pixels_per_point`)
  sets the zoom: **125% on a 100% screen**, and 105% as before on a screen already at 125% or more (the office laptop). The pick is
  not written to `settings.json`. Ctrl+0 goes back to it. A zoom the user saved is never changed (`theme::screen_zoom`,
  `MicroParquetApp::pick_screen_zoom`).
- **Soft text is an egui 0.29 limit.** egui draws glyphs without hinting or ClearType. The renderer fixes the coverage gamma at 0.55
  (`egui_glow` calls `srgba_pixels(None)`). Text is already placed on whole pixels. Glyphs are drawn at exactly size × scale, with no
  supersampling. Drawing plain text in Source Sans 3 Medium instead of Regular made almost no visible difference, because most labels
  already name their weight. At 125% the glyphs are larger, so they come out much sharper; that is the lever this release has.
  **Font hinting arrived in egui 0.34** (March 2026: skrifa + vello_cpu). Light-mode text improved in 0.32. We are on 0.29 and the
  latest is 0.38. Upgrading means five or more breaking releases: Rounding became CornerRadius (192 uses), menus and popups were
  rewritten (about 84 uses), plus UiBuilder, egui_extras, egui_plot and egui-phosphor, and the screen tests pin pixel positions.
  Estimate: 2–4 sessions. It is left for the owner to decide (it changes dependencies).

## What the Data page is now (new shell; the Classic layout keeps its own)
- **Grid** (`src/ui/v6/data_grid.rs`): on the canvas (`p-2`), a ruled table with a 1 px line under every row and between columns.
  The heading row (34 px, `--bg-elevated`) has the type badge, the name in Source Sans SemiBold 12, and a ▾ at the right end that
  opens the column's menu (sort, copy). A click on the heading selects the column: its heading turns accent-soft and its cells
  accent-subtle. The **one summary row** (24.8 px, accent-subtle) has Σ in the # column and "Count · **36** ▾" in each column. Rows
  are 25.3 px with 12 px text; numbers are right-aligned in JetBrains Mono, and everything else is Source Sans, as in the prototype.
  Column widths fit the heading, the summary and the first rows; when they are narrower than the canvas they share the room
  (`table.w-full`). The cell texts, summary values and menus come from the same functions as the Classic grid, so the numbers are
  the same.
- **Queries & Sources** (`src/ui/v6/data_page.rs`, 196 px): replaces the tab strip, as in the prototype. Each table shows its name and
  "Fact / Lookup / Date / Table · n rows" (the Model page's kind). A click opens the table, a double-click renames it, and a
  right-click opens the table's old tab menu (rename, duplicate, explore, send to report, re-run, close). The ＋ opens a file. The
  ribbon's **Sources** button shows and hides the pane (it opens with the page, as in the prototype).
- **Filter Bar** (34 px): the ribbon's **Filter Bar** button. It has "Filter:", a column, and "Contains text or value…".
  **Choice:** the prototype filters on screen as you type. The app's filters are steps, so pressing **Enter adds a filter step**
  ("contains"). The table's filter steps show beside it as chips (click to edit, ✕ to remove), with "+ Add condition" and
  "n rows shown".
- **Steps cards** (`src/ui/v6/data_steps.rs`): "Steps (n)" counts the source card, as the prototype does. Card 1 is the source:
  "Source (file)" and its `Data.Table("…")` line. Each step card shows "n." in the accent, the step's name, and its written line in
  the step language, cut with "…". Hover shows ✕, which deletes the step (Undo brings it back). The foot has one **Edit Full Pipeline
  Script** button (the step log editor). A broken step's card is red with its reason, and a turned-off step is dimmed with "(off)".
- **The Steps / Column switch** is the prototype's `.pv-seg` (11 px, two halves) in a `p-2` head. The panel's own hide arrow is gone
  in the new shell, because the ribbon's **Steps & Column** button hides the panel.

## Review fixes (same PR)
- **Control column tinted.** With no column picked, the control column is the tinted one (its heading accent-soft and its cells
  accent-subtle), as the prototype opens on Balance. Picking a column moves the tint.
- **Icons the prototype's size.** The rail icons were 16 px; the prototype's `w-4` is 12.5 px (12.5 px root). The top bar's gear is now
  12.5, the search glass 10 and Undo/Redo 12, each sized so the Phosphor glyph has the same ink as the prototype's icon.
- **Badges** in the grid's headings use the prototype's `px-1` and `gap-1.5` (the Classic grid keeps its own).
- **Model page with no links yet:** the tables are laid side by side across the canvas, not stacked in the last column.
- **Name box:** a project with no name yet (Auto-Explore on a plain file starts one) shows "Untitled project" instead of nothing.
- **Pictures at equal scale:** the comparison is drawn with App 100% and the edition's own number format (Pivotry: plain numbers);
  the earlier picture used the screen tests' Crore setting, which the real Pivotry never shows.
- **The empty Dashboard card after Auto-Explore** is the empty page's "what to add first" hint, seen behind the Auto-Explore preview
  until "Add as a dashboard page" is pressed. Not changed.
- **The last column still needs a scroll** in Pivotry: its summary shows the full total (2,946,267,745.98), where the prototype shows
  millions (2,099.56M), so Balance is wider. Dates sum as Min (the app's rule), where the prototype counts them.

## Kept functions the prototype has no place for (and where they went)
- **Control column**: in the status bar. Click "Control [Balance]:" (or "Control: none") to pick a number column or none.
- **Paging** (the app reads 100 rows at a time so big files open at once): a slim "Rows 1–100 of 2,000 |< < >" row under the grid,
  shown only when there is more than one page. The prototype shows every row.
- **Edit, move up and down, turn off and on, duplicate, insert after**: on a step card's right-click menu. A double-click edits.
- **Save macro / Load / To .py**: removed from the panel. They are in Share ▸ Macros ▾ and Share ▸ Python code, as in the prototype.
- **"+ Add step at the end"**: removed (every step is on the ribbon). "Insert the next step after this one" is on the card menu.
- **The summary's choices**: a click on a summary cell opens every aggregation the app has (Sum, Average, Weighted average with its
  weight, Min, Max, Count, Distinct, None). The prototype cycles Sum → Avg → Min → Max → Count, which would lose the weighted average
  that rate columns need.

## Not matched (egui limits or choices)
- The ▾ is painted as a triangle the size of the browser's (0.49 em; the app's fonts have no ▾ glyph, and egui's fallback drew a dot).
- No row hover tint (`hover:bg-[var(--bg-hover)]/70`), and no quality line under the headings (`showQuality`). The prototype's line
  is hard-coded "100% valid". View ▸ Quality / Distribution / Formula Bar stay dimmed.
- No Grid Zoom in the status bar (View ▸ Grid Zoom stays dimmed). App zoom covers it.
- The source card's line is the app's step language (`Data.Table("alco_deposits")`), not the prototype's `Parquet.Read(…)`, which
  the language does not have.
- Text is softer than in a browser at 100% (see above).
- Pivots that show as the app grid (the Pivots page) now use the same ruled grid.

## Tests
`src/ui/v6_d6_tests.rs`: first-start zoom (100% screen, 125% screen, saved zoom kept), plus the screen tests below.
`D6_WRITE_SHOTS=1 cargo test --bin MicroParquet v6_d6` writes the pictures to `target/v6-d6-shots/<edition>/`.
`D6_WRITE_PAGES=1` writes every page, plain file and after Auto-Explore.
