# v6 S1: the new shell — decisions

Session S1 of the Pivotry v6 build plan: top bar, rail with nine pages, status bar, and tab rename / close and settings through
the F2 change path. Both editions.

## Top bar
- Moved to its own file, `src/ui/v6/top_bar.rs`; the old shell top bar code in `src/ui/top_bar.rs` is deleted (the Classic
  bar stays until C1).
- Left to right, as the prototype: logo, app name, project name, Saved / Unsaved dot, Projects ▾, Save, Undo, Redo. Right: the
  search (Ctrl+K) beside Author / Viewer, the theme, the settings menu.
- **The owner's review (19 Dec):** the dot, Projects, Save, Undo and Redo follow the project name directly (before, the project
  name took all the spare room and pushed them right). The search stays beside Author / Viewer, as the plan says.
- **The bar is the window's title bar** (owner, 19 Dec). On Windows and Linux the system frame is off
  (`ViewportBuilder::with_decorations(false)`), and minimise, maximise / restore and close come after Settings, at the window's
  right edge (close turns red on hover, as Windows). Dragging the empty part of the bar moves the window; a double-click
  maximises or restores it. A 5 pt band along the window's edges resizes it (`ViewportCommand::BeginResize`), except when
  maximised. Close goes through the same path as the system's, so the unsaved-changes question still comes.
- **On a Mac** the system's traffic lights stay: the title bar is hidden and the content runs under it
  (`with_fullsize_content_view`, `with_titlebar_shown(false)`), and the bar leaves 70 pt at its left end for the lights. No own
  window buttons there.
- **Slimmer:** the bar is 30 pt high (about 125% of the Windows title bar in the owner's screenshot), its controls 22 pt, icons
  24 pt, text 14 pt. The search box is drawn to that height in the top bar (the old framed box was 32 pt tall).
- The Classic layout (MicroParquet, until C1) switches the system frame back on (`ViewportCommand::Decorations`), and on a Mac
  also leaves room for the traffic lights.
- The dot has three states: **Saved** (green), **Unsaved** (amber) for a project with changes, and **Not saved** (amber) for open
  tables that are not a project yet. Nothing is shown when nothing is open. The old "•" after the project name is gone.
- Projects ▾ is the R7 Project menu, unchanged. It is **removed from the Data, Visuals and Model toolbars**, so there is one
  place for it. The command coverage test now counts the top bar's commands (`workspace::shell_top_bar_commands`).
- Projects, Save, Undo and Redo show in Author mode only, as the prototype's `author-only`.
- When the window is narrow, the search narrows first (down to its icon), then the project name is cut and finally hidden. At
  800 × 560 every item still fits without overlap (tested on all nine pages).
- Undo / Redo act on **the page you are on**, the same as Ctrl+Z / Ctrl+Y: on Data the table's steps, elsewhere the pages'
  stack. The prototype's tooltip says "the last change on any page"; one undo order across pages needs both stacks merged, which
  is a bigger change than S1 and fits E2 (step log editor). The tooltip says "on this page". The Undo / Redo commands in Ctrl+K
  now use the same rule (before, they always went to the table's steps).
- The buttons are greyed out when there is nothing to undo or redo on the page.

## Rail
- Nine pages: Home; Prepare: Data, Model, Measures; Analyse: Pivots, Visuals, KPIs; Present: Dashboard, Report. The rail names
  are "Dashboard" and "Report" (not "… studio"), so step-log lines now name those pages the same way.
- **Pivots** (`src/ui/v6/pivots.rs`) and **KPIs** (`src/ui/v6/kpis.rs`) are new, small pages for now: Pivots lists the pivot
  tabs and has New pivot (the existing pivot builder); KPIs lists the dashboard's KPI cards and opens one on the Dashboard. The
  full pages are M3 and V3. Neither page computes a number.
- Viewer mode shows Dashboard, **KPIs** and Report (the plan's S3 line names KPIs; it was one line to do here).
- The prototype's "Ask AI" rail item is not added: the Assistant stays in the settings menu (F1), as before.

## Status bar
- "Scale: BDT Crore (÷ 10,000,000)" text is replaced by a **Units ▾ menu** ("Units: Crore ▾") beside the zoom, listing every
  unit. Picking one changes the unit and writes a log line. Below 900 px it is hidden with the zoom label, so a running job
  and the last message keep their room (Settings ▸ Units & numbers has the same choice). Like the old scale label, it shows
  only while a table is open. Control total and Δ vs source were already there and are unchanged.
- The short unit names are in `ui::v6::words::unit_short` (kept out of `models.rs`, which may not grow).

## Change path
- **Tab rename** goes through the change path as a table change: the tab's name is now part of the table's undo snapshot, so
  Ctrl+Z takes the old name back. An empty or unchanged name is no change.
- **Tab close** (cross, middle click, Ctrl+W) writes a log line ("Close tab 'Loans'") but is **not undoable**: putting a closed
  tab back means keeping its whole data in memory. New `Before::NoUndo` kind for such changes. Closing the project's tabs when a
  project closes is not logged (it is not an edit).
- **Settings**: units, decimal places, the summary row, the calendar and the toolbar buttons are logged, one line per changed
  setting, from the Settings dialog, the units menu and the commands (Ctrl+K). They are logged but not undoable (you pick the
  setting again). The theme, the zoom and reduced motion are how one person likes to look at the app, so they are not logged.

## Not done here
- Editable project name in the top bar (the prototype's text box): renaming a project file is Save As; left for S3 or later.
- Whole-app zoom − / + buttons in the status bar: the zoom menu (click on "100%") already does this.

## Tests
- `src/ui/v6_s1_tests.rs` (10 tests). Stub proofs: the rename undo test fails when the snapshot does not restore the name; the
  units test fails when commands do not log settings. Both stubs restored.
- Updated: `r6_tests` (top bar items; the Projects-menu test now checks it is in the top bar and not in toolbars), `ob3a_shell`
  (nine pages, Viewer pages), `f2_tests` (page name "Dashboard").
- After the bar became 30 pt: the PDF-marking tests (`r16b`, `r16c`) placed the pointer from the text's rectangle bottom, which
  is the descent below the baseline and depends on the zoom; they now use the baseline (80% down, as the page drawing does).
  The dialog-area test takes the shorter of the two top bars.
