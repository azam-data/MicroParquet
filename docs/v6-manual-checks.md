# Check list before the first release

One sitting, about an hour. Do it once in **Pivotry**, on the office laptop if you can. Then do part 9 in **MicroParquet**.
Claude has already walked the whole path in both apps with made-up data and compared the numbers. This list is for what only you can
check: the real Windows app, real Microsoft Office, and your own eyes.

Use `synthetic_2000_rows.csv`, one Excel file with two sheets, and one PDF table. Keep them off GitHub.
Projects saved by build 51839135584 or earlier are refused with a plain message. Projects saved by the final build keep opening in every later version.

## Pivotry 0.4.0 and MicroParquet 1.17.0: only this
About 30 minutes on the office laptop. What you ticked before stays ticked. Unzip into a **new** folder and keep the released app beside it.

- [ ] Settings ▸ About shows **MicroParquet 1.17.0** and **Pivotry 0.4.0**.
- [ ] **Old project.** Open a copy of a project saved with the released app. One chart, one pivot and one card show the numbers you know. Only a division by zero differs: blank, where it was "inf".
- [ ] **Recovery.** Open a CSV, add a step and a pivot, and don't save. Wait two minutes. Task Manager ▸ the app ▸ End task. Start it again: the window "Work that was not saved" shows. Open it: the step and the pivot are there.
- [ ] Save a project, close the app normally and start it: that window does not show.
- [ ] **Joined table.** Join two tables, then change a filter on one of them. On the joined table Refresh is blue. Press it: the row count is right for the new filter.
- [ ] **Office network:** the section "From web" below.
- [ ] **Bangladesh Bank reports** (MicroParquet): Home ▸ BB reports, "Only the newest issue", Fetch. Compare three figures with the PDFs in "Downloaded reports".
- [ ] **Refresh:** the section "Refresh, and editing bin steps" below.
- [ ] **KPI cards page:** Send to Slides puts the selected card on a slide.
- [ ] **Dark theme** of the new screens: From web, BB reports, the Refresh buttons, the window of Refresh all, and the recovery window. Everything can be read.

## Pivotry 0.3.0 and MicroParquet 1.16.0 (released 1 January, done)
About 30 minutes on the office laptop. What you ticked for the last release stays ticked. Unzip into a **new** folder and keep the released app beside it.

- [ ] Settings ▸ About shows **MicroParquet 1.16.0** and **Pivotry 0.3.0**.
- [ ] **Your folder of 16 CSV files** (MicroParquet): Home ▸ Batch folder converter, to Parquet. Write down the time: ____ minutes. Open two of the results: rows and total are those of the CSV.
- [ ] While it runs, open another file and make a pivot. The app stays usable.
- [ ] **Old project.** Open a copy of a project saved with the released app. One chart, one pivot and one card show the numbers you know. Save: the old file is kept beside it as "(before update)".
- [ ] **Closing balance.** Filter a pivot by an earlier month that is not in Rows or Columns. It shows that month's balance.
- [ ] **Slicers:** the section "Slicers" below.
- [ ] **Project with its data:** the section of that name below. Try it with your largest file.
- [ ] **Protected viewer file:** the section of that name below.
- [ ] **Python,** only if you use it: your present pack still works. Then try the new, smaller pack in place of it.

## From web (both apps)
On the office laptop, because the office network decides part of this.

- [ ] Home ▸ From web. Load `https://www.bb.org.bd/en/index.php/econdata/exchangerate`. Its tables are listed, and the first rows equal the page in your browser.
- [ ] Import one. It opens on the Data page with the same figures.
- [ ] Press Refresh. The message says how many rows were added or changed.
- [ ] Load a page you know fills itself in with scripts, or tick "Read it through the browser" on the page above. The tables are listed. If not, note the message: IT may block it.
- [ ] Turn the internet off and press Refresh. The table stays as it was, and the message says so.

## Refresh, and editing bin steps (both apps)

- [ ] Make a Bin / Bucket column on an interest rate, then a pivot on it. Right-click the bin step ▸ Edit…, change the edges, Save. The step keeps its place in the list.
- [ ] Go to the pivot. Refresh in the top bar is blue and names the pivot. Press it: the new bands show, and the total is the same as before.
- [ ] Delete the bin column, make it again with the same name, go to the pivot and press Refresh. It works.
- [ ] Replace a data file with a newer one of the same name and press Refresh all. The table, a card, a chart, a pivot, a dashboard, a report and a slide all show the new numbers.
- [ ] With a table from the web open, press Refresh all on the Dashboard. It is fetched again. Then turn the internet off and press it again: a window names the table that was not updated.

## New since build 52537278144 (the last release, done)
You finished the list on that build, and it stays finished. Do these in Pivotry, and the first and last ones in MicroParquet too.

- [ ] **Project file.** New Project and Save project as give a `.pvbi` file (Pivotry) or `.mpbi` (MicroParquet). Save, close, open again: everything is there.
- [ ] **Data page.** With nothing open it only says "No data yet" and points to Home. Open…, Stack files… and Batch… are gone from its ribbon. All ways to bring data in are on Home and work from there.
- [ ] **Pivot columns.** A column is as wide as what is in it, and no number is cut. Drag one wider: it stays.
- [ ] **Side panel** on Pivots and on Visuals: drag its left edge narrower and wider. Close the app and open it: the widths are kept. Double-click the edge: the normal width is back.
- [ ] **Editors** (SQL, Python, Steps): they open with only the text. The buttons at the top right show and hide each panel, and what you leave open is remembered.
- [ ] **Pop out** an editor: it moves to its own window, and the app stays usable. Run something, then Dock back: your text is still there.
- [ ] **SQL Tidy:** `select sum(balance) from self` gets SUM in capitals. The column name stays as you typed it.
- [ ] **Colour profile** (Settings ▸ House colours): choose Hot pink, look at a chart and a dashboard in light and dark. Then + New profile…: change the five colours (click a square, or type a code), give it a name, Save and use. Change… and Delete work on it.
- [ ] Close the app and open it: the colours you chose are still there.

## New since build 52341013885

- [ ] Visuals: click the X field (its name). Choose your sort list, then Descending, then Name, then the value. The bars move each time; Ctrl+Z takes it back.
- [ ] Pivots: click the field in Rows. Ascending and Descending are at the top. Try both with Name, with your sort list and with Balance. The totals stay the same.
- [ ] A chart of closing balances by month: the months follow the order you choose. Each month's balance is the same in every order.
- [ ] Open a project you saved in an earlier final build, look at one chart and one pivot, then save. The numbers are the same, and the old file is kept beside it as "(before update)".

## New since build 52237960695

- [ ] Settings ▸ Sort lists: fill a list from Term Period and drag a term by its dots from the bottom to the top. The list scrolls by itself, and Save list keeps the order. A pivot by Term Period then shows that order.
- [ ] Visuals, a chart with A/C type on X: press the small funnel on the X field and untick two types. Their bars go. Click the chip in the Filters box to change it; × brings the bars back.
- [ ] Filters box ▸ + Add: filter by a column that is not on the chart. The total equals a pivot with the same filter. (If the filter leaves no rows on the file's last date, the chart shows an earlier balance with a note, and the pivot shows 0. Charts will follow pivots in the next release.)
- [ ] The funnel on Balance: At least 10,000,000, Apply. It tests each row, not the bar's total. Compare with the same filter on the Data page.
- [ ] Charts you already checked: open one or two saved ones. Without a filter their numbers are the same as before. Right-click a bar ▸ Keep only this still works, and now shows as a chip in the Filters box.

## New since the morning build of 28 December (build 52188564906)
- [ ] SQL editor: paste a long query on one line, press Tidy / Format. SELECT, FROM, WHERE and so on are on lines of their own, and Run gives the same result as before.
- [ ] SQL editor: leave out a closing bracket or quote and press Tidy / Format. The query stays as it was, and a message says which one is open.

## Changed since you did the first half (build 52119013936): look at these again
**Everything you already ticked stays ticked.** Only these parts changed. Use the new build for the rest of the list.
Projects you saved in build 52119013936 still open.

- [ ] The gear opens Settings at once. Display has the zoom; Tools & help has Assistant, Python packages and Design kit.
- [ ] Top right shows one mode (Author or Viewer) and one icon (sun or moon). A click on each changes it.
- [ ] Projects ▾ ▸ Save a viewer copy of the project: the window says the copy holds no data; the copy opens in Viewer mode.
- [ ] **The table on screen.** It could now and then show values of the page before. Sort, filter and page through a table, and compare a few cells with an Excel export. If a cell on screen looked wrong in the first half, look at it again.
- [ ] Visuals ▸ + New Visual opens the ordinary chart builder. **More charts…** there opens the design gallery.
- [ ] Design gallery: the panel at the left is not cut at its right edge.
- [ ] Design "Value ridges": the top of the tallest ridge is whole. Look also at Rate bubbles, Bond timeline, the cash tide, Maturity wall, Limits on one line and District spikes with your own numbers: nothing is cut.

## The final build (Pivotry 0.2.0, MicroParquet 1.15.0): 10 minutes
Checks you already ticked in an earlier build need not be done again. Do these in the final build:

- [ ] Settings ▸ About shows **Pivotry 0.2.0** and **MicroParquet 1.15.0**.
- [ ] MicroParquet: copy the `portable_data` folder of version 1.14.0 beside the new app and start it. It starts, and your settings, schemas and rule files are there.
- [ ] MicroParquet: open a project of 1.14.0. It is refused with a plain message, and the old file is unchanged.
- [ ] Two CSV files with the same name in two folders, both opened with "Heal broken lines": each shows its own rows and total.
- [ ] Copy a whole project folder, change a number in the copy's CSV, open the copy's project and Refresh: the total is the copy's.
- [ ] Copy cells with an account number such as 00123 and a 17-digit one from Excel, then Paste clipboard: every digit stays.
- [ ] Export a Parquet file with decimal amounts to Excel and add them up with SUM: the total is the app's.
- [ ] Filter "Contains" with a bracket or a dot, for example `(FDR)`: only rows with exactly that text stay.
- [ ] In a project saved with the final build: save, close, open again. Everything is there.

## New since your last build (run 51839135584): check these first
Do them in Pivotry. Do the first one and the last two in MicroParquet too. Start new projects: ones saved in that build will not open.

- [ ] **Large file.** Open your biggest file as Parquet (1 million rows or more). The row count and total are the same as from the CSV. Export to CSV and check the total again.
- [ ] **Old large exports.** If you exported large Parquet files with an earlier MicroParquet, compare their totals with the source. That version could repeat some rows and miss others.
- [ ] **Units.** Status bar ▸ Units: switch Crore, Lakh, Million. Currency…: type one and see it on screen and in an export.
- [ ] **SQL and Python editors.** Save, Rename and Delete a saved query. Send a result to a table, pivot and chart. (Python: part 10.)
- [ ] **SQL totals.** In the SQL editor run `SELECT Branch, SUM(Balance) AS Total FROM self GROUP BY Branch HAVING SUM(Balance) > 1000000 ORDER BY SUM(Balance) DESC` (use your own column names and a limit that drops some branches). Only branches above the limit show, largest first, and each total matches a pivot.
- [ ] **Old SQL results.** If you used HAVING or ORDER BY on a total in an earlier MicroParquet (1.6.0 to 1.14.0), run it again and compare. It could give wrong rows without saying so.
- [ ] **11 new charts, recipes and ready-made designs:** the section "More charts".
- [ ] **Split into master tables:** that section.
- [ ] **Changed windows.** Group By, Calculated Column, Chart and Pivot table open centred and show a preview.
- [ ] **MicroParquet, old menus gone.** Find the banking tools under Data ▸ Analyse and run one you use every month.
- [ ] **Help.** Ask AI: ask how to do two things. The menus it names are there.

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
- [ ] In a project, close the table of a chart: the chart says so. Reopen brings the table back.
- [ ] Pop out: the chart opens in its own window. Drag it to a second screen. Close it: the chart comes back.
- [ ] KPIs: + KPI from a column, and + New KPI card with your measure. The rate card ends in %.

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
- [ ] SQL editor and Python editor: + New, type a name, Save, Rename, Delete. None of them needs a run.
- [ ] Open a CSV and type a nickname in Columns and types. In the SQL editor of another table: `SELECT * FROM nickname`.

## Colourful palette and everyday charts
- [ ] Visuals Studio ▸ Format ▸ Colour Palette ▸ Colourful, on a column chart, a line and a donut. Undo brings the usual colours back.
- [ ] A line chart: Line Shape ▸ Smooth, then Stepped. Take the dots off. A column chart: Rounded bar ends. A donut: Pie, then Half donut.
- [ ] More charts… ▸ Designs ▸ Everyday charts: open three on your own table, and try the look Colourful.
- [ ] Export a smooth line, a pie and a half donut to Excel and PowerPoint. The numbers match, and the note says what the file can't draw.
- [ ] Open a project saved with the released version. It looks as before.

## Protected viewer file
- [ ] Dashboard with a chart of several levels and a filter: Projects ▾ ▸ Save a protected viewer file… Press Check contents and size: the size shows. Save it.
- [ ] Tick a page with customer names in a level: the window warns before saving.
- [ ] Open the file (Projects ▾ ▸ Open project…) with a wrong password: it asks again and your project stays open. With the right one: only the pages, no Author button.
- [ ] Go down two levels and back up, and change the filter. The numbers match the author's project.
- [ ] Save one with exports ticked and one without: the Export menu shows only in the first.
- [ ] A page with a list slicer and a date slicer: both work in the file. A slicer of amounts is greyed in the save window and stays as set.
- [ ] Open the file on another PC that has none of the data.

## Project with its data
- [ ] Open a project with two or more data files: Projects ▾ ▸ Save project with its data… The files and sizes are listed. Save it.
- [ ] Copy the file to another PC without the data (or rename your data folder). Open it: wrong password asks again; the right one opens every tab in Author mode with the same totals.
- [ ] Change something there, press Save, close and open again: the change is there.
- [ ] Try your largest file on the office laptop: note how long the save and the opening take.
- [ ] After closing the project, `temp_scratch` in the app's data folder holds no `project_…` folder.
- [ ] A table with a masked column: the save window warns.

## Slicers
- [ ] Dashboard ▸ + Slicer Card: make a List of regions, a Range of balances and a Range of dates. Pick values; every card of the page follows.
- [ ] Set the date slicer to end in an earlier month: a closing balance card shows that month's closing figure, the same as your pivot.
- [ ] Switch to Viewer mode, then Present: the slicers still work and the page can't be changed.
- [ ] Save a bookmark with picks, clear them, apply the bookmark.
- [ ] Export to HTML and open it: the list works, the range is written at the top.
- [ ] Open a project saved with the released version. Its filters are as before.

## 9. MicroParquet
- [ ] Parts 1, 2 and 5 again. Money shows in Crore.
- [ ] Data ▸ Analyse: run the maturity ladder and one report you know. Compare with last month's own figures.
- [ ] PDF publication: import one table from your PDF.

## 10. Only if you use Python
- [ ] Without the Python pack, everything above works, and the Python editor says in one line what is missing.
- [ ] Unzip the Python pack into the data folder beside the app (`pivotry_data` or `portable_data`); it makes a folder `python` there. Python editor ▸ Run Script gives a result; a Python chart draws.
- [ ] Python editor: add two cells, run them with Shift+Enter, press Stop on a slow one (`import time; time.sleep(30)`), then Restart Python.
- [ ] Switch Script / Notebook at the top. In the notebook, send one cell's table to Table, Pivot and Chart, and a picture to a chart.
- [ ] Notebook ▸ Copy code to Script: only the code comes over, and Run Script gives the same result.
- [ ] Use a table's nickname in a Python cell: `nickname.head()`.
- [ ] Import one of your Jupyter notebooks (.ipynb); export one and open it in Jupyter.

## 11. A glance in the dark theme
- [ ] Press the sun at the top right (it turns into a moon) and click through the nine pages: nothing is unreadable.

Note anything odd with a full-screen picture (PrtScn) and the page's name.
