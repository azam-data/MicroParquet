# v6: SQL and Python editors, second round (26 Dec 2026)

The owner tested build 51839135584 and sent six points. This file says what was chosen. The list of saved code, the cells and the
nicknames are not in the v6 prototype; they are made from its own parts. File format 25.

## 1. New, Save, Rename, Delete
- The four buttons stand under "Saved code", two by two, in both editors. A new query, notebook or script is saved the moment it is
  made, and its name is ready to be typed over. Nothing has to be run first.
- Save keeps what is typed. Closing the editor, opening other code and Ctrl+S (which writes the project file) still keep it too.
- Delete asks first, under the row. The row's menu keeps Rename, Duplicate and Delete.

## 2 and 5. Script or Notebook
- The title "Polars / Pandas Script Editor" is gone (it is in the prototype; the owner's words win). The switch stands in its place.
- Script: one text, Run Script, Save as Step, Save as Chart and the live result at the right, as in the prototype.
- Notebook: cells over the full width, with no live result panel and no Run Script or Save buttons. Each result has its own.
- The two kinds are saved apart. The editor opens in the style it was left in. A step or chart opens as a script.

## 3. Send a cell's result
- Under each table: Send to Table, Pivot or Chart. Under each picture: Save as Chart.
- What is kept is always made again from the code: the cells above and the chosen cell, from the top, in a new Python. So it can be
  refreshed next month and can't come from cells run in another order.
- The new table is compared with the one that was shown. If they differ (a cell was changed or run out of order), the table is made,
  the message says so, and no pivot or chart is started on it.
- The code runs on the open table, and the result is a new table; the open table is not changed.
- A result shown inside a loop or a function can't be made again alone. Its buttons are dimmed and say to put it on the last line.

## 4. Copy code to Script
- Copies the code cells, without the text cells and without `# %%` lines, into a new script and opens it. The notebook stays.

## 6. Nicknames
- Given in Columns and types, in the Excel sheet picker and in Paste. Files that open with no window (Parquet, a workbook with one
  sheet) get one afterwards: right-click the table, Nickname, or "Give a nickname" in the editors' list of tables.
- One word of letters, digits and `_`. It can't be another table's name, `self`, `df`, or a word of SQL or Python.
- In SQL it is a table's name; in Python it is a data frame. No link in the Model is needed. The open table answers to `self` / `df`
  and to its own nickname.
- A step keeps the names and columns of the tables it reads. If a nickname is changed or taken away, the steps that use it stop and
  say which name is missing. They never read another table.
- Python gives a script only the tables it names, so large tables that are not used are not read.
- The nickname shows under the table's name in Queries & Sources.

## File format 25
- Added: a table's nickname, saved scripts beside notebooks, and which of a step's tables is the step's own. Nothing is released yet,
  so projects saved with an earlier test build are refused with the plain message.
