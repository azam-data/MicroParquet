# v6 U3: text formatting in reports, KPI lines, chart space

Owner's report (23 Dec): report text needs bold, italic, underline, font, size and whatever else is needed; the note and the slash
commands should fold; a KPI card's explanation is cut; a bar chart is squeezed with empty space above and below. Where these differ
from the prototype, the owner's request wins.

## Report text

- **Where.** The format bar stands in the empty stretch of the top toolbar the owner circled. When the window is too narrow it
  takes its own row under the toolbar. Viewer mode does not show it.
- **What.** Font, size (points), bold, italic, underline, text colour, highlight, left / centre / right / justify, bullets,
  numbers, clear. It works on headings, text, callouts and both boxes of 2 Columns. The running footer and sign-off stay plain.
- **Scope.** Selected words change; with nothing selected, the whole block. Alignment and lists change the selected lines, or the
  line of the cursor. Ctrl+B, I and U with only a cursor set the next typed words. Each change of the bar is one undo step.
- **How it is saved.** The words stay plain text, so live `{{tokens}}` and the step language read as before. The formatting is a
  separate list of character ranges and line styles (`TextFormat`, `src/report_text.rs`) that moves along as text is typed.
- **Old marks.** `**bold**`, `_italic_` and `[link](url)` work as before. Bold, Italic or Clear on a block with such marks turns
  them into formatting first, so the buttons can also turn them off.
- **One layout for page and PDF.** `report_text::layout` places the words for the typing box, the page and the PDF, so lines
  break in the same place. For this the PDF's side margins became 13.6 mm, the width of the words on the page.
- **Mixed sizes** in one line stand on one baseline (egui alone centres each size).
- **Fonts.** Source Sans 3 (the app's own) and JetBrains Mono were there. Added, all SIL Open Font License, compiled in: Carlito
  (Calibri's widths), Liberation Sans (Arial), Liberation Serif (Times New Roman), Caladea (Cambria). The Office fonts themselves
  may not be shipped. The program grows by about 3 MB.
- **Format 18**: `format` and `format_right` on a report block. Files of earlier builds are refused, as the rule says until the
  first release.
- **Folding.** "Formatting text" (was "Text blocks are plain text", no longer true) and "Slash commands" start folded.

## Dashboard and KPIs

- The line under a KPI number goes on to further lines, on the Dashboard, the KPIs page and in the dashboard PDF. On a card too
  short for it the number shrinks from 24 to at least 18 px, so a card of the usual size shows two or three lines. What still does
  not fit is in the tip.
- A chart in the prototype's look fills its card. Before, its drawing area could only be 0.55 to 1.45 times the prototype's
  width and the rest stayed empty; now a narrow card makes it taller and a wide one wider. Bars grow with a taller chart.
- A report chart with more than 12 lying bars is taller, up to twice the usual height, on the page and in the PDF. A height set by
  hand still wins.
- One very large "Other" bar still dwarfs the rest: that is the data, so it is not changed.

## Not matched

- Italics are the upright letters slanted; no italic font files are bundled.
- Blocks standing side by side have a slightly different gap in the PDF, so a line there can break one word earlier or later.
- While a block is selected its live numbers show as `{{name}}`, so its lines can break differently until it is left.

## Tests

`src/report_text.rs` (in-file), `src/ui/v6_u3_tests.rs`. Pictures: `V6U3_WRITE_SHOTS=1`.
