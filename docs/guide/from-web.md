# From web: tables of a web page

## 1. What it does

You give the address of a web page. The app loads it, lists every table on it, and shows the first rows of the one you pick. Import keeps that table as a file and opens it like any other. Later, Update or Refresh reads the same page again.

## 2. When to use it

- Exchange rates, yields, reserves or prices that a website shows in a table and changes from time to time.
- A link straight to a CSV, JSON or Excel (.xlsx) file.

Use "PDF publication" on Home for a PDF.

## 3. How to use it

1. Home ▸ "From web".
2. Paste the address and press Load.
3. Pick a table at the left. Check its first rows, the number of heading rows, and how the page writes numbers (1,234.56 or 1.234,56).
4. Choose what an update does:
   - **Show what the page shows then**: the old rows go.
   - **Keep old rows, add new ones, correct changed ones**: tick the columns that tell one row from another, such as the date, or the date and the currency.
   - **Keep a copy from every day, with the date**: each day's table is added, with a column "Fetched on". A second update on one day replaces that day's rows.
5. Check the name and the folder, then press Import.

To update: open the table and press Refresh on the Data page, or Refresh all on any page (it names every table it could not update). Or Home ▸ "From web" ▸ "My web tables" ▸ Update, or Update all.

## 4. Example

A rates page shows EUR 133.27 and JPY 0.7707. You import it with "Keep old rows…" and tick Currency. Next week it shows EUR 126.50 and a new row for GBP. After Update the table has three rows, EUR is 126.50, and the message says "1 added, 1 value changed". "Changed values" opens the list of old and new values.

## 5. Pages built by scripts

Some pages are empty when they arrive and fill their tables in with JavaScript. When a page has no table, the app opens it out of sight in the Microsoft Edge or Google Chrome on your computer and reads the finished page. It uses an empty profile: none of your sign-ins, history or cookies. If a page has tables but the one you want is missing, tick "Read it through the browser" and press Load again.

If IT has turned this use of the browser off, these pages can't be read. Ordinary pages still can.

## 6. What it refuses and why

- A page behind a sign-in. The app never asks for a password or sends one.
- A page whose website refuses. The app doesn't try to get round it.
- An update when the table is gone, a column is missing, or a number column now has words in it. The saved table stays as it was, and the message says why.
- "Keep old rows" when two rows have the same values in the ticked columns.

## 7. Limits

- Only what the page shows is read. If a table shows 20 rows and a "Next" button, you get 20 rows.
- A picture or a chart is not a table.
- The app updates only when you ask. There is no timetable.
- The address is kept in a small file beside the table (`<Name>.web.json`). Move the two together.
- In a project saved with its data, Refresh all fetches the tables from the web too. Save the project to keep what was fetched.
- Check the website's terms before you use its data in a report.
