# Sources and next month

## 1. What it does

Lists every outside file a saved project reads (data files, and a dashboard picture or report logo read from a file), shows where each one is now, and lets you type next month's place and file name. "Update all" then opens the project again on the new files: every table, pivot, measure, KPI card, visual, dashboard and report is worked out again, and a confirmation shows what changed.

## 2. When to use it

- The monthly routine: November's project, December's files.
- A folder was renamed or moved and every path must change at once.

## 3. How to use it

1. Save the project first. The page reads the saved project file; with unsaved changes it asks you to press Save project.
2. Projects ▸ "Sources and next month…" (or Ctrl+K). Each file has a "Now" place, a "Next month" box and "Used by" (the tables that read it).
3. Type the new places, or use "Change in every path": type `Nov-2026` and `Dec-2026` and press Change. "Change folder…" keeps each file name and moves it to the folder you pick.
4. Each file says whether it is there, is the same kind of file and has every column the project uses ("All 12 columns the project uses are there").
5. Press "Update all". Nothing is run unless every file passes. Then the confirmation lists the files changed, what was worked out again, and each table's rows and total before and now.
6. Save as… keeps last month's project as it was; Save project replaces it.

![The Sources and next month page](img/sources-next-month.png)
![The same, dark](img/sources-next-month-dark.png)

## 4. Example

A project of three tables (Accounts, Branches, Rates) read from `Nov-2026\Accounts.csv` and so on. Change `Nov-2026` to `Dec-2026`: three next-month paths change, each says all columns are there. Update all: the confirmation says "3 files changed", lists each table's rows and total for November and for December.

## 5. What it refuses and why

- A file that is missing, or of the other kind (CSV for a Parquet): refused, not converted.
- A file with a column the project uses removed: the file says which column is missing and nothing runs.
- Unsaved changes: save first, so the month that was done is kept exactly as it was.

## 6. Python export

None. This page moves files; it does not make a script.

## 7. Saved in

Nothing new: the project file format is unchanged (15). The update marks the project as unsaved; you choose Save as… or Save project.

## 8. Related tools

[Projects](projects.md) · [Links between tabs](model-links.md) · [A monthly model, start to finish](monthly-model.md) · [A monthly dashboard routine](monthly-dashboard-routine.md)
