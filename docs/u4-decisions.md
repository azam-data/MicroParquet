# U4: freeform Report studio layout (decisions)

Scope: the owner's point 5 of 12 Dec 2026. Report studio blocks stacked one under another; the owner wants to make a block
narrower and put another block beside it (for example a chart with a table or text next to it), and to drag blocks around.
Both editions (the Report studio is shared).

## Layout model: lines of blocks, not free x/y
- A block has a width (percent of the page's content width, 20 to 100 in steps of 5) and a "beside" flag: it sits to the right
  of the block before it, on the same line, while the line's widths add up to 100% at most. A page break is always a line of
  its own. Up to five blocks fit a line (20% each).
- Chosen over free x/y positions (a canvas like the dashboard) because the report is paper: tables and text run onto the next
  page, and the PDF must work out where each page ends. Lines keep that working: a line is as tall as its tallest block, and
  everything under it moves down. Free positions would let blocks overlap and leave no rule for a table longer than a page.
- Saved in the project as two new fields of each block (`width`, `beside`, both `serde(default)`). A report saved before has
  width 0 and beside false on every block, which means full width on a line of its own: it opens, looks and prints exactly as
  before (pinned by a test that also checks the PDF document has no rows).

## Designer
- Drag to move: each block has a grip (six dots) at the left of its toolbar; its name tag drags too (a click still opens it).
  While dragging, the block under the pointer is tinted and one of its edges is marked, and a tip says where the block will go:
  - left or right quarter of a block: beside it, on that side;
  - top or bottom half: on a line of its own, above or below the target's whole line.
  Letting go anywhere else, or pressing Escape, leaves the block where it was.
- When a block dropped beside others would make the line wider than 100%, the line's blocks share it equally (2: 50/50,
  3: 35/35/30, 4: 25 each, 5: 20 each). A line that still has room keeps the widths as they are.
- Width: drag a block's right edge. When there is a block to its right, the two trade width (the divider between them moves,
  the line keeps its width); the last block of a line can grow only into the room the line has left. A tip shows the width
  while dragging. Widths snap to 5%.
- Keyboard path: a selected block shows a Width list (100, 75, 60, 50, 40, 25%) and a "Beside the block before" tick box.
  The up and down arrows still swap a block with the one before or after it; each takes the other's place and width on its
  line, so lines stay as they were.
- A new block from the Add buttons goes after the selected block's whole line, full width on a line of its own.
- Deleting or moving out the first block of a line leaves the rest of that line together (the next block starts the line; it
  does not jump up beside the line above).
- Every drag, resize, width pick or tick is one undo step (the existing report undo snapshot, taken when the mouse is let go).
- Viewer mode draws the lines but has no grips, no edges to drag and no Width list.
- A KPI strip in a narrow block puts its cards under each other as needed, so it never pushes the line wider than the page.
  A block's toolbar leaves out its width (e.g. "40%") when the block is under 260 pt wide; the Width list shows it.

## PDF
- A full-width block on a line of its own prints exactly as before (and still runs onto the next page).
- A narrower block alone on its line prints at its width at the left, and still runs onto the next page (a long table keeps
  its header on every page).
- Blocks side by side print in their columns, 5 mm apart; the gaps come out of the blocks' widths so the line ends at the
  right margin. Text wraps to its column, charts are drawn at the column's width (and so shorter), tables measure their
  columns against the column's width and go in parts when wider. A line starts a new page when it does not fit in what is
  left of the page.
- A block beside another block can't run onto the next page (the blocks beside it would have nothing to stand next to). A block
  too long for one page at its width is refused with a message naming it and saying what to do: "… Give it a line of its own
  (it may then run onto the next page), or make it shorter." Nothing is cut silently.
- A heading inside a line still counts for the contents page, at the line's page.

## Not done
- Free x/y placement and blocks overlapping (see above).
- Lines of different heights stay top-aligned; there is no vertical alignment option.
- The page preview keeps its width (560 pt portrait, 800 pt landscape), so a 25% block is about 125 pt wide on screen.

## Tests
- Engine: `report_studio::design_tests::freeform_*` (old report loads and prints as before; drop beside / above / below and
  widths trading at the divider; deleting the first block of a line; side-by-side PDF placement and text wrapping in the
  column; a long table beside another block refused, alone and narrow it runs onto the next page, every row once).
- Screen: `src/ui/u4_tests.rs` (drag a block's grip onto another block's right edge, then its right edge to two thirds: drawn
  side by side, one undo step each, the PDF prints one row with the chart and the text, the layout saves and loads; Viewer mode
  refuses both drags).
- Stub proof: with the drop turned off in the designer, `u4_dragging_…` fails at "dropped beside the chart".
- Pictures: `U4_WRITE_SHOTS=1 cargo test --bin MicroParquet u4_write_shots` writes `docs/design/shots/u4/<edition>/`.
