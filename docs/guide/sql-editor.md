# SQL editor

## 1. What it does

A full-screen editor (Data ▸ View ▸ "SQL Editor") where you write a query on the table of the active tab. The table is called `self`. Inside a project, every table linked in the Model can be read by its tab name too, for example `FROM "Branch master"` (double quotes when the name has spaces); a table that is not linked is not offered, and a missing one is refused in plain words. While you type, a box suggests keywords, table names and columns. "Run Query" shows the first rows on the right (the Result panel); a good query becomes a step ("SQL Query Transform") of the tab, or opens its result in a new tab. 

## 2. When to use it

- A grouping or join of columns that the Pivot and Calc column tools do not do in one go.
- A quick look: "SELECT * FROM self WHERE Balance > 1000000".
- A calculation you will repeat: the step is saved in the macro and in the Python script.

## 3. Before you start

- Open a file. The table you query is the tab as it stands after its steps.
- Column names with spaces go in double quotes: "Term Period".
- Know that the query reads the whole table, not just the page on screen.

## 4. Columns you need

| Column role | Required? | Type the app needs | Example values | Notes |
| --- | --- | --- | --- | --- |
| Columns named in the query | Yes | Any | Branch, Balance | A name that is not in the table stops the query with a message. |
| Amount columns you sum | No | Number | 1,234.50 | Text columns do not add up: set the type in Columns and types first. |

## 5. Step by step

1. Data ▸ View ▸ "SQL Editor" (or Ctrl+K: "Full-screen SQL editor"). The editor starts with the tab's last query.
2. Type or paste the query. It can have many lines. Snippets and the table's columns are under the editor (? Helper).
3. "▶ Run Query" (Ctrl+Enter) shows the result on the right, with the row count and the time.
4. "Save as Step" adds it as the next step of this tab; "Open Result in New Tab" opens the result in a new tab.
5. If the query is wrong, a red box on the right shows the message and no step is added.

**Panels and a window of its own**

- The buttons Saved code, ? Helper and Result at the top right show or hide each panel. The app remembers which ones you left open. Result opens by itself when you run the query.
- "Pop out" moves the editor to its own window, so you can look at the table beside it. "Dock back" (or closing that window) brings it back with your text.
- "Tidy / Format" puts each main part on its own line, with keywords and function names in capitals. Column names stay as typed.

**Saved code and nicknames**

- The list under "Saved code" has New, Save, Rename and Delete. Queries are kept in the project file.
- Give a table a nickname (Columns and types, or right-click the table ▸ Nickname…) and use it as the table's name in SQL. No link in the Model is needed.

## 6. What you get

A step "SQL Query Transform" in the Steps tab (or a new tab holding the result). The step can be turned off, moved, duplicated and deleted like any other, and is part of a saved macro and of the Python export. The editor keeps your text.

## 7. Check your result

- Compare the row count with what you expect: the status bar shows it.
- For a SUM, compare the total with the Summary row of the source tab.
- Open the step again in the Steps tab to read the query that ran.

## 8. Worked example

Input: five accounts.

| Branch | Product | Balance |
| --- | --- | ---: |
| DHK | TD | 500.00 |
| CTG | SB | 120.00 |
| DHK | SB | 80.00 |
| SYL | TD | 40.00 |
| CTG | TD | 300.00 |

Test: `guide_sql_editor`

Query: total of the term deposits by branch, largest first.

```sql
SELECT Branch, SUM(Balance) AS Total, COUNT(*) AS Accounts
FROM self
WHERE Product = 'TD'
GROUP BY Branch
ORDER BY Total DESC
```

| Branch | Total | Accounts |
| --- | ---: | ---: |
| DHK | 500.00 | 1 |
| CTG | 300.00 | 1 |
| SYL | 40.00 | 1 |

Test: `guide_sql_editor`

## 9. Common messages and fixes

- "The query was not added: …" with the message in the box: read it for the column or word that is wrong; a column that is not in the table is the usual cause.
- "Type a query first." The editor is empty.
- "Open a table first." The editor needs a tab to query.
- A name with spaces needs double quotes ("Term Period"), not single quotes.

## 10. Limits and assumptions

- A division by zero, and a SUM of only blank cells, give a blank. They do not give "inf" or 0.
- The query sees the table after the steps that run before it; a step you add later changes what a later query sees.
- Only the SQL that the built-in engine understands works (SELECT with WHERE, GROUP BY, ORDER BY, joins of columns of the same table, and common functions).
- The check builds the query on the table's columns; it does not read the data, so a value that fails at run time shows as a broken step.
