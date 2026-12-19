# v6 manual checks

What the owner checks by hand in the real app (Windows laptop, 125% scaling), one block per session. Tick each line when it
is checked. Pictures for each session are in the project folder: `pivotry/v6-shots/<session>/` (prototype_*.png are the
prototype, the edition folders are the app; light pictures are checked by Claude, dark ones by the owner).

## F1: one file format (PR 78, merged)
- [ ] A project saved before v6 is refused with "This file was made by an older version of … and can't be opened."
- [ ] A new project saves and opens again with every tab, step and dashboard page.
- [ ] A saved macro (recipe) loads; an old macro file is refused with the same plain message.

## F2: one change path and the step log (PR 79, merged)
- [ ] Ctrl+Z and Ctrl+Y undo and redo a step on Data, a measure on Measures and a dashboard edit on Dashboard.
- [ ] Save, close and reopen a project: undoing still works from where it was, and the step log is kept.

## F3: number units (PR 80, merged)
- [ ] Units Thousand / Lakh / Million / Crore / Billion each show sensible labels on a table, a chart axis and a KPI card.
- [ ] Small values in Crore show enough decimals to tell them apart (no row of "0.00 Cr" for different numbers).

## S1: the new shell (PR 81)
Title bar (Windows):
- [ ] The app opens with no Windows title bar; the top bar is the title bar (about 30 px high).
- [ ] Drag the empty part of the bar to move the window; double-click it to maximise and restore.
- [ ] Minimise, maximise / restore and close work; close still asks about unsaved changes.
- [ ] Maximise covers the screen but not the taskbar; Windows snap (drag to an edge, Win+arrows) works.
- [ ] The window resizes from all four edges and corners when not maximised.
- [ ] On a Mac (if available): the traffic lights sit on the bar's left without covering the logo.

Top bar against the prototype (`pivotry/v6-shots/s1/prototype_2_Data.png`):
- [ ] P logo tile, "Pivotry / name": clicking the logo goes to Home.
- [ ] The name box: click it, type a new name, press Enter: the project and its file are renamed (Esc keeps the old name;
      a name already used in the folder is refused with a message).
- [ ] Saved / Unsaved / Not saved dot changes as you edit and save.
- [ ] Projects ▾ menu (new, open, recent, save) and Save work; Undo / Redo act on the page you are on.
- [ ] Round search box opens the search (Ctrl+K too); Author / Viewer switch; light / dark switch; gear opens settings.
- [ ] Viewer mode hides Projects, Save, Undo and Redo and shows only KPIs, Dashboard and Report in the rail.
- [ ] A narrow window: the search shrinks to its glass, then the name box, then "Pivotry" goes; nothing overlaps.

Rail:
- [ ] 48 px folded, 172 px open (the Navigation toggle on top); hover tips show when folded.
- [ ] The open page has the soft accent fill and a 3 px bar at the rail's left edge.
- [ ] PREPARE / ANALYSE / PRESENT headings when open; Ask AI at the bottom opens the assistant.
- [ ] The Pivots page lists the pivots and "New pivot" builds one; the KPIs page lists the dashboard's KPI cards.

Status bar:
- [ ] "N rows · M cols", Control [column]: value, and the Δ pill (teal ✓ when it matches, amber ⚠ when the total moved, grey
      with filters).
- [ ] "Units: Crore ▾" changes the unit of every money value and the change appears in the step log.
- [ ] "− App 105% +" zooms the whole app; clicking the label opens the zoom menu.
- [ ] "● Messages (n)" opens the last messages.

Logged changes:
- [ ] Rename a tab (double-click its name): Ctrl+Z gives the old name back.
- [ ] Close a tab, change units, decimals or the calendar in Settings: each appears in the step log.

Colours (dark checked by the owner):
- [ ] Light and dark match the prototype's slate colours and the teal (Pivotry) or blue / amber (MicroParquet) accent.
- [ ] MicroParquet: the Classic layout (Settings ▸ Switch to Classic layout) still works and keeps its own title bar.

## S2: the new Home page (PR in progress)
Compare with `pivotry/v6-shots/s2/prototype_Home.png` (prototype) and `app_microparquet_Home*.png` (app); dark ones are yours.
- [ ] Home opens first (and by the logo): head, "Bring data in" pills, Auto-Explore row, recent cards, quick-jump card look like the prototype.
- [ ] New Project starts an empty project; Open Project opens the file picker; both ask about unsaved changes first.
- [ ] Each pill works: CSV / Parquet, Excel, JSON, HTML table, PDF publication, Paste clipboard, Append folder.
- [ ] Stack / merge files, Batch folder converter and CSV → Parquet (direct) open their dialogs from Home.
- [ ] Recent projects: save two projects; both show as cards with size, folder and "just now"; a click opens the project; the open one says "Open" / "Active now".
- [ ] Move or delete a recent project's file: its card says "Missing" and does not open.
- [ ] Open a table: the quick-jump card shows open tables, rows, control total and the Δ vs source pill; Open Pivots / Visuals / Dashboard go there.
- [ ] Auto-Explore is greyed with no table; with a table it builds the dashboard.
- [ ] "Try sample projects" opens three sample cards; a click loads that sample table.
- [ ] "What's new in this version" opens the window; Esc or the cross closes it.
- [ ] Window at 125% scaling and also narrow (about 800 px wide): nothing is cut off or overlapping; cards drop to 2 or 1 across.
- [ ] Known gaps (see docs/v6-s2-decisions.md): no "Import Power BI / JSON Blueprint" button yet; Phosphor icons instead of emoji.

