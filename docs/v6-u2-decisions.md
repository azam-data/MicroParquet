# v6 U2: pivot and chart side panels

Owner's report (23 Dec): a two-column pivot fills the whole canvas; a new pivot or chart starts with fields nobody chose, and
the last field cannot be deleted; the field lists have no search; fields cannot be dragged to R, C, F, V; the colour list in
Format should fold like More options. Where these differ from the prototype, the owner's request wins.

## What was chosen

- **Blank start.** "+ New Pivot" makes a pivot with no fields and "+ New Visual" a column chart with none. The canvas says so
  and how to add one. `starter_fields` and the old default of `new_visual` are deleted.
- **Every field can go.** The rule "at least one label and one value" is gone from the pivot engine and from the step editor.
  A pivot with labels only lists them (no Grand total row, there is nothing to total); with values only it is one total row;
  with nothing it is one empty "All rows" line, which the page replaces with the blank message.
- **No format change (still 17).** Blank is `PivotSpec` with empty lists, and a `ChartSpec` with no category or value.
  `PivotSpec::is_blank` and `charts::visual::missing` are the one place each that says so.
- **An unfinished chart is not an error.** Its result is an empty table; the canvas names the axis it waits for. Sending,
  exporting and popping it out are dimmed with a reason, and the chart book and "export all tabs" skip it. Copy JSON stays.
  A combo chart with no left value gets no default rate line.
- **Dashboards and reports** say "'Pivot 1' is a blank pivot. Add its fields on the Pivots page." (the same for a chart) on a
  card whose fields were taken out later.
- **Search** (`src/ui/v6/field_list.rs`, shared by both pages): any part of the name, any case. A table's name keeps all its
  fields. On Pivots it looks in the table, its date parts, linked tables and measures, and opens folded groups. The prototype
  has no field search, so it looks like the search on the Measures page.
- **Drag and drop.** Fields, date parts and measures drag to any well; pivot chips also move between wells and change order in
  their own. The well under the pointer gets the prototype's accent border. A drop does what the letter button does, so a rate
  is still a balance-weighted average. A drop outside a well changes nothing; one a well can't take says why. A drag starts
  only once the pointer has moved, so the letter buttons still take a plain click.
- **Column widths.** A pivot's columns fit their heading and contents and are never stretched; the frame ends with the last
  column. More columns than fit still scroll. Plain tables on the Data page still fill the width. Compact already fitted.
- **The value chip was wrong**: it always showed the plain aggregation, "Balance (Sum)", while the numbers and heading were the
  closing balance. It now reads "Balance (Closing balance)" (`PivotValue::chip`). The numbers were right and are unchanged.
- **Series / Bar Colors** folds with the same ▸ / ▾ as More options and starts folded. Reset All stays on the heading.

## Not matched to the prototype

- While dragging, the browser shows a faded copy of the whole line; the app shows a small tag with the field's name.
- By the owner's request: blank start, the search box, the folded colour list.

## Checks

`src/ui/v6_u2_tests.rs` presses, types and drags on the real pages. Pictures: `V6U2_WRITE_SHOTS=1`.

Proved by breaking them once: the two-column width test (fails when the columns are stretched again) and the R C F V buttons test
(`q2_options_order_and_filters_are_in_the_side_panel`, which caught a drag starting on a plain press).
