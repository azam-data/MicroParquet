# v6 R1: Report studio, decisions

What was built: the Report page redrawn to the v6 prototype (`navigate('report')`). Toolbar (A4/Letter, Portrait/Landscape,
Logo…, Live/Frozen, Watermark, + / Insert Block, Preflight Check, Export PDF, Burst PDF), the paper with its running
header and footer, blocks with a grip, a hover toolbar (insert below, duplicate, delete) and edge drags, the slash-command
menu, and the inspector (note, slash commands, live tokens, running header and footer, selected block).

Code: `src/ui/v6/report.rs` (page), `src/ui/v6/report_inspector.rs`, `src/ui/theme_report.rs` (REP_* sizes with the
prototype's names), `src/report_marks.rs` (bold, italic and link marks, word wrap for the PDF). Old Report studio drawing
in `shell6.rs` and `app.rs` deleted.

## Format
- Project format is now **version 9**: `ReportDesign.watermark`, `ReportDesign.frozen`, `DesignBlock.unit`, and the
  Callout, 2 Columns and Sign-Off blocks. Fixtures and replay hashes regenerated.

## Choices
- **Notes with marks**: `**bold**`, `_italic_` (only at word edges, so `snake_case` stays), `[words](address)`. A block
  being edited shows the marks as typed; the page and the PDF show them styled. Unpaired marks stay plain text.
- **Frozen**: Frozen copies every live token value with the time; the page, the header and the PDF use those values until
  Live is chosen again. Saved in the project. Freezing waits while the numbers are still being worked out.
- **Table unit**: each table block has a Unit (default: the app's unit from the status bar). The page and the PDF use the
  same function (`pivot_table_text`), so they always show the same cells; a test pins it.
- **2 Columns** prints as two half-width callout-style boxes on one line; it is always full width.
- **Delete** keeps at least one block on the page.
- Every page action is one undo step through `settle_report_edit`; Viewer mode refuses them all with one message.

## Not matched to the prototype (egui or scope)
- Icons: Phosphor glyphs for the grip (⋮⋮), duplicate (⧉), delete (✕) and print (🖨); "+" for the full-width "＋".
- Callout fill: a 6% tint of the brand colour (MicroParquet blue / Pivotry teal), not a fixed teal-50.
- Selects (Watermark, units) are egui's own drop-downs.
- Italic is drawn as slanted text (no italic font is bundled), on screen and in the PDF.
- Links print as coloured text; the PDF has no clickable link yet.
- Page breaks: a page ends at a page-break block; a page longer than the paper runs on in the PDF. The prototype's
  note says breaks come from the PDF layout; the note's last sentence was changed to say what the app does.
- Burst PDF and Preflight Check are shown greyed: they come with R2 (PDF exports).
- Header right says "Live data", the as-of date or "Frozen snapshot · <time>", not "LIVE RECONCILED DATA".
- Sign-off says "Approved" without a fixed committee name (no hard-coded wording).
- KPI strip values are the exact token values, not scaled to the app's unit.
- Extra inspector parts kept from earlier sessions: logo, as-of and page-number ticks, "Measures worked out on", the
  selected block's settings (table, unit, chart, KPI measures, sign-off names, width/height, move up/down).
- A Chart command was added to the slash menu (the prototype has none; charts are sent from Visuals).
- The slash menu opens with the "/" button or by typing "/" in an empty block, not on every keystroke.
- Messages go to the status line (no toast).
- The PDF's header style is unchanged until R2.
