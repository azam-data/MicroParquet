# Sources and next month: decisions

The page the owner asked for on 21 Dec: after a month's model and reports are done, list every outside file the project
uses with its current place, let the person type next month's place and file name, then work everything out again and
confirm.

## What was built
- **Engine** `src/next_month.rs`: `rows` (every data file of the saved project, deduplicated, with the tables that read
  it, plus dashboard pictures and the report logo that were read from a file), `replace_in_all` ("Nov-2026" to
  "Dec-2026" in every path), `check` (there, same kind of file, every column the project uses is there; a picture
  reads), `plan` (all checks pass and at least one file changes, else one plain reason per file) and `worked_out_again`.
- **One way to open**: "Update all" hands the project and the new places (`relinks`) to the same opener a project uses
  when it opens (`project_open_or_ask`), so every table, pivot, chart, measure, KPI card, dashboard and report is built
  again from the new files, in dependency order. Nothing is recalculated by the page itself.
- **One check**: the column check of opening a project is now `project::read_check`, used by both the opener and the
  page; `project::file_uses` lists a tab's files with how they are read.
- **Screen** `src/ui/v6/sources.rs` (sizes `src/ui/theme_sources.rs`): Projects ▸ Sources and next month… (also in
  Ctrl+K). The confirmation shows the files changed, what was worked out again, tables that did not open (with the
  reason) and each table's rows and control total before and now, from the engine's tab totals.

## Choices
- **The page reads the saved project file.** With unsaved changes it asks for a save first (Save project button), so the
  month that was done is kept exactly as it was before anything moves.
- **Nothing is saved by the update.** The project is marked unsaved; the confirmation offers Save as… (keeps last month's
  file as it was) and Save project.
- **Pictures** are read again from next month's file only when their place changes; the file kept with the picture is
  the place as typed.
- **A file of the other kind** (CSV for a Parquet, or the reverse) is refused, not converted.
- **"Change folder…"** keeps each file's next-month name and moves it to the folder picked.
- **Format** stays 15: nothing new is saved in the project.
- Undo history is cleared by the update, as it is when any project opens.

## Not matched to the prototype
- The v6 prototype has **no Sources / next month page**. It is built as a dialog in the style of the app's other dialogs
  (the Python packages dialog), 900 px wide for full paths, and opened from the Projects menu. The left rail was not given
  a new page, because the rail must match the prototype.
- The prototype's Projects menu has no "Sources and next month…" line; it was added after Close project.
- No emoji in the title (Phosphor folder and check icons, as the other project dialogs).

## Left for later
- Plan and budget tables, calendars and SQL/Python steps read other tables by name, so they need no row; a Python script
  that opens a file by its own path is not seen (it would need the script read).
- No date-pattern helper beyond "Change in every path" (for example, guessing next month from a date in the name).
