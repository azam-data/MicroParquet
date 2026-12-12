# U5: Report block height (decisions)

Scope: the owner's request of 12 Dec 2026. U4 gave Report studio blocks a width and lines of blocks; the owner also needs a
height. Both editions (the Report studio is shared).

## Model
- A block has a height in mm of the printed page (`DesignBlock.height_mm`): 0 is Auto (as tall as its content, and what every
  report saved before has), else 20 to what a page holds (A4 portrait about 255 mm), in steps of 5. Chosen over percent of the
  page: a PDF page is paper, and mm is what a person measures.
- The height is the room the block takes, the 4 mm under it included.
  - Chart (and the extended chart forms): drawn to the height (less the 4 mm).
  - Text, KPI strip, table, heading: take at least that room. Their content is never cut: a long text in a short block takes the
    room its words need, and a table still runs onto the next page when it is alone on its line.
- "Same height as the line" (`DesignBlock.same_height`, offered when the block shares a line): the block takes the height of
  the tallest block on its line. A chart grows to it; other blocks only reserve the room (nothing is drawn around them).
  Chosen over a per-line setting because a line has no object of its own in the report (lines come from `beside` and widths).
- A height taller than a page can hold is refused when the PDF is made, naming the block: "... is set to 250 mm tall, but a page
  has room for ... mm. Make it shorter (or set its height to Auto)." The designer never offers more than a page holds.
- Saved in the project as two new fields of each block (`serde(default)`). The paper document's `RowCell` gets `height_mm` and
  `same_height` with `serde(default)` too. A full-width block with Auto height still prints as the plain block it was; with a
  height it prints as a one-block row (the way a narrow block does).

## Designer
- Drag a block's bottom edge (a grab strip like the right edge's, with a short bar and a tip "N mm tall"). The height snaps to
  5 mm. Every drag is one undo step (the existing report undo snapshot).
- The selected block shows a Height list (Auto, 40, 60, 80, 100, 120, 150, 200 mm) beside the Width list, and, when it shares a
  line, a "Same height as the line" tick box.
- The page preview draws the block at its height (the preview's scale is the page's content width in points over its width in
  mm). A selected chart block shows its "Shows:" picker above the chart, so it looks that much taller while selected.
- Viewer mode draws the heights but offers no edge, list or tick box.

## Not done
- Vertical alignment inside a block taller than its content (the content stays at the top).
- A height for a block that is on a page by itself and taller than the content of a page's remaining room is moved to the next
  page whole (as a chart is), not split.

## Tests
- Engine: `report_studio::design_tests::height_*` (old report and old saved row load; snapping and limits; a fixed chart alone
  and beside another block; text takes at least its height and loses no word; too tall refused; same height grows a chart to the
  tallest block of its line).
- Screen: `src/ui/u4_tests.rs` `u5_*` (drag the bottom edge up to the 20 mm floor and down; one undo step each; the PDF row and
  chart heights; saves and loads; Viewer mode refuses; same height pads the shorter block).
- Stub proof: with the bottom edge's `BlockOp::Height` removed, `u5_dragging_…` fails at "20 mm floor" (height stays 0).
- Pictures: `U5_WRITE_SHOTS=1 cargo test --bin MicroParquet u5_write_shots` writes `docs/design/shots/u5/<edition>/` (light and
  dark; only the light one is opened).
