# Python editor, Python charts and Python packages

## 1. What it does

Runs a Python script on a table, as a step or as a chart. Python is the pack kept in the program's data folder (`python`), not something you install. It is looked for only when you open a Python feature; if it is missing or blocked, only Python features stop, with one plain message saying what to ask IT. Everything else works as usual.

## 2. When to use it

- A calculation the steps, the pivot and SQL do not do.
- A chart type the program does not draw (matplotlib, seaborn).

## 3. How to use it

1. Data ▸ View ▸ "Python Editor". In the script, `df` is the open table. A table with a nickname is a data frame of that name; tables linked in the Model are also read with `pivotry.table("name")`. Finish with `pivotry.output(frame)` (or leave `df` as it is).
2. "Run Script" shows the result and anything the script printed; "Cancel" stops a run (limit 120 seconds). "Save as Step" adds it to the table.
3. Chart: call `pivotry.show(fig)` with a matplotlib figure. "Save as Chart" keeps it as a chart on Visuals, dashboards and in reports. A filter change runs it again.
4. Help: the "Python help" button opens a panel at the right that lists the helpers, snippets and how to add libraries offline.
5. The pack holds polars, pandas, numpy, pyarrow, matplotlib, seaborn, openpyxl and xlsxwriter. scipy, statsmodels and scikit-learn are a separate download, the statistics add-on: unzip it and add the folder as below.
6. Settings (the gear) ▸ Tools & help ▸ Python packages ▸ Open: the pack's libraries are listed (no Remove). On a PC with internet run `pip download <package> --only-binary=:all: --platform win_amd64 --python-version 3.12 -d wheels`, copy the folder across, and use "Add from folder…".

**Panels and a window of its own**

- The buttons Saved code, ? Helper, Result and Python help at the top right show or hide each panel. The app remembers which ones you left open. Result opens by itself when there is something to read.
- "Pop out" moves the editor to its own window; "Dock back" (or closing that window) brings it back with your code.

**Script or Notebook**

- The switch at the top picks **Script** (one text with its live result) or **Notebook** (cells, each with its result under it). Python stays open between cells; **Restart Python** forgets the variables. Shift+Enter runs a cell and moves on.
- Under a cell's table: **Send to** Table, Pivot or Chart. The app runs the code again from the top, so the result can be refreshed next month.
- **Copy code to Script** puts the code cells into a new script.
- **Import .py / .ipynb**, **Export .py** and **Export .ipynb** move code in and out.
- "Saved code" has New, Save, Rename and Delete; code is kept in the project file.

## 4. Example

```python
import polars as pl
out = df.group_by("Branch").agg(pl.col("Balance").sum())
pivotry.output(out)
```

## 5. What it refuses and why

- A project from someone else with Python in it asks first: Allow Python, Keep Python off or Cancel. Off, the Python step says so and a Python chart shows its last picture with "Python not available, showing the last result".
- A wheel for another Python or system, or one that needs a wheel you did not add: refused, naming what is missing.
- A package another package needs cannot be removed.

## 6. Python export

A Python step is written into the exported script as it is.

## 7. Saved in

The step (or chart) script, the Model tables it reads and a chart's last picture are saved in the project. Packages you add are kept in the data folder.

## 8. Related tools

[Step editor](step-editor.md) · [SQL editor](sql-editor.md) · [Chart](chart.md) · [Projects](projects.md)
