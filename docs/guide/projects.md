# Projects (.mpbi, .pvbi)

## 1. What it does

Saves a working session: the tabs in their order, how each was built (file, steps, join, pivot, banking tool, chart), their formats, summary rows, control column and chart choices, and the tab you were on. Opening the project later rebuilds the tabs from the files. A project holds **no row data**; it holds the recipe, plus what you typed into steps (filter values, SQL text, labels).

## 2. When to use it

- The month-end pack: open last month's project, point it at this month's files, and every pivot, gap ladder and chart is rebuilt.
- Stopping on Friday and carrying on on Monday with the same tabs.
- Handing the method (not the data) to a colleague.

## 3. How to use it

1. Open your files and build the tabs.
2. Projects ▸ "Save project as…" and choose a name. The default folder is `portable_data/projects/`. The file is written whole or not at all. The status bar shows "Hashing Loans.csv 40%" while the app fingerprints the files; the window stays usable.
3. A tab that cannot be rebuilt (for example a SQL result tab) is listed in the dialog and left out, with the reason ("SQL result tab: save its query as a step first").
4. Later: Projects ▸ "Open project…" (or "Open recent project", the last 8). The **Sources** dialog comes first, one row per file with its saved path and a status: **Found** (same size and date), **Changed** (the file is there but its size or date differs; both dates are shown) or **Missing**.
5. "Browse…" relinks one file; "Look in folder…" relinks every missing file by its file name. Relinking to a different file is the monthly workflow. The file's columns are checked against the saved names: an extra column is fine; a missing one refuses that file and lists the columns.
6. Click "Open". The tabs rebuild on the worker ("Opening 4 of 9: Gap ladder"). A tab that fails opens as a placeholder showing the reason; the others open and your recipe is kept, so saving again does not lose it.
7. Projects ▸ "Save project" (or the Save button) saves again. The window title reads "MicroParquet v1.8.0 — Month-end — Loans.csv" and a "•" marks unsaved changes. Closing, opening another project or "New project" with unsaved changes asks Save / Don't save / Cancel.
8. **A viewer copy for a reader.** Projects ▸ "Save a viewer copy of the project…" saves a second file, "Month-end (viewer copy)", beside the project. Unsaved changes are saved first. The copy opens in Viewer mode: only Dashboard, KPIs, Report and Slides, read-only. It holds no data, so the reader also needs the data files, and can switch to Author mode. To send only the figures, export to PDF, PowerPoint or HTML. In Viewer mode the same entry is under Share ▾.
9. **A protected viewer file for a manager.** Projects ▸ "Save a protected viewer file…" makes one locked file with the dashboard pages you tick. It holds only the totals those pages need, so the reader needs no data files. The reader can go down and up your levels (Division, Branch, Product) and use the filters and slicers you leave ticked (a range of amounts stays as you set it), but can't switch to Author mode.
   - Choose the pages, the filters and whether the reader may export. Type a password of at least 8 characters, twice.
   - "Check contents and size" makes the contents first. It shows the size, warns when names of customers or accounts would be in the file, and lists what the reader can't do. Then "Save file…".
   - To open one: Projects ▸ "Open project…", pick the `.mpview` or `.pvview` file and type the password. "Close file" leaves it.
   - **A forgotten password can't be recovered.** Send it separately from the file.
   - **What the lock does not do:** anyone with the password sees every figure in the file and can photograph or retype it, even with exports off.
   - Report and Slides are not in the file. Export those to PDF or PowerPoint.
10. **The whole project with its data, for a colleague.** Projects ▸ "Save project with its data…" makes one locked file with the project and every data file it reads. Your colleague opens it with the password, without your files, in Author mode, and can keep working. Your own project stays as it is, small and without data.
   - Type a password of at least 8 characters, twice, look at the files that go in and their size, then "Save file…". The ? at the top explains what the file holds. The status bar shows how far it is.
   - To open one: Projects ▸ "Open project…", pick the `.mpfull` or `.pvfull` file and type the password. "Save" puts the changes and the data back into the same file, under the same password. "Save project as…" makes a new one, with a password of its own.
   - Every row and column of the files goes in, also what your steps and filters leave out. **Columns you masked are inside unmasked**; the window warns.
   - While it is open, its data is unpacked in the app's temporary folder, so the disk needs room for it. It is deleted when the project closes.
   - **A forgotten password can't be recovered**, and whoever has it can see and copy everything.
   - Refresh all also fetches its tables from the web. Save the project to keep what was fetched.
11. **After a crash or a power cut.** While your work is not saved, the app keeps a recovery copy of it, about once a minute. If the app stops, the next start offers that copy: "Open it", "Delete it" or "Ask me next time". It opens as a new project that is not saved yet; your own project file stays as you last saved it.
   - It holds your steps and pages, not the data, so the data files must still be there.
   - Tables that are in no file of yours (an Excel sheet, a pasted table, a query result) are not in it. The window names them.
   - A project saved with its data has no recovery copy, because the copy would be without the password. Save such a project often.

![The Sources dialog before a project opens](img/sources-dialog.png)
![The same, dark](img/sources-dialog-dark.png)

## 4. Example

After opening, one line says what happened. With nine tabs and a file that lost a column:

| Tabs that opened | Tabs that failed | The line you read afterwards |
| --- | --- | --- |
| 9 | none | 9 tabs opened. |
| 8 | Gap ladder | 8 tabs opened, 1 failed: Gap ladder — the file has no 'MATDAT' column |

Test: `w8_the_project_line_is_the_one_the_app_writes`

A project of six kinds of tab (a file, a file with steps, a join, a pivot, a gap ladder and a chart) opens to tabs whose rows are identical to the originals, in the same order, with the same formats and chart choices. After the file's own hash is checked, a changed file says so: "Loans.csv changed since the project was saved (saved 31 Oct, file 30 Nov)".

## 5. What it refuses and why

- A project saved by a newer version is refused: "Update the app".
- A file with a missing column: refused, with the list of columns, and the tabs built on it do not open. Nothing is guessed.
- A second Save while one is running: "The project is being saved. Wait for it to finish."
- **Privacy.** Treat a project file like a macro file: it can contain filter values and SQL. Keep it out of folders the data itself may not go to.

## 6. Python export

None. A project is not a script; use "Copy as Python" on a tab, or a macro, for that.

## 7. Saved in

- The project file (JSON), `.mpbi` from MicroParquet and `.pvbi` from Pivotry, written where you choose, with a path relative to the project so a project and its files can be moved together.
- **Files with the older endings.** `.mpproj` and `.pvproj` open too, in both apps. Save keeps the file and its ending; "Save project as…" and a viewer copy use the new one.
- **Older files keep opening.** A project, macro or recipe saved by this release opens in every later version with nothing lost. A file from a newer version is refused: update the app. Files from earlier test builds are not opened.
- **The model.** A project that has links, a calendar, column tags, an as-of date or measures keeps them in its `model` section. Open one on this month's files as usual: the open line also says which links are broken ("9 tabs opened; link 'Accounts → Branch master' is broken: 3 duplicate keys"), and the status bar shows "Model: 4 links · 1 broken". Relinking a lookup file to one with a duplicate key makes its link Broken. See [Links between tabs](model-links.md), [Key check](key-check.md) and [A monthly model, start to finish](monthly-model.md).
- `settings.json`: the last 8 projects.
- Headless: `MicroParquet --project <file> --export-dir <folder>` opens the project (no relinking: a missing or short file stops the run, naming it) and writes every tab as Parquet. If any tab fails, nothing is written.

## 8. Related tools

[Sources and next month](sources-and-next-month.md) · [Links between tabs](model-links.md) · [Key check](key-check.md) · [A monthly model, start to finish](monthly-model.md) · [Saved tool runs](saved-tool-runs.md) · [Report packs](report-packs.md) · [Chart](chart.md) · [Batch](batch.md) · [Join](join.md) · [Pivot table](pivot.md)

Phase 10: a project also holds the dashboard (pages, items, filters, layout and designs) under `dashboard`; see [Dashboards](dashboards.md). A project without one is written as before, and [A monthly dashboard routine](monthly-dashboard-routine.md) shows the relink-refresh-export steps.
