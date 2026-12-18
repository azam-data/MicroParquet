# Fix: Report studio "Column 'Balance' not found" while a pivot tab was open

- Cause: with no table chosen for the report ("Measures worked out on"), the measures ran on whichever tab was open. A pivot has no `Balance` column.
- Rule (owner, 18 Dec): automatic = the open tab if it is a data table with the measures' columns; else the first data table that has them. Never a pivot, a chart or an unavailable tab. A column that no open data table has is read through the model's links and does not count against a table.
- When no table fits, the report says "Pick the report's table under 'Measures worked out on'" instead of a column error.
- The choice in the report's settings reads "Automatic (...)" instead of "The open table (...)". A table the owner picks is used as it is.
- Test: `the_report_never_works_its_measures_out_on_a_pivot_or_a_table_without_their_columns` (fails without the fix).
