# v6 S4: Ctrl+K search: decisions

Session S4 of the Pivotry v6 build plan: "Ctrl+K search over every command, with a test that every command can be reached." Both
editions. Checked against `Pivotry-v6.html` (`openCommandPalette`, `renderCommandPaletteList`, `getCommandCatalog`). Pictures:
`pivotry/v6-shots/s4/` (prototype_Search*.png and app_microparquet_Search*.png).

## What changed
- **Every rail page has a search entry** with the prototype's words: Go to Home, Data, Model, Measures, Pivots, Visuals, KPIs, Dashboard,
  Report. Before, Home, Measures, Pivots and KPIs had none, and "Go to the Report view" really opened Visuals. `GoReport` is now
  `GoVisuals`; `GoReport` is the Report page. All nine run through `activate_panel6`, and `workspace::GO_COMMANDS` lists them in rail order.
- **Three more entries from the prototype's catalogue:** Import a table from a PDF (opens the PDF import), Auto-Explore this table (needs a
  table), What changed in v6 (the What's new window). SQL, Python, step editor, Add Column and the Analytics drawer were already commands
  (Toggle SQL, Calculated / Conditional column, Python code, Analytics pane).
- **Look** matches the prototype: a plain scrim over the window, a box 560 px wide (or the window less 32) with its top at 12 % of the
  window height, radius 9.4, header row (search icon, box, ESC key), 340 px list with rows 31.25 px tall: group word (10 px semibold,
  capitals, accent) then the name (12.5 px medium) and the hint on the right (11 px muted). Sizes are in the theme (`SEARCH_*`, each with
  the prototype's class in the comment). Measured in the prototype with a Tailwind 3 build (12.5 px root): box 560 x 380, header 38.1, row 31.25.
- **Removed:** the RECENT / TRY TYPING / ALL ACTIONS headings and the "try typing" phrases (`workspace::TRY_TYPING`); the prototype has none.
  The recently used commands still come first. The list is no longer cut at 40 rows when nothing is typed: it scrolls.
- **Tests** (`src/ui/v6_s4_tests.rs`): every command is listed and typing its own name finds it in the first three; every rail page has an
  entry that lands on it, named as the prototype names it; every command also has a place in the shell besides the search; the box size and
  place; row height; Enter, Esc. The Pivotry wording test now checks every command title and keywords instead of the removed phrases.

## Not matched (egui limits or choices)
- The group word has no letter spacing (prototype: 0.05 em, about 0.5 px a letter). egui has none, so the word is a little narrower.
- The prototype's right-hand hint ("Start & Import", ...) is written by hand for each entry. The app has no such text for ~100 commands, so the
  right side shows only the reason when a command cannot run now ("No project is open."). Nothing is invented.
- The prototype blurs nothing, the scrim is a plain tint (same here). The shadow is the light one in both themes (egui has one shadow).
- The group word is the app's workflow name (Data, Analyse, Share, Workspace...), not the prototype's ("Workspaces", "Data Studio IDEs").
- Search still also lists the columns of the open table ("Column: ..."), which the prototype's palette does not; it is kept because it is
  shipped and useful.
- Not searched yet: measures and fields by name (the prototype's tooltip says "commands, fields, measures"). Left for the Measures session (M2).
