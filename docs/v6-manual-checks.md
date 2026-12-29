# Check list before the first release

One sitting, about an hour. Do it once in **Pivotry**, on the office laptop if you can. Then do part 9 in **MicroParquet**.
Claude has already walked the whole path in both apps with made-up data and compared the numbers. This list is for what only you can
check: the real Windows app, real Microsoft Office, and your own eyes.

Use `synthetic_2000_rows.csv`, one Excel file with two sheets, and one PDF table. Keep them off GitHub.
Projects saved by any earlier test build are refused with a plain message. That is expected until the first release.

## 1. Start (Windows only)
- [ ] Unzip and start the app. If Windows SmartScreen blocks it, write down the exact words and stop here on that PC.
- [ ] Time from double-click to the Home page: ____ seconds.
- [ ] The app has no Windows title bar. Drag the top bar, double-click it, press Win+Left: move, maximise and snap all work.
- [ ] One press of Maximise fills the screen and leaves the taskbar visible (Windows scaling at 125% too).
- [ ] Un-maximise and pull an edge and a corner: the window resizes.
- [ ] Text is sharp and nothing is cut off at App 100%.

## 2. Open and save
- [ ] New Project: the Windows save window opens. Give a name; the name shows in the top bar.
- [ ] CSV / Parquet: open the file. In Columns and types, dates are Date, codes are text, the interest rate is "Rate %". Keep all, open.
- [ ] The control total in the status bar is the same as in Excel, and the Δ is 0.00.
- [ ] Open the Excel file: you can choose the sheet.
- [ ] Paste clipboard: copy a small range in Excel, then press the button.
- [ ] The gear opens Settings at once. Display has the zoom; Tools & help has Assistant, Python packages and Design kit.
- [ ] Top right shows one mode (Author or Viewer) and one icon (sun or moon). A click on each changes it.
- [ ] Projects ▾ ▸ Save a viewer copy of the project: the window says the copy holds no data; the copy opens in Viewer mode.

## 3. Data page
- [ ] Heading ▾: filter, sort, change type, fill down. Each adds a step on the right; Ctrl+Z takes it back.
- [ ] Add Column ▸ Calculated Column, for example `Balance * 2`: the preview on the right shows the numbers before you apply.
- [ ] Add Column ▸ IF/ELSE Conditional: two rules and an "else". The preview shows them.
- [ ] Change a number in the CSV, save it, press Refresh: the control total changes.

## 4. Model and Measures
- [ ] Open a second table with the branch names, then Model ▸ + New Connection: it suggests the shared column. Save it; the line appears.
- [ ] Measures: `SUM(Balance)`, Test live. On a table with a report date the kind turns to Stock by itself.
- [ ] Measures: `WAVG(rate, Balance)`: the answer is a percent, the same as SUMPRODUCT in Excel.

## 5. Pivots
- [ ] + New Pivot: drag Region or Branch to Rows, Balance and the rate to Values. The grand total equals the control total.
- [ ] Click the field in Rows: Ascending and Descending are at the top. Try both with Name, with your sort list and with Balance.
- [ ] Double-click a number: its rows open, and they add up to it.
- [ ] **A file with several month-ends:** Balance shows the last date only, and says so. With Month-Year in Rows, each month has its own balance.
- [ ] Copy Table and Export ▾ ▸ Copy rich table: paste both into Excel. Same numbers.
- [ ] Right-click a pivot's tab: Duplicate view makes a copy; Re-run with changes opens the dialog filled in.
- [ ] In that dialog press Bigger preview, then Show fields. Pop out opens its own window; Dock brings it back.
- [ ] Open an old project with a "Group/Pivot" or "+Math" step, press Edit on the step: the preview shows the result; Save step changes it in place.
- [ ] Data ▸ View ▸ Chart panel, then Chart forms… and a form: the Chart window opens. Try Bigger chart and Open as chart tab.

## 6. Visuals and KPIs
- [ ] + New Visual: branch on X, Balance on Y1, the rate on Y2: bars with a line, the rate on the right side.
- [ ] The same several-month file: the chart shows the last date only, with a note under it.
- [ ] Filters: press the funnel on the X field and untick two values: the bars go. In the Filters box, + Add another column. The total equals a pivot with the same filters. × on a chip brings the rows back.
- [ ] Click the X field (its name): choose your sort list, then Descending, then Name, then the value. The bars move each time; Ctrl+Z takes it back.
- [ ] Press the funnel on Balance: At least 10,000,000, Apply. Compare with the same filter on the Data page.
- [ ] In a project, close the table of a chart: the chart says so. Reopen brings the table back.
- [ ] Pop out: the chart opens in its own window. Drag it to a second screen. Close it: the chart comes back.
- [ ] KPIs: + KPI from a column, and + New KPI card with your measure. The rate card ends in %.
- [ ] On the laptop: drag the left edge of the side panel on Pivots and on Visuals, narrower and wider. Close the app and open it: the widths are kept. Double-click the edge: the normal width is back.

## 7. Dashboard and Report
- [ ] Send the pivot, the chart and the cards to a dashboard. Drag, resize, then Present.
- [ ] Click a bar: the other cards filter. Click again: they go back.
- [ ] Report: put in text (bold, a list), the chart and the pivot. Export PDF and look at every page.

## 8. Exports, in real Microsoft Office
- [ ] Dashboard ▸ Export ▾ PowerPoint: opens without a repair message; tables fit their slide; a chart's Edit Data has the numbers.
- [ ] Excel: opens without a repair message; numbers are numbers.
- [ ] Bullet chart with a target, to Excel and to PowerPoint: each bar has one dark tick and no small cross-bar.
- [ ] PDF, and the HTML page in your browser: same numbers as the screen.
- [ ] Save, close the app, open the project again: every page is as you left it, and it says Saved.

## More charts
- [ ] Visuals ▸ More charts and maps, row "Rank, spread, share and flow": try each of the 11 on your own table. The numbers are the ones you know; pointing at a dot, bar or arrow shows them.
- [ ] Fan Chart on a table with at least 6 month-ends: the black line is your own months, the range starts after the last one.
- [ ] Flow Map with two columns of district or country names: the arrows go the right way, and names that are not on the map are listed below it.
- [ ] Visuals ▸ + New Visual ▸ More charts…: pick three designs with your own table. The right columns are picked; compare one total in each with a pivot.
- [ ] Dashboard ▸ Templates ▸ Ready-made pages: add one page, change one card’s column, then export the PDF and the PowerPoint file and open both.
- [ ] Save as my design, open another project, and use it from the gallery ▸ Mine.
- [ ] Visuals ▸ + New Visual ▸ More charts… ▸ Recipes: pick Sankey flow, press Use this recipe, and pick your own From, To and Amount. Compare one total with a pivot.
- [ ] Chart recipes ▸ Open a recipe file: open one Deneb template from the internet (a .json file). It draws, or says what is missing.
- [ ] Send a recipe chart to the dashboard and the report, export the PDF and the PowerPoint file, then save and open the project again.
- [ ] Add one to a dashboard, a report and the slides, then export PDF and PowerPoint. PowerPoint opens the file without a repair message.
- [ ] Export Excel from Bump and from Fan Chart: a real Excel chart with the same numbers.

## Slides
- [ ] Slides ▸ Build from the dashboard. A deck appears; its numbers are the dashboard's.
- [ ] Drag a chart from the list at the left into an empty place. Undo takes it away.
- [ ] Save as PowerPoint: the file opens without a repair message. Right-click a chart ▸ Edit Data has the numbers; a table can be typed in; notes are under the slides.
- [ ] The same window, as PDF: every page looks like the screen.
- [ ] Present: arrow keys turn the slides, Esc ends it.
- [ ] Load next month's file: the slides show the new numbers and the titles follow.

## Split into master tables
- [ ] Open your 33-column CSV, save the project, Data ▸ Home ▸ Split into masters…. Are the branch, GL, customer and product columns recognised? Tick the ones that are missing (such as the account title).
- [ ] Split table. The main table has the same number of rows and the same total as the full table. A pivot of the main table by Branch Name gives the same numbers as before.
- [ ] Look at the Split check: IDs with two names, blank IDs, "007" and "7".
- [ ] Sources and next month: give next month's file. New branches are in the Branch master, and the pivot still works.

## Saved code
- [ ] SQL editor: write a query, close the editor, save the project, open it again. The query is in the list at the left, under its name.
- [ ] Settings ▸ Sort lists: fill a list from Term Period and drag a term by its dots from the bottom to the top. The list scrolls by itself, and Save list keeps the order.
- [ ] SQL editor: paste a long query on one line, press Tidy / Format. SELECT, FROM, WHERE and so on are on lines of their own, and Run gives the same result as before.
- [ ] SQL editor and Python editor: + New, type a name, Save, Rename, Delete. None of them needs a run.
- [ ] Open a CSV and type a nickname in Columns and types. In the SQL editor of another table: `SELECT * FROM nickname`.

## 9. MicroParquet
- [ ] Parts 1, 2 and 5 again. Money shows in Crore.
- [ ] Data ▸ Analyse: run the maturity ladder and one report you know. Compare with last month's own figures.
- [ ] PDF publication: import one table from your PDF.

## 10. Only if you use Python
- [ ] Without the Python pack, everything above works, and the Python editor says in one line what is missing.
- [ ] Unzip the Python pack beside the app. Python editor ▸ Run Script gives a result; a Python chart draws.
- [ ] Python editor: add two cells, run them with Shift+Enter, press Stop on a slow one (`import time; time.sleep(30)`), then Restart Python.
- [ ] Switch Script / Notebook at the top. In the notebook, send one cell's table to Table, Pivot and Chart, and a picture to a chart.
- [ ] Notebook ▸ Copy code to Script: only the code comes over, and Run Script gives the same result.
- [ ] Use a table's nickname in a Python cell: `nickname.head()`.
- [ ] Import one of your Jupyter notebooks (.ipynb); export one and open it in Jupyter.

## 11. A glance in the dark theme
- [ ] Press the sun at the top right (it turns into a moon) and click through the nine pages: nothing is unreadable.

## Colour profiles
- [ ] Settings ▸ House colours ▸ Hot pink. Buttons and charts are pink, in light and dark. Close the app and open it: still pink.
- [ ] + New profile…: change all five colours (click a square, or type a code), give it a name, Save and use. Change… and Delete work on it.

Note anything odd with a full-screen picture (PrtScn) and the page's name.
