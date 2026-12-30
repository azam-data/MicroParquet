# Pivotry v0.2.0

The first public release of Pivotry: offline BI for people who outgrew Excel pivots. One portable program, no installation, no account, and nothing leaves your computer.

## What it does

- **Opens your data.** CSV, Parquet, Excel, JSON, web tables, PDF tables, the clipboard or a whole folder. Your files are never changed.
- **Ten pages in the order the work goes:** Home, Data, Model, Measures, Pivots, Visuals, KPIs, Dashboard, Report and Slides, light and dark.
- **Honest numbers.** A rate column is always averaged weighted by balance. A balance is read on the last date and never added across dates. A value that can't be read stops with a message and never becomes zero.
- **Pivots** are built in a side panel by dragging fields. Double-click a number to see its rows.
- **Slides.** Build a deck from your dashboard or by hand, present it, and save it as PowerPoint (with charts you can edit) or PDF. Next month's file updates its numbers and titles.
- **SQL and Python editors.** Save queries and notebooks in the project under a name, run Python as a script or a notebook, and send a result to a table, pivot or chart. Every open table can be called by a nickname.
- **Python is optional.** It runs only when you use a Python feature, with a time limit and Stop. A project from someone else asks before any Python runs. Without Python, everything else works.
- **Split into master tables.** Branch, GL, customer and product names of a big file go to small linked tables, with a list of IDs that have two names.
- **Sources and next month.** Give next month's files once: every table, pivot, chart and report is worked out again, and you see each table's rows and total before and now.
- **More charts.** 11 new ones (Lollipop, Dot Plot, Spine, Bump, Surplus and Deficit, Fan Chart, Dot Strip, Beeswarm, Marimekko, Arc and Flow Map), with offline maps of the 64 districts of Bangladesh and the countries of the world.
- **Filters on a chart.** Filter a chart by any column, also by the fields on its axes: tick values, or give a limit for numbers and dates.
- **Room to work.** Pivot columns fit their contents, side panels can be dragged wider or narrower, and each editor can show only its text or move to a window of its own.
- **Colour profiles.** Choose a ready-made one or make your own from five colours, for light and dark.
- **Order.** Sort a chart or a pivot field by name, by value or by your own sort list, ascending or descending. Put a sort list in order by dragging.
- **Design gallery.** 38 ready-made designs and 8 whole pages that fill themselves with your own columns. Open it from Visuals ▸ + New Visual ▸ More charts…, or Dashboard ▸ Templates.
- **Chart recipes.** 16 ready-made ones (Sankey, violin, heatmap and more), or open your own Vega or Vega-Lite file, as in Deneb for Power BI. They are drawn offline and can't open files or use the internet.
- **Written steps.** Every change is also a line of text that can be checked, edited, undone and replayed on another file.
- **Your own currency.** Units are plain names (Thousand, Lakh, Million, Crore). A currency shows only if you type one.
- **Sends your work on.** Dashboards to PowerPoint, PDF, Excel or one offline web page; reports to PDF; slides to PowerPoint or PDF.

## Saved files keep opening

Projects are saved as `.pvbi` files. Every later Pivotry opens the projects and macros this version saves, with nothing lost, and keeps a copy of the old project the first time you save it. Projects saved by a test build before this release do not open.

## Known limits

- The program is not signed. Windows SmartScreen may warn on the first start, and some offices block it.
- A calculated column that divides by zero shows "inf".
- If a filter leaves a chart no rows on the last date, its closing balances are of an earlier date, and a note under the chart names that date. A pivot shows 0 there.
- SQL gives 0, not a blank, for the sum of a group with only blanks.
- A split into master tables can't be changed afterwards; make it again.

## Download

- **Windows 10/11 (x64):** `Pivotry-Windows-x64-Portable.zip`. Unzip anywhere and run `pivotry.exe`.
- **macOS (Apple Silicon):** `Pivotry-macOS-AppleSilicon-App.zip`. Right-click ▸ Open the first time.
- **Python features only (Windows):** `Pivotry-Python-Pack-win64.zip`. Unzip it into `pivotry_data`; it makes a folder `python` there.

When you update later, keep your `pivotry_data` folder.
