# v6 D1: Data ribbon: decisions

Session D1 of the Pivotry v6 build plan: "Ribbon: Home, Rows & Columns, Transform, Add Column, Analyse (MicroParquet), View, Share.
All 26 step kinds reachable. Round menu (round, up, down, 0 to 6 places)." Both editions. Checked against `Pivotry-v6.html`
(`renderDataStudio`, `renderDataRibbonActions`, `renderAnalyseRibbon`, `popMenu`, `openRoundMenu`), measured in Chromium from a
Tailwind 3 build at 1229 x 820. Pictures: `pivotry/v6-shots/d1/` (prototype_Ribbon-*.png and app_microparquet_Ribbon-*.png).

## What changed
- **The Data page has the prototype's ribbon** in place of its old toolbar row (Open, Stack, Batch, Prepare ▾, Analyse ▾, Share ▾,
  Filter, Sort, ... Chart, SQL, Send to report). Tab row 30 px on the surface: Home, Rows & Columns, Transform, Add Column, Analyse
  (MicroParquet only), View, Share, 11.5 px, 7.8 px padding, the open tab semibold in the accent with a 2 px line; Filter Bar, Sources and
  Steps & Column at the right end. Action row 38 px on --bg-elevated with pv-btn-xs buttons (22.5 px, 11 px medium, 5 px corners),
  4.7 px apart, group lines 12.5 px. Sizes are `RIBBON_*` / `ROUND_*` in the theme with the prototype's class in each comment.
- **What each tab holds** is one plain list, `src/ribbon.rs` (wording from the prototype, the command each item runs); the drawing is
  `src/ui/v6/ribbon.rs`. The old shell toolbar row for Data is gone (`shell_panel_bar(Data)` is `None`). The Classic layout keeps its bar.
- **Menus** (Keep / remove rows, Export table, Export tabs, Macros, the Analyse groups) are drawn as the prototype's popMenu: a titled card
  4 px under the button, 230 px wide (Analyse 290, Macros 250, Export tabs 270), rows 26.6 px, closed by a click outside or Esc.
- **Round ▾** (Transform): the prototype's card (260 px): Round / Round up / Round down with their hint lines, Decimal places 0 to 6,
  Cancel and Apply. Apply adds one **Round step** (`TransformStep::RoundColumn`, saved as `RoundColumn`) to the selected column, through the
  one change path (undo and step log). The rule is in `src/round.rs`: half away from zero, up = away from zero, down = toward zero, the
  value read to 15 significant digits first (as Excel and the prototype: 2.675 → 2.68). Blanks stay blank; whole-number columns are left
  as they are; a text or date column is refused with a plain message. The Python export writes the same rule (`_mp_round`).
- **New commands** (also in Ctrl+K): Columns and types of the file (Home ▸ Columns & types…, the import dialog of the tab's file again),
  Text → number (the selected text column, a Set to Number step) and Round. Text → number and Round say plainly when no suitable
  column is selected ("Click the heading of a number column first…").
- **All 26 step kinds have a way in from the ribbon** (16 in Pivotry, which has no banking steps). `ribbon::step_kind_command` names the
  command for each saved step kind; a test fails when a kind has none: Columns (select, rename), Text → number, Filter (both kinds),
  Sort, Conditional, Calc column, Normalise names, Clean line breaks, Group By (pivot, and the old Group/Pivot kind), SQL Editor,
  Split date / Date Parts, Round, the ten banking steps under Analyse, and "turned off" in Steps & Column. (`Unavailable`, a step saved
  by the other edition, is made by no one.)
- Group By opens the pivot builder (it makes pivot steps). Merge (Join) opens the join of two tabs.
- **Pivotry** has no Analyse tab, so its data checks and variance tools (data-quality scorecard, MoM variance, top movers, report packs,
  saved tool runs) are in View ▸ "⚡ Quick Analytics ▾" with the Analytics panel. In MicroParquet Quick Analytics is the panel button and
  those tools are under Analyse, as in the prototype.
- Kept from the old toolbar though the prototype's View tab does not have them: **Chart panel** and **Send to report**, at the end of View,
  so nothing that worked is lost. In MicroParquet, Export table ▾ also lists "CL-1 workbook (Excel)".
- The step format is unchanged apart from the new kind, so the project version stays 6. An app from before D1 reads a Round step as
  "unavailable" and keeps it (it is never silently dropped).

## In the prototype, not in the app yet (drawn dimmed, a note on hover, they do nothing)
Refresh, Parameters, Append (Stack), every line of Keep / remove rows, Use first row as headers, Unpivot, Fill Down, Detect Types, Trim &
Clean, UPPERCASE, Check total…, Split Column, Column from Examples, Bin / Bucket, Index Column, Duplicate Column, Window / Rank, Python
Editor (comes with Phase 7), Advanced Step Editor (comes with E2), the Quality / Distribution / Formula Bar check boxes, Grid Zoom, the
Filter Bar and Sources buttons. None of these is in a later session of the plan except the two editors; the owner decides whether to add them.

## Not matched (egui limits or choices)
- The ▾ in "Round ▾", "Macros ▾"... is a little smaller than in the browser (the font has no ▾; egui's fallback glyph is smaller).
- Text widths differ by a fraction of a pixel per button from Chromium's, so a long row (Transform) ends about 8 px further right.
- The prototype has no disabled look; the app dims a button that cannot run now (no table, no suitable column) and says why on hover.
- The places box opens egui's list, not the system's drop-down. The popup has the light shadow in both themes (egui has one shadow).
- The app keeps its tab strip (one tab per table) under the ribbon; the prototype lists tables in a Sources pane (not built).
- A menu button shows the hover look while its menu is open (the prototype shows it only under the mouse).
