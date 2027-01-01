# Pivotry v0.3.0

Faster, steadier, and two new ways to send your work: a project with its data inside, and a locked file for readers.

## Read this first: closing balances in version 0.2.0

Version 0.2.0 could show a closing balance of the wrong date, in the cases below. They are corrected here. If a report used one, make it again and compare.

| If you did this | What 0.2.0 showed |
|---|---|
| Filtered a **pivot** by a month or a date that was not in Rows or Columns | The latest balance, or 0, not the balance of the month you picked |
| Filtered a **chart or a KPI card** so that a branch or product had no row on the last date | An older balance, where a pivot shows 0. Charts said so in a note |
| Used a **date filter** on a dashboard page with a KPI card of a balance | The card stayed on the latest date; the pivots and charts beside it followed the filter |
| Used a **formula measure** of a closing balance (kind Stock) on a card, or on a pivot with a filter | An older balance for groups with no row on the last date |

Two more: the Python script of a 100% stacked area chart drew plain amounts, not shares; and "Tidy / Format" in the Python editor could trim text between triple quotes.

## New

- **Slicers.** On a dashboard page, + Slicer Card adds a list, a dropdown, buttons, or a range of numbers or dates. Every card that reads the same table follows. Up to 8 on a page.
- **Project with its data.** Projects ▸ Save project with its data… writes one locked `.pvfull` file with the project and its data files. A colleague opens it with the password, without your files, and keeps working. Masked columns are inside **unmasked**; the window warns you.
- **Protected viewer file.** Projects ▸ Save a protected viewer file… writes one locked `.pvview` file for readers: the dashboard pages you choose and the totals they need, without the rows. Readers can drill and filter as you designed. They can export only if you allow it.
- **Everyday charts.** Smooth and stepped lines, rounded bars, pies and half donuts; 12 more chart cards and 12 more ready-made designs.
- **Colourful palette.** Choose it for a chart under Format ▸ Colour Palette. The usual colours stay the default.
- **Python Tidy / Format.** It sets the spacing and breaks long lines. A line whose indentation looks wrong is named, never changed.

## Faster and steadier

- **Pivots.** After the first pivot of a table, each change shows at once: 0.1 to 0.5 seconds on 5 million rows, 27 seconds before.
- **Folder of CSV files to Parquet.** About four times as fast: a file of 3 million rows and 33 columns took 7 seconds, 31 before, with half the memory.
- **Opening, charts and dashboards.** A file of 1 million rows opens in 2 seconds (6 before). A dashboard of 12 cards takes 3 to 5 seconds (22 before).
- **Excel export** needs far less memory (1.3 GB, 6.8 before). It takes as long as before.
- **The screen stays usable** while an export runs, and while an Excel, JSON or web file opens.
- **If a page fails,** that page closes and the app stays open with your work. The fault is noted in `pivotry_data/problem_log.txt`, without your data.
- **Saving** a project or a setting never leaves a half-written file after a power cut.

These times are from test computers with 4 processor cores and made-up data. Yours will differ.

## Before you update

- Projects and macros of version 0.2.0 open here with nothing lost. The first time you save an old project, a copy of the old file is kept beside it.
- Projects saved by this version **do not open in 0.2.0**. Update every PC that shares them.
- Keep your `pivotry_data` folder.

## Python pack

- The pack is smaller: 364 MB unpacked, 622 before. The pack you have still works; you need not change it.
- scipy, statsmodels and scikit-learn are now a separate download, the statistics add-on. Unzip it, then Settings ▸ Python packages ▸ Add from folder.
- The new pack does not work with version 0.2.0.

## Known limits

- **A forgotten password can't be recovered**, and the file can't be opened without it.
- Anyone who has the password of a viewer file can see and copy its figures.
- While a project with its data is open, the data lies unlocked in the app's temporary folder. It is deleted when you close the project.
- In a dashboard saved as a web page (HTML), a range slicer stays as you set it. Slicers can't be put on slides.
- The program is not signed. Windows SmartScreen may warn on the first start, and some offices block it.
- A calculated column that divides by zero shows "inf".
- SQL gives 0, not a blank, for the sum of a group with only blanks.
- A split into master tables can't be changed afterwards; make it again.

## Download

- **Windows 10/11 (x64):** `Pivotry-Windows-x64-Portable.zip`. Unzip it into a new folder and run `pivotry.exe`.
- **macOS (Apple Silicon):** `Pivotry-macOS-AppleSilicon-App.zip`. Right-click ▸ Open the first time.
- **Python features only (Windows):** `Pivotry-Python-Pack-win64.zip`. Unzip it into `pivotry_data`; it makes a folder `python` there. Statistics: `Pivotry-Python-Statistics-Addon-win64.zip`.
