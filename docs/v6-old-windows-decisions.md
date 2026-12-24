# v6 old windows (24 Dec 2026)

The owner's request: windows that still looked old follow the prototype before the first release, as far as the prototype draws them;
the insides of the rest go to the next release (`docs/roadmap.md`). The format number stays 21.

## Every window (the shared frame, `src/ui/theme_dialog.rs`)
- Opens in the centre of the area under the tab strip and stays centred when its height changes, as in the prototype. It can still be
  dragged by its title.
- The buttons stand at the right under a line from edge to edge. The main one is last, Cancel is to its left (prototype:
  `border-t flex justify-end gap-2`). In code the main button is still added first; the row runs from the right.
- The model set-up reads Close, other buttons, Back, Next.
- The resize mark in the corner is gone. A window that could be resized still can, by its edges.
- A long note stays at the left of its buttons; the old Pivot builder's footer keeps its hint on the left.

## Rebuilt
- **Select Excel Worksheet, Import Warnings, Paste Table** use the shared frame at the prototype's small size (540 px, 13 px title).
  Esc closes them. The prototype does not draw them.
- **Stack files:** a ticked list with each file's column count, and one line that says whether the columns agree. When they do not, it
  names the file and the columns it lacks. An unticked file is left out. Main button "Stack".
- **Batch:** source and target folder boxes, "Include sub-folders", and lists for what to convert, the compression and the column types.
  `run_folder_mirror_batch_ctx` takes `include_subfolders`; off, only the folder's own files are converted.
- **Parameters:** small size, label above its box.
- **Chart gallery ("All charts"):** the prototype's groups of small cards, six in a row. "Use it when" and "Avoid it when" are the
  card's hover tip. It always opens at the top.
- **What's new:** the prototype's panel at the right side, 460 px.
- **Reconcile two files:** two equal columns with the label above each box; nothing runs past the edge.
- **Pivot table (owner, 24 Dec):** the table starts 11 px inside its card, under the pivot's name. The prototype has it against the
  card's edge; the owner's choice wins.

## Kept beyond the prototype (owner's rule: useful extras stay)
- Stack: Add files, the Source_File column, column types, Clear list. Batch: a recipe run on every file, column types, the
  report after a run.
- Gallery: "Suggest a chart" and, in MicroParquet, the banking templates, both under the cards.

## Not matched
- **Parameters:** "USD/BDT FX Rate" and "Large Depositor Alert Threshold" are not added. Nothing in the app reads them, so they would be
  boxes that do nothing.
- **Gallery:** no cards for "Column", "Bullet" and "KPI card": Column and Bullet are types on the Visuals page, KPI
  cards have their own page, and one map card stands for the prototype's two (Divisions, Districts). The app's "HTML only" note replaces the prototype's "Not on dashboards yet", which is no longer true.
- The prototype's cards have an empty grey box; the app draws a small picture or icon of the chart in it.

## Tests
`src/ui/v6_ow_tests.rs`: the frame, the import windows, Stack, Reconcile, the pivot's inset. `tests/phase3/jobs.rs`: sub-folders left out.
