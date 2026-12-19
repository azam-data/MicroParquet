# v6 M1: the Model page (decisions)

Session M1 of the v6 build plan: "Model page: links, key check with unmatched total, calendar set-up (D/M/Y)". Matched to the
prototype's `renderModelWorkspace`, `drawModelConnectors` and `openRelationshipDialog` (Pivotry-v6.html), measured with
`getBoundingClientRect` on a Tailwind 3 build of the file at 1536 × 864 (1 rem = 12.5 px).

## What was built
- `src/ui/v6/model.rs`: the page. A 40 px header ("Star-Schema Data Model", the hint, "+ New Connection", "Auto-Layout"); a
  dot-grid canvas (1 px dots every 18 px) with one 224 px card per open table and a curved connector per link; a 295 px inspector
  with Active Links, the Key Uniqueness Check, Calendar & As-Of Date and Set-up steps. Every size, colour and font is a theme
  constant named after the prototype class (`MODEL_*`, `LINK_DLG_*`, `XS_BTN_*`, `BTN_*` in `src/ui/theme.rs`); wording is in
  `ui::v6::words::model`.
- `src/ui/v6/model_link.rs`: the relationship dialog (New / Edit Relationship): from table and column (the lookup, "1"), to
  table and column (the data table, "*"), cardinality, cross-filter, the key validation strip, Delete / Cancel / Save Connection.
- Engine (`src/model.rs`): `KeyCheck::unmatched_total`, `unmatched_text`, `lookup_unique`, `lookup_distinct`, and
  `card_type_word` (Text, Date, Int64, Decimal, Boolean). The page only reads the key check the app already runs in the
  background; the sum of the unmatched keys is the engine's.
- One change path: adding, editing or removing a link (on the page and in the old Links set-up step), the as-of date and the
  fiscal year start are undoable steps with a step-log line ("Edit link …", "Remove link …", "Set the as-of date to 31/12/2026",
  "Set the fiscal year start to July"). `Shell6UndoSnapshot` carries the model's links, as-of date and calendar settings.
- Deleted: `src/ui/model_page.rs` (the old Model view), the diagram layout in `workspace.rs` (`layout_diagram` and its types and
  tests), the old Model toolbar row (Set up the model / Links / Key check / Calendar / As-of date / Measures: every one is on the
  page now, `workspace::MODEL_PAGE_COMMANDS`), the Model view's empty-screen hint, the `DIAGRAM_*` theme constants.

## Choices the plan did not cover
- **Cards are placed by Auto-Layout and dragged by their head; places are not saved in the project.** Saving them would change
  the file format (v6 → v7) and regenerate every fixture for a layout preference. A new card gets the place Auto-Layout gives it;
  Auto-Layout puts every card back. If you want the places kept, that is a small format change in a later session.
- **Auto-Layout follows the prototype's numbers** (lookups at x 52 and 675 from y 65, the fact table at 350/185, the calendar above
  it at y 18). More tables of a kind stack down with a 24 px gap; tables with no link go in a fourth column at x 998. The app's
  Calendar has 16 columns (the prototype's has 5), so its card is taller and the fact table starts 15 px under it, as in the
  prototype.
- **Card kinds**: Date = the model calendar; Lookup = a table some link looks up; Fact = a table some link (or date link) reads
  from; Table = a table no link uses yet (the prototype has no such card: the badge says TABLE).
- **One "Unmatched keys in …" line per link**, not one per fact table: adding the sums of two links would count a row twice when it
  misses in both lookups. When a fact table has more than one link the line names the lookup in brackets. The sum is of the value
  column picked in the key check ("Open key check…"); with no column picked the line shows the count and says on hover where to
  pick one: no number is made up.
- **Cardinality and Cross-Filter Direction are shown with their one value** ("One-to-Many (1:*)", "Single"), with a hover note.
  The engine only makes many-to-one links that filter from the lookup to the data, and the v5 review advised against two-way
  filtering. The prototype's other options (One-to-One, Many-to-One, Both) are not offered.
- **Key Validation strip**: shows "Unique ✓ (8/8)" or "Duplicate Warning ⚠ (n/m)" from the link's last background key check while
  the dialog still shows the saved link. For a new link, or after changing a table or column, it says "Checked when you save":
  the check runs on the full table in the background after Save, never on the rows on screen.
- **A link matched on more than one column** keeps its other pairs; the dialog edits the first pair and lists the others under the
  strip ("Also matched on …"). Changing a table drops them. The old Links set-up step still edits all pairs.
- **The as-of box** shows the date in force as D/M/Y. Typing a date (24/11/2026, 2026-11-24 or 24 Nov 2026) and Enter fixes it;
  an empty box and Enter follows the latest data again. A wrong date is refused in words under the box. Without a model calendar
  the box and the Fiscal Year Start are greyed and say "Calendar set-up…" first.
- **Fiscal Year Start** offers the prototype's four months (January, April, July, October), plus the project's own month when it
  is another one, so a March start is never shown wrongly.
- **Set-up steps** show ✓ when done, ⚠ for a problem, "To do" or "Optional" otherwise (the prototype only ever shows ✓). Each line
  opens its step of the set-up; the note says what is done on hover.
- **Date links** (the calendar's) are listed in Active Links and drawn as connectors; clicking one opens Calendar set-up, where date
  links are made.
- **Budget / target tables** (plan links) are not drawn on the page (the prototype has none); they stay in the Links set-up step.
- **No project**: the page still draws the open tables; New Connection, the steps and set-up buttons open the "needs a project"
  dialog, as the set-up always did.
- The calendar and as-of edits made inside the old set-up dialogs (Calendar and As-of date steps) are not yet undoable; the page's
  own as-of box and fiscal year are.

## What egui cannot match (told to the owner)
- **The key icon**: the prototype uses the 🔑 emoji (in colour); the app draws Phosphor's key icon in the row's text colour.
- **"＋" (full-width plus)**: Source Sans 3 has no glyph for it, so "+ New Connection" and "+ Add" use the normal plus sign.
- **Native `select` boxes**: drawn as a box with a caret; the list that opens is egui's pop-up, not the operating system's.
- **The scrim has no blur** (as everywhere in v6); the shadows are egui's (one offset and blur, no spread).
- **Grab cursor while dragging**: egui shows Grab / Grabbing; the prototype's `cursor-grab active:cursor-grabbing` is the same
  idea.
- The pictures from the test rasteriser show a faint diagonal seam across the scrim and soft edges on large shadows; these come
  from the picture tool, not the app.

## Tests
`src/ui/v6_m1_tests.rs`: card heights (244.9 / 151.8 px) and Auto-Layout places against the prototype; the connector curve against
the prototype's SVG path; the unmatched total from the engine (and no sum without a value column); the page's header, canvas and
inspector at 125% (1229 × 820) and 800 × 560; the key check lines after the background check (B99 unmatched, sum 1,875,000.00);
editing a link from its connector, Save, Undo and Redo with the step log; New Connection refusing one table twice, Esc, Delete
and Undo; the as-of date typed D/M/Y, a wrong date refused, Undo; the fiscal year start and Undo; dragging a card and Auto-Layout;
each set-up step opening its step. `M1_WRITE_SHOTS=1 cargo test --bin MicroParquet m1_write` writes the pictures.
