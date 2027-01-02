# Pivotry v0.4.0

Tables from the web, and a Refresh button on every page.

## Read this first: numbers that change

Old projects show these too, as soon as you open them here. If a report used one, make it again and compare.

| If you have this | 0.3.0 showed | Now |
|---|---|---|
| A calculated column, or SQL, that **divides by zero** | "inf", and totals and averages over that column were "inf" too | A blank, and totals and averages leave that row out |
| SQL: the **SUM of a group with only blanks** | 0 | A blank |
| **Bins with very small edges**, such as 0.001 and 0.002 | The same label for both, so a pivot put them together | A label for each |

The order of some labels was wrong too: "< 8" could come after "8 – 9", and months kept as text were not in time order. The numbers beside them were right.

## New

- **From web.** Home ▸ From web: give the address of a page, pick one of its tables and import it. An update can replace the rows, add new ones and correct changed ones, or keep a copy of each day. If the page no longer fits, your table stays as it was and the message says why.
- **Refresh and Refresh all** are at the top of every page. Refresh works the open page out again. Refresh all reads every file again, fetches the web tables, and names in a window whatever it could not update.
- **Pivots and joined tables follow their source.** After you change a step of the source table, Refresh turns blue. Press it, and the pivot, or the joined, appended or summarised table, is made again.
- **More steps can be edited.** Bin / Bucket, Index, Duplicate, Window / Rank, Split, Keep rows and Unpivot open filled in and are saved in place.
- **Recovery after a crash.** While work is unsaved, a copy is kept about once a minute. If the app stops, the next start offers it. It never writes over your own project file.
- **Send to Slides** on the KPI cards page.
- **PDF publication:** the recipe for bank-wise remittance reads the layout used since December 2026.

## Changed words

- A weighted average measure now says "Rate on the last date" or "Rate over every date". The numbers are the same.
- A message about a wrong column type says "text" or "a number".

## When the app goes online

Only when you press Load, Update or Refresh all, or Refresh on a table from the web. Your data is never sent. The app does not sign in to websites, and it does not try to get round one that refuses.

## Before you update

- Projects and macros of version 0.3.0 open here with nothing lost. The project format is the same.
- A project saved with its data (`.pvfull`) that holds a table from the web **does not open in 0.3.0**. Update every PC that shares it.
- Keep your `pivotry_data` folder. The Python pack you have still works.

## Known limits

- From web reads only the rows the page shows, and no page behind a sign-in. Some pages need Microsoft Edge or Google Chrome on the PC; your IT may have blocked that use.
- Check the website's terms before you use its data in a report.
- A recovery copy holds your steps and pages, not the data. Excel sheets, pasted tables and query results are not in it. A project saved with its data has no recovery copy, so save it often.
- The step that fetches a web table is not shown among the table's steps.
- **A forgotten password can't be recovered**, and the file can't be opened without it.
- In a dashboard saved as a web page (HTML), a range slicer stays as you set it. Slicers can't be put on slides.
- The program is not signed. Windows SmartScreen may warn on the first start, and some offices block it.
- A split into master tables can't be changed afterwards; make it again.

## Download

- **Windows 10/11 (x64):** `Pivotry-Windows-x64-Portable.zip`. Unzip it into a new folder and run `pivotry.exe`.
- **macOS (Apple Silicon):** `Pivotry-macOS-AppleSilicon-App.zip`. Right-click ▸ Open the first time.
- **Python features only (Windows):** `Pivotry-Python-Pack-win64.zip`. Unzip it into `pivotry_data`; it makes a folder `python` there. Statistics: `Pivotry-Python-Statistics-Addon-win64.zip`.
