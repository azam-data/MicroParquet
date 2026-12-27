# Filter

## 1. What it does

Keeps or removes rows that meet one or more conditions (equals, greater than, between, contains, in a list, is blank and so on), joined by "and" or "or". Rows are never changed, only kept or dropped, and the control total shows what was removed.

## 2. When to use it

- Cut a deposit extract to one product, branch or currency.
- Remove closed accounts or test rows before reporting.
- Open a filtered view in its own tab.

## 3. Before you start

- Open the tab. Know whether you want to keep the rows that match, or delete them.
- Dates in conditions are typed like the column (YYYY-MM-DD works for Date columns).

## 4. Columns you need

| Column role | Required? | Type the app needs | Example values | Notes |
| --- | --- | --- | --- | --- |
| Column to test | Yes | Any column | Brancd, Balance | Account numbers with leading zeros stay text: use text values such as 0034. |
| Condition | Yes | Choice | equals, >, between, contains, is in list, is blank | A blank value never matches a comparison. |
| Value | Yes (not for blank tests) | Text, number or date | DHK, 1500 | between needs both ends. For equals, does not equal, is in list and is not in list you pick the values from the column's own list (see step 3). |
| Join of conditions | Yes | all (and) / any (or) | all conditions (and) |  |
| Keep or delete | Yes | Choice | Keep matching rows |  |

## 5. Step by step

1. Open the tab and choose Data ▸ Rows & Columns ▸ "Filter rows…" (or Ctrl+K: "filter"). The same button edits the tab's first filter.
2. In "Filter rows" choose "Rows must meet": "all conditions (and)" or "any condition (or)".
3. Pick a column, a condition and a value; click "+ Add condition" for more. For "equals", "does not equal", "is in list" and "is not in list" the value box is a picker: click "pick values" (or "3 of 42 selected") and tick the values from the column's own list, with the number of rows of each, counted over the whole tab as it stands before this filter. Use "Search values", "Select all listed" (the values on the list, or the search results, not the ones left off it) and "Clear"; "(blank)" is an entry of its own and adds the blank rows. One value stores "equals", several store "is in list" ("is not in list" when you started from "does not equal"). A value with a comma in it, such as "Khulna, West", is one value. A column with more than 1,000 values lists the 1,000 most frequent with the note "Showing 1,000 of N; search to find others"; the search looks through all of them.
4. Choose "Keep matching rows" or "Delete matching rows".
5. Click "Apply to current tab", or "Open filtered view in new tab".
6. To change it later, click the filter chip above the table, or Edit on the step, then "Save filter". "Remove this condition" takes one condition out; removing the last one removes the filter.
7. **A Date or Datetime column also has "By".** It is Date (the dates themselves, as before), Year, Month-Year, Year-Quarter, Month, Quarter or Day name. "By" shows for every condition (equals, does not equal, is in list, is not in list, >, ≥, <, ≤ and between) and stays when you change the condition. For a list you tick the part's values ("Fri", "Sat"); for >, ≥, <, ≤ and between you type the limit (Aug 2025, 2025, Q2, Wed) or choose it with the "▾" list, which shows the part's own values in order. See also [Date grouping](date-grouping.md) and, for the chart's own filters ("Filters on this chart"), [Chart](chart.md).

8. **Lookup and Calendar fields** (in a project that has a model). The column list also shows the fields of the tab's links ("Branch master › Region") and of the shared calendar ("Calendar › Month-Year"). The value picker lists the lookup's own values, and "(no match)" (a data key with no lookup row), "(blank key)" and "(blank)" can be ticked like any value. The filter keeps the data rows whose key's lookup row matches; nothing flows back to the lookup tab. Outside the project such a filter is refused: "This step uses the model of a project (link 'Accounts → Branch master'). Open the project to run it." See [Links between tabs](model-links.md).

![The By choice of a date condition](img/filter-by-choice.png)

## 6. What you get

The same columns with fewer rows. Conditions on rows whose value is blank are "unknown": "Keep matching" drops those rows and "Delete matching" keeps them. The exception is "is not in list" (typed or picked): a blank row (empty text, spaces or nothing) is not in the list, so it stays unless "(blank)" is ticked. Numbers are compared in the column's own type, so 17-digit account numbers and amounts stay exact. The status bar shows the new row count and the control total.

**Comparing by a date part** uses the part's order, never its text: Year and Month number as numbers; Month-Year and Year-Quarter by time (Dec 2025 comes before Jan 2026); Month, Quarter and Day name by the Calendar order (Day name from the week start in Settings ▸ Calendar); Date by date. So "Year ≥ 2025" keeps 2025 and 2026; "Month-Year ≥ Aug 2025 and ≤ Jan 2026" keeps exactly Aug 2025 to Jan 2026 across the year change; "Month < Apr" keeps Jan to Mar of every year; "Day name ≥ Wed" with a Saturday week keeps Wed, Thu and Fri. A blank date never matches =, ≠, >, ≥, <, ≤, between or in list. As for every column, "is not in list" keeps the rows with no date unless "(blank)" is ticked.

## 7. Check your result

- Rows kept + rows deleted = the original row count: filter with "Keep matching", then with "Delete matching" and add the two counts, or read the removed amount in the control-total comparison.
- The pinned control column's sum before and after shows how much balance the filter removed.

## 8. Worked example

Input: five loans, one with a blank balance.

| Actnum | Brancd | Balance |
| --- | --- | ---: |
| 0012 | DHK | 1,000.00 |
| 0034 | DHK | 2,500.00 |
| 12 | CTG | 5,000.00 |
| 0099 | CTG | (blank) |
| 0100 | DHK | 8,000.00 |

Test: `guide_filter`

Output: Branch equals DHK and balance greater than 1,500, keep matching: the 1,000 loan fails the balance test and the other branch fails the branch test.

| Actnum | Brancd | Balance |
| --- | --- | ---: |
| 0034 | DHK | 2,500.00 |
| 0100 | DHK | 8,000.00 |

Test: `guide_filter`

## 9. Common messages and fixes

- "X: pick at least one value." The condition has no value yet: open the picker and tick one, or choose "(blank)".
- "'abc' is not a number for numeric column 'Rate'." A picked value must fit the column's type: numbers and dates (YYYY-MM-DD) are matched as typed values, not as text, so 9.50 matches 9.5.
- "Add at least one condition." / "{column}: enter a value." / "{column}: enter the upper limit of the range." Fill the missing field.
- "Pick a column." Choose a column for each condition.
- A filter step that turns red after you delete or rename a column it uses: restore the column or edit the filter.
- "'13/2026' is not a Month-Year. Write it like Aug 2026." A value that is not a value of the part is refused in words (Year as four digits, Quarter as Q1 to Q4, Day name as Fri or Friday). Apply stays off until it is fixed.
- "'Jan 2026' comes after 'Aug 2025'. Write the earlier one first." For between.
- A Week of year or fiscal part (stored by an old file or by Show rows) takes =, ≠, in list and not in list by its label and refuses >, ≥, < and ≤; contains, starts with and ends with are refused for every part.

## 10. Limits and assumptions

- Conditions compare a column with a value; to compare two columns use a Conditional column first.
- The Python export does not follow a filter on a lookup or Calendar field: "Python export can't follow links between tabs yet. Use the Join tool to copy the column, or export the result tab."
- Text comparisons are exact apart from the "contains", "starts with" and "ends with" tests.
