# v6 RS: restyle of the shared controls and the old windows

Prototype: `/mnt/project-files/pivotry/ui-v6/Pivotry-v6.html`. Sizes are in `src/ui/theme_controls.rs` (each with the
prototype's name), the dialog frame in `src/ui/theme_dialog.rs` (moved out of `theme.rs`, which had reached its 2,500-line cap).

## What was chosen

- **One set of controls for every window.** `src/ui/kit/controls.rs` draws the prototype's tick box (14 px, radius 3,
  1.5 px border, accent fill and white tick), radio (14 px ring, 7 px dot) and select chevron (8 x 4 px "v"). Every
  `ui.checkbox`, `ui.radio`, `ui.radio_value` and `egui::ComboBox` in `src/ui` now goes through it (59 files), so all old
  windows changed together. The searchable column lists (`colpick.rs`) draw the same chevron instead of egui's filled
  triangle. Old code replaced: the triangle and its two size constants are deleted.
- **Buttons and boxes** (`.pv-btn`, inputs, selects): white fill, 1 px border, radius 6; hover fills `bg-hover` with
  `border-strong`; a box with focus gets the accent border. Small buttons use `.pv-btn-xs` (`theme::xs_button`).
- **Dialog frame** (`#semi-dialog`): radius 9.375, the prototype's shadow, a dimmed backdrop (`rgba(15,23,42,.36)`, dark
  `.56`), the title on the left at 14 px semibold with an optional 11 px muted subtitle, a ghost ✕, and a 1 px rule
  under the header. Section cards are `rounded-xl` with the 10.5 px uppercase caption (`theme::caption`).
- **Real Bold.** JetBrains Mono Bold (v2.304, OFL) is bundled for big numbers (KPI values on the KPIs, Dashboard,
  Measures and Report pages). Source Sans 3 Bold was already bundled. Charts gain a Bold face (donut total, waterfall
  "Total" label).
- **"Columns and types"** follows the prototype: title and subtitle (file · rows read · nothing is loaded until you
  open it), header buttons in its order (Pop out, Convert to Parquet, Cancel, then Lock schema & open as the primary at
  the right), Reading options (8/12) and Template & privacy (4/12) side by side at equal height, the columns list in a
  bordered box with caption headings, 11.5 px text, compact selects, a rule between rows, Reverse sign only on number
  columns, Parse failures right-aligned (0 muted), mono samples, and the prototype's footnote. Every control it had
  is kept (encoding, title lines, masking key export/import, apply-template-next-time, Preview card).
- **Column side panel**: its selects use the compact list size. Its extras (Filter this column, Number format and
  decimals, Column type, Summary row) are kept, as the owner asked.
- **Dashboard cards made from old chart tabs** now draw with the prototype's chart look (Style Preset default) wherever
  the visual drawer can draw them (the dashboard, the report HTML, exports); charts with series, facets, forecast or a
  picture keep the old drawing. Bars may now be up to the prototype's 48 px (the test's 24 px cap applies to the old
  drawing only).
- **Dashboard pivot card scroll.** The mouse wheel did scroll the card (tested in Author and Viewer mode), but egui only
  showed the scroll bar on hover, so a card cut off at its bottom looked stuck. Its scroll bars now stay visible (thin,
  35 % strength until pointed at).
- **CL Provision dialog**: two label-and-box pairs per row ran past the dialog's right edge; now one per row.

## What egui can't match (told to the owner)

- Button text is 12 px regular; the prototype's is 11.5 px medium. egui takes button text from the Body style, and
  Source Sans 3 has no Medium face bundled.
- Text boxes with focus get the accent border but not the prototype's 2 px soft ring around it.
- Dialog footers keep their buttons on the left (primary first); the prototype puts them on the right with the
  primary last. Changing it moves every old dialog's buttons and their tests; left for the missing-tools session.
- Select lists open egui's own popup, not the browser's native list.
- The backdrop is a tint; there is no blur behind dialogs.
- PDF charts draw Bold as SemiBold (the PDF font set has no Bold).
- Old dialog titles keep their icon and wording ("Add Mathematical Calculated Column"); only the frame changed.

## Left for the next PR

- Rate columns whose name doesn't say rate (e.g. Cost_Of_Funds) still show as money. The schema window's "Treat as"
  (Rate %) changes how such a column is totalled but not how it is displayed: number display still reads the name only
  (`models::classify_column_auto_format`). Making display honour "Treat as" everywhere (grid, pivots, charts, exports,
  status bar) fixes it once the owner marks the column; it is a separate engine change.
