# Pivot table (Rows, Columns, Values, Filters)

## 1. What it does

Summarises a table the way Excel's pivot does: the Rows you pick go down the side, the Columns across the top, and each Values field is added up (or counted, averaged, weighted and so on) in every cell, with row totals, column totals and a grand total. It turns an account-level extract into the ALCO tables: balance by bucket and bank, weighted average rate by product, share of each bucket in the book.

## 2. When to use it

- Balance by maturity bucket and bank (the SLP or LCR table).
- Weighted average deposit cost or lending yield by product or branch.
- Number of accounts and distinct customers by segment.
- Each bucket's share of the book (% of row, column or grand total).

## 3. Before you start

- Open the extract and add the steps that prepare it (types, Maturity bucketer, Rate profile, Filter).
- Amounts and rates must be numbers (Columns and types). Rates are in percent.
- Pin the control column (Balance) in the status bar if you want rates to default to a weighted average.

## 4. Columns you need

| Column role | Required? | Type the app needs | Example values | Notes |
| --- | --- | --- | --- | --- |
| Rows fields | At least one of Rows or Columns | Any column | Maturity_Bucket, Branch | Numbers and dates keep their order (9 before 10; January before February); text keeps its natural order, so 02. comes before 10. and Zone 2 before Zone 10. |
| Columns fields | See Rows | Any column | Bank, Currency | A field is in Rows or in Columns, not both. At most 500 columns. |
| Values fields | Yes | Number for Sum, Average, Min, Max, W.Avg; any column for Count and Count distinct | Balance, Int Rate, Account No | Each Values field has its own aggregation. W.Avg needs a number weight column (usually Balance). |
| Filters fields | No | Any column | Deposit Type = FDR | Tick the values to keep; the pivot uses only those rows. |
| Totals, Show values as, Scale | No | Choices in the dialog | Row totals, % of row total, Crore | % needs Sum or Count values. |

## 5. Step by step

1. Open the table. Go to **Pivot Studio** and press **+ New Pivot** (or press Ctrl+K and type "pivot"; Data ▸ Transform ▸ Group By does the same).
2. The fields are in the panel on the right. Drag one into **Rows**, **Columns**, **Values** or **Filters**, or point at it and press R, C, F or V. A date column also offers its parts (Year, Quarter, Month-Year, Day name …); see [Date grouping](date-grouping.md). A part cannot go in Values. Drag the panel's left edge to make it narrower or wider; a double-click on the edge brings back the normal width.
3. Click a value chip for **Value Settings**: the calculation (Sum, Count, Count distinct, Average, Min, Max or W.Avg with its weight column), **Show Values As**, **Scale Unit** and decimals.
4. Click a Rows or Columns chip to set its order: **Ascending** or **Descending** at the top, then what it goes by: its name, a value (Rows only), one of your [sort lists](custom-sort-lists.md), or Tenor, Calendar or Ranges. Click a Filters chip to tick the values to keep. Rows not ticked are left out before anything is added up.
5. Under **Options**: row totals, column totals, subtotals (two Rows fields or more) and a blank line after each group.
6. Above the table: **Compact**, **Outline** or **Tabular** layout ([Nested layout](pivot-nested.md)), totals at the top or bottom, Expand / Collapse All, Repeat Labels, Data Bars, Heatmap and Sparklines. With one field in Rows the three layouts look the same; they differ from the second field on. Columns are as wide as their contents; drag a heading's edge to widen one. The older pivot window can also be [popped out](pivot-popout.md).

In that older window (right-click a pivot's tab, **Re-run with changes**) a date column has a **Date parts** line with "Add to Rows", "Add to Columns" and "Add to Filters". In a project, the aggregation box also has the group **Measures ›**, and a lookup field lists "(no match)" for keys the lookup does not have.
7. Double-click a cell to open the rows behind it. **Export** writes Excel, CSV, Parquet, PDF or PowerPoint. **Send to Dashboard**, **Send to Report**, **Send to Slides** and **Promote to Chart** reuse the pivot.
8. In a project that has a model, the field list also shows linked tables, calendar fields and **Measures** (see [Links between tabs](model-links.md), [Time intelligence](time-intelligence.md) and [Measures and ratios](measures-and-ratios.md)).

## 6. What you get

A table with the Rows fields as label columns (one column per field), then one value column for each column label (and each Values field: "Islami | Sum of Balance" when there are several), then the Total columns when Row totals is ticked, and a last "Grand total" row when Column totals is ticked. With Subtotals each outer label has a line "A Total". Blank labels show as "(blank)" and come last. Totals are worked out from the data, not added up from the cells, so an average, a weighted average, a minimum or a distinct count has a true total. A W.Avg cell is blank when the weights in it have both signs (a rate of +1,000 and −999 is not meaningful); the status bar counts such cells. Counts are whole numbers. With "% of …" each cell is the share in percent (2 decimals).

## 7. Check your result

- The Grand total of Sum of Balance equals the sum of the balance column of the tab before the pivot (the control total).
- The row totals add up to the Total column's grand total; the column totals add up to it too.
- With "% of row total" each row's cells add up to 100.00 (rounding ±0.01).
- A filtered pivot's grand total is the sum of the rows kept: compare with a Filter on the same values.
- The Grand total and subtotal rows are marked as total rows. The summary row, the status-bar control total (shown in the control column's own unit with thousands separators, for example "44,940.64 Cr"), the Chart tab and the column inspector count only the other rows, so nothing is added twice: with 13 Term Period rows and a Grand total the summary Count is 13 and the Sum and the control total equal the Grand total. The "Rows" count in the status bar is still every row of the table, totals included. An Excel or PDF export keeps the pivot's own Grand total row and adds no extra totals row. The total rows are recognised by their labels (a subtotal or the Grand total leaves the last Rows label empty; with one Rows field the Grand total is the label "Grand total"), and they stay recognised through the steps that keep the Rows columns and the rows: Sort, Filter, Calc column, Conditional column, Rate profile, Normalise names, Clean line breaks, a rename or type change of another column, and a column selection that keeps the Rows columns (a rename of a Rows column is followed). A step that reshapes the rows (another Pivot or Group, SQL, a banking tool such as the FTP, duration or provision steps) or rewrites a Rows column stops the recognition; the status bar and the line above the summary row then say "Pivot totals may be included in these totals" in the warning colour, because the subtotals and the Grand total may be counted twice. A new Pivot step after it starts afresh.

## 8. Worked example

Input: seven deposits by bucket and bank.

| Bucket | Bank | Balance | Rate |
| --- | --- | ---: | ---: |
| 02. 2–7 Days | Conventional | 100.00 | 5.00 |
| 10. 3–5 Years | Islami | 300.00 | 9.00 |
| 04. 1–3 Months | Conventional | 200.00 | 6.00 |
| 02. 2–7 Days | Islami | 50.00 | 8.00 |
| 04. 1–3 Months | Islami | 150.00 | 7.00 |
| 10. 3–5 Years | Conventional | 400.00 | 10.00 |
| 02. 2–7 Days | Conventional | 100.00 | 7.00 |

Test: `guide_pivot`

Rows = Bucket, Columns = Bank, Values = Sum of Balance. The buckets are in time order (02, 04, 10), not by size, although 10 is the largest. The Grand total row equals the column sums and the overall sum, 1,300.

| Bucket | Conventional | Islami | Total |
| --- | ---: | ---: | ---: |
| 02. 2–7 Days | 200.00 | 50.00 | 250.00 |
| 04. 1–3 Months | 200.00 | 150.00 | 350.00 |
| 10. 3–5 Years | 400.00 | 300.00 | 700.00 |
| Grand total | 800.00 | 500.00 | 1,300.00 |

Test: `guide_pivot`

The same pivot shown as % of row total: every bucket's cells add up to 100.00.

| Bucket | Conventional | Islami | Total |
| --- | ---: | ---: | ---: |
| 02. 2–7 Days | 80.00 | 20.00 | 100.00 |
| 04. 1–3 Months | 57.14 | 42.86 | 100.00 |
| 10. 3–5 Years | 57.14 | 42.86 | 100.00 |
| Grand total | 61.54 | 38.46 | 100.00 |

Test: `guide_pivot`

Values = W.Avg of Rate by Balance: in 02 / Conventional the two deposits (100 at 5% and 100 at 7%) give 6.00; the totals are weighted too, not averages of the cells.

| Bucket | Conventional | Islami | Total |
| --- | ---: | ---: | ---: |
| 02. 2–7 Days | 6.00 | 8.00 | 6.40 |
| 04. 1–3 Months | 6.00 | 7.00 | 6.43 |
| 10. 3–5 Years | 10.00 | 9.00 | 9.57 |
| Grand total | 8.00 | 8.30 | 8.12 |

Test: `guide_pivot`

## 9. Common messages and fixes

- "Pivot: add at least one field to Values (for example Sum of Balance)." Drag a field into Values.
- "Pivot: add a field to Rows or to Columns." Drag a field into Rows or Columns.
- "Pivot: 'Sum of Balance' needs a number column, but 'Balance' is text. Set it to a number in the schema (or with Set to Number), or use Count or Count distinct." Fix the column type, or change the aggregation.
- "Pivot: 'W.Avg of Rate by Balance' needs a weight column." Choose the weight after "by".
- "Pivot: 'X' is used twice in Rows and Columns." Use each field once.
- "Pivot: 'Average of Balance' cannot be shown as a share (% of grand total): parts of an average do not add up to its total. Use Sum or Count, or choose No calculation."
- "Pivot: N columns is too many (the most is 500)." / "N rows is too many (the most is 200,000)." Remove a field from Columns or Rows, or filter first.
- "Pivot: column 'X' (in Rows) was not found." A step before the pivot dropped or renamed it; pick another field.
- "Pivot: 'Sort by value' points to a value field that is no longer there." Choose Sort rows again.
- "Nothing ticked. Tick at least one value, or tick All." in a Filters picker: the pivot is not changed until one value is ticked.
- "Pivot totals may be included in these totals" (warning, status bar and above the summary row): a step after the pivot changed its rows, so its Grand total and subtotal rows are counted in the Rows count, the control total, the summary row, the chart and the statistics. Put the SQL or Group before the pivot, or read the totals from the pivot itself.

## 10. Limits and assumptions

- The Python export does not translate Pivot steps (it stops with a clear message); run them in MicroParquet or with a macro. A pivot that uses a lookup field, a Calendar field or a measure is refused in the same words as any step that needs the model: "Python export can't follow links between tabs yet. Use the Join tool to copy the column, or export the result tab."
- A lookup field, a Calendar field or a measure needs the project's model: outside the project the step is refused with "This step uses the model of a project (link 'Accounts → Branch master'). Open the project to run it."
- **Show rows** is greyed on the number of a named measure ("This number combines several filtered series. Use Show rows on a column value instead."); on a plain, time or lookup-field value it works as above.
- Older "Group/Pivot" steps from earlier macros still load and run exactly as before; Edit on one opens "Group and summarise". It has a "Convert to new pivot…" button: it first lists the output columns whose names will change (for example `Total_Balance` → `Sum of Balance`) and what else changes (a Top-N limit is dropped; the new pivot adds no total row or column until you switch them on with Edit pivot), and converts the step in place only when you click "Convert". "Back" changes nothing. Later steps or macros that use the old column names must be changed to the new ones. A step that mixes "% of total" metrics with other metrics, or has two metrics that are the same calculation, cannot be converted and the button says why.
- Scale sets the display format of the value columns when the tab is made; a column that appears later (a new bank) follows the format of the others after the next refresh, and is shown in the View scale until then.
- At most 2,000 values are listed in a Filters checklist; type in the search box to find others.
- **Show rows.** In a pivot tab, double-click a value cell (grand total and subtotals too), or right-click it and choose "Show rows": a new tab opens with the rows behind the cell (every row and column field of the cell, date parts included, and the pivot's own filters). It works when later steps keep the row fields (a sort, a filter, a new column); if one renames, drops or rewrites a row field, or groups or pivots again, the menu item is greyed with the reason. See [Drill-down](drill-down.md).

Phase 10: a pivot tab can be put on a [dashboard](dashboards.md) page. There its money columns show in Crore unless you choose another unit in "Unit for money columns" (Crore, Lakh, Million, Thousand or Absolute); counts and shares keep their own form. The unit is a setting of the item, not of the pivot.
