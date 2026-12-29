# Step editor and step language

## 1. What it does

Every step of a table, and every change you make on the Model, Measures, Pivots, Visuals, KPI, Dashboard and Report pages, can be read and written as one line of text, for example `Table.RenameColumn(Prev, "Brancd", "Branch")`. The step editor shows the whole log as text, lets you change it, and replays it. The program's own guide to every command is in `docs/v6-step-guide.md`.

## 2. When to use it

- To read exactly what was done to a table, or to check a colleague's steps.
- To fix or repeat many steps faster than with the mouse.
- To replay the same steps on next month's file.

## 3. How to use it

1. Data ▸ View ▸ "Advanced Step Editor" (or Ctrl+K "Advanced step editor").
2. The buttons Pages, ? Helper and Result at the top right show or hide each panel; the app remembers which ones you left open. "Pop out" moves the editor to its own window and "Dock back" returns it. The Pages list on the left filters the log by page. The editor has line numbers and colours; a line starting with `//` is a note.
3. Start typing: a box under the word suggests commands, table names and column names (from two letters; Tab or Enter accepts, Esc closes).
4. "Check" reads every line and says plainly which line is wrong and why; "Apply changes" replaces the steps; "Replay on another file…" runs the same steps on another file.
5. "Export log" and "Import log" save and read the log as a file.

![The step editor](img/step-editor.png)
![The same, dark](img/step-editor-dark.png)

## 4. Example

`Table.SelectColumns(Prev, ["Branch", "Balance"])` keeps two columns. `Table.Python(Prev, "…")` runs a Python script as a step (see [Python editor](python-editor.md)). Upper, Lower, Trim, a formula column and Check total are steps too.

## 5. What it refuses and why

- An unknown command, a wrong argument or a column that is not in the table at that step: the line is named and nothing is applied.
- Applying text written before the project was changed in the app window (while the editor is popped out): it would undo that change. "Load the project as it is now" starts again from the current steps.
- A step after a Python step when Python cannot start: flagged, never skipped.

## 6. Python export

"Copy as Python" on a tab writes its steps as a script, as before.

## 7. Saved in

The project's step log (what was changed, on which page, when, by whom) in the project file.

## 8. Related tools

[SQL editor](sql-editor.md) · [Python editor](python-editor.md) · [Projects](projects.md) · [Sources and next month](sources-and-next-month.md)
