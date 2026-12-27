# Pivotry v0.2.0

The v6 redesign: a new look on every page, written steps, Python, and a page for the monthly move to new files.

## Read this first: old project files do not open

From this version on, saved projects and macros keep opening: every later Pivotry opens the files this one saves, with nothing lost, and keeps a copy of the old project the first time you save it. Files from before this version do not open (the project file format is now **21**). Projects and macro files from earlier versions are refused with "This file was made by an older version of Pivotry and can't be opened." Nothing is converted or guessed. A file from a newer version says "Update the app to open it." Finish and export anything you need from your old projects with the version that made them, then rebuild.

## What is new

- **New look on every page.** Title bar with window buttons, rail, Home, Data, Model, Measures, Visuals, Dashboard, Report and Settings, built to the v6 design with colour emojis. Light and dark.
- **Written steps.** Every step, and every change on Model, Measures, Pivots, Visuals, KPIs, Dashboard and Report, is also one line of text. The **step editor** shows the whole log, checks it, replays it on another file, and suggests commands, tables and columns as you type. New steps: Upper / Lower, Trim, formula column and Check total.
- **SQL editor** reads every table linked in the Model by name, not only the open one.
- **Python.** A Python step and Python charts (`pivotry.show(fig)`) that run in a separate process with a time limit and Cancel. A **Python pack** is kept next to the program; **Settings ▸ Python packages…** adds libraries offline from wheel files. Python is looked for only when you open a Python feature. A project from someone else asks before any Python runs. If Python is missing, only Python features stop and charts show their last picture.
- **Split into master tables**: branch, GL, customer and product names of a big file go to small linked tables, with a list of IDs that have two names. Next month's file builds them again.
- **Sources and next month.** Projects ▸ Sources and next month… lists every outside file a project reads, lets you type next month's places (or change `Nov-2026` to `Dec-2026` in every path), checks the columns, works everything out again and shows each table's rows and total before and now.
- **Model page** with draggable cards and relationship lines; **Dashboard** on a 12-column grid with Present mode; **Settings** with Viewer mode, Units and Calendar.
- **Plain numbers.** One place decides every number format and unit; interest-rate columns always average weighted by balance.
- A **Paste** button for tables from the clipboard.
- **11 more charts** in Visuals ▸ More charts and maps: Lollipop, Dot Plot, Spine, Bump, Surplus and Deficit, Fan Chart, Dot Strip, Beeswarm, Marimekko, Arc and Flow Map. New offline maps: the 64 districts of Bangladesh and the countries of the world.
- **Design gallery.** Visuals ▸ + New Visual, or Dashboard ▸ Templates: 38 ready-made designs and 8 whole pages that fill themselves with your own columns, with a heading worked out from the numbers. Change any column, use the app’s colours or Royal blue, and keep your own under Mine.
- **Chart recipes.** Design gallery ▸ Recipes: 16 ready-made ones (Sankey, violin, heatmap, bubbles and more), or open your own, written in Vega or Vega-Lite as in Deneb for Power BI. They are drawn inside the app, offline. A recipe can't use the internet, open files or run programs, and one that needs something the app doesn't have says what is missing.

## Download

- **Windows (x64 portable):** `Pivotry-Windows-x64-Portable.zip`
- **macOS (Apple Silicon):** `Pivotry-macOS-AppleSilicon-App.zip`

Keep your `pivotry_data` folder when you replace the program. Python features need the Python pack (a separate download) unpacked into `pivotry_data\python`.
