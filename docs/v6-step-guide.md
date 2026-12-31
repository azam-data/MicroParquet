# Step language guide

Made from the code by tests/v6_e1_step_language.rs (UPDATE_GOLDEN=1 rewrites it). Do not edit by hand.

```text
Every step is written Page.Command(Prev, …): Prev is the table the step before gives. Arguments come by their place first, then as name = value, in any order. Values: "text" (with \" and \n inside), numbers like 2, -0.5 or 2099558191.43 (no commas), true, false, none, lists [a, b] and records {name = value}. An argument with a default can be left out. off = true writes a step that is turned off. // starts a note.

Table.SelectColumns(Prev, cols)
Keeps only the listed columns, in the listed order.
  cols (list of columns; required): The columns to keep, in the order they will be shown. Every other column is removed.
Example: Table.SelectColumns(Prev, ["Branch", "Balance", "Int Rate"])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.

Table.RenameColumn(Prev, old_name, new_name)
Gives one column a new name.
  old_name (column; required): The column to rename.
  new_name (text; required): Its new name. It must not be the name of another column.
Example: Table.RenameColumn(Prev, "Brancd", "Branch")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Another column already has the new name.

Table.ToNumber(Prev, columns)
Reads text columns as numbers ("Set to Number").
  columns (list of columns; required): Text columns to read as numbers (Float64), with the rules of a number column in Columns and types.
Example: Table.ToNumber(Prev, ["Balance"])
Can stop with:
  - Set to Number: a column does not exist at this step.
  - A value is not a number: the step stops and names it instead of leaving it blank.

Table.FilterColumn(Prev, column, operator, value, keep_matching = true)
A filter with one condition (made by older versions; Table.Filter is the filter the app makes now).
  column (column; required): The column to test.
  operator (one of: Eq, NotEq, Gt, Gte, Lt, Lte, Contains, StartsWith, IsNull, IsNotNull, InList, NotInList; required): How to compare.
  value (text; required): The value to compare with (for InList, values split by commas). Empty for IsNull and IsNotNull.
  keep_matching (yes/no; default true): true keeps the rows that match; false deletes them.
Example: Table.FilterColumn(Prev, "Brancd", "NotEq", "XXX")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - The value does not fit the column's type (e.g. text for a number column).

Table.Filter(Prev, conditions, join = "And", keep_matching = true)
Keeps (or deletes) the rows that meet the conditions.
  conditions (list of records {column, op, value, value2, values, or_blank, part}; required): The conditions. op is one of Equals, NotEquals, Gt, Gte, Lt, Lte, Between, Contains, StartsWith, EndsWith, InList, NotInList, IsBlank, IsNotBlank. value2 is the upper end for Between; values is the list for InList and NotInList; part is a date part (or none).
  join (one of: And, Or; default "And"): And: a row must meet every condition. Or: any one.
  keep_matching (yes/no; default true): true keeps the matching rows; false deletes them. A row whose test is unknown (a blank compared with a value) never matches.
Example: Table.Filter(Prev, [{column = "Brancd", op = "InList", or_blank = false, part = none, value = "", value2 = "", values = ["DHK", "SYL"]}])
Can stop with:
  - Filter: column was not found. Pick it again in the filter editor.
  - A value does not fit the column's type, or a date is not YYYY-MM-DD.

Table.Sort(Prev, levels)
Sorts the rows by one or more columns. Blanks always go last; rows that tie keep their order.
  levels (list of records {column, descending, order}; required): The sort columns, first one first. order is Natural, Tenor or {List = {…}} (a sort list).
Example: Table.Sort(Prev, [{column = "Balance", descending = true, order = "Natural"}])
Can stop with:
  - Sort: column was not found. Pick it again in the sort editor.

Table.AddConditionalColumn(Prev, new_col, rules = …, fallback = …, output_as_float = false, blank_result = "FallThrough")
Adds a column whose value comes from if/then rules.
  new_col (text; required): The name of the new column.
  rules (list of records {col_name, op, compare_val, compare_is_col, values, output_val}; required): The rules, tried in order; the first that matches gives the value. op is one of Eq, NotEq, Gt, Gte, Lt, Lte, Contains, StartsWith, IsNull, IsNotNull, InList, NotInList.
  fallback (text; required): The value when no rule matches.
  output_as_float (yes/no; default false): true makes the new column a number column.
  blank_result (FallThrough or {Result = "text"}; default "FallThrough"): What a rule gives when a column it compares is blank: go on to the next rule, or this value.
Example: Table.AddConditionalColumn(Prev, "Is_Dormant", rules = [{col_name = "Acstat", compare_is_col = false, compare_val = "DMT", op = "Eq", output_val = "Y", values = []}], fallback = "N")
Can stop with:
  - Column was not found. Check the column chosen in this conditional column.
  - A number column is asked for but a value is not a number.

Table.AddMathColumn(Prev, new_col, left_col, op, right_val_or_col, right_is_col = false)
Adds a column worked out from a number column and a number or another column.
  new_col (text; required): The name of the new column.
  left_col (column; required): The number column on the left.
  op (one of: Add, Sub, Mul, Div; required): +, −, × or ÷.
  right_val_or_col (text; required): A number, or a column name when right_is_col is true.
  right_is_col (yes/no; default false): true when the right side is a column.
Example: Table.AddMathColumn(Prev, "Balance_Cr", "Balance", "Div", "10000000")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - The right side is not a number.
  - A column used is not a number column.

Text.NormaliseNames(Prev, source_col, new_col)
Adds a column with names written one way (case, spaces and legal endings like Ltd made the same).
  source_col (column; required): The text column with names.
  new_col (text; required): The name of the new column with the cleaned names.
Example: Text.NormaliseNames(Prev, "Acttit", "Acttit_Norm")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.

Text.CleanLineBreaks(Prev, columns = [], trim_all = false)
Replaces line breaks inside text values with one space and trims the values that had one.
  columns (list of columns; default []): The text columns to clean; [] means every text column.
  trim_all (yes/no; default false): true also trims the spaces at the ends of every text value.
Example: Text.CleanLineBreaks(Prev, ["Address"], trim_all = true)
Can stop with:
  - Clean line breaks: the column was not found. Choose the columns again.
  - Clean line breaks: a column is not text. Choose text columns only.

Table.Group(Prev, group_cols = …, aggs = …, pivot_col = none, sort_by_col = none, top_n = none)
Groups rows and adds totals (made by older versions; Table.Pivot is the pivot the app makes now).
  group_cols (list of columns; required): The columns to group by.
  aggs (list of records {target_col, func, weight_col, alias, format_spec}; required): The totals. func is one of Sum, Count, Mean, Min, Max, WeightedAvg, PctOfTotal; weight_col is the weight for WeightedAvg (or none).
  pivot_col (column or none; default none): A column whose values become columns.
  sort_by_col (column or none; default none): Sorts the result by this column, largest first.
  top_n (whole number or none; default none): Keeps only this many rows after sorting.
Example: Table.Group(Prev, group_cols = ["Branch"], aggs = [{alias = "Total_Balance", format_spec = {decimals = 2, fmt_type = "Auto"}, func = "Sum", target_col = "Balance", weight_col = none}])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - A weighted average has no weight column.

Table.Pivot(Prev, rows = [], columns = [], values = [], filters = [], row_totals = true, column_totals = true, subtotals = false, sort_by_value = none, field_orders = [], date_fields = [], model_fields = [], layout = "SideBySide", data_tab = "", display = {})
Makes a pivot table: rows, columns, values and filters, with totals.
  rows (list of columns; default []): The fields down the side.
  columns (list of columns; default []): The fields across the top.
  values (list of records {field, agg, weight_col, look}; default []): The numbers. agg is one of Sum, Count, CountDistinct, Average, Min, Max, WeightedAvg, Formula; weight_col is the weight (or none); look (optional) is {show_as, scale, decimals}: show_as is NoCalculation, PctOfRowTotal, PctOfColumnTotal or PctOfGrandTotal, scale is Global, Plain, Thousand, Lakh, Million, Crore or Billion.
  filters (list of records {field, values}; default []): Fields that limit the rows, each with the values kept.
  row_totals (yes/no; default true): Shows a total column at the right.
  column_totals (yes/no; default true): Shows a total row at the bottom.
  subtotals (yes/no; default false): Shows a subtotal after each group.
  sort_by_value (record {value_index, descending} or none; default none): Sorts the rows by one of the values.
  field_orders (list of records {field, order, descending}; default []): The sort order of each field (Natural, Tenor or a sort list); descending = true turns it round.
  date_fields (list of records; default []): Date parts used as fields.
  model_fields (list of records; default []): Columns of linked model tables used as fields.
  layout (SideBySide, Outline or {Nested = {blank_line_after_group}}; default "SideBySide"): Tabular (side by side), Outline or Compact (nested) rows; the numbers are the same.
  data_tab (text; default ""): The data tab the pivot was made on (its key in the project).
  display (record {totals_top, hide_repeats, data_bars, heatmap, sparklines, spark_field, collapsed}; default {}): What the Pivots page draws on the numbers: the total's place, repeated labels, data bars, heatmap, sparklines and folded groups.
Example: Table.Pivot(Prev, rows = ["Brancd"], values = [{agg = "Sum", field = "Balance", weight_col = none}])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - A value is a text column but its total needs numbers.
  - A weighted average has no weight column.

Table.Sql(Prev, query, tables = [])
Runs an SQL query on the table (Polars SQL).
  query (text; required): The SQL query. The table before is called self; another table is read by its nickname, or by its tab name when the Model links it (in double quotes when it has a space).
  tables (list of records {name, columns, own}; default []): The other tables the query reads, with the columns each had when the step was saved; own = true is the table's own nickname. A table that is gone or has lost a column stops the step.
Example: Table.Sql(Prev, "SELECT * FROM self ORDER BY Balance DESC")
Can stop with:
  - The query has a mistake: the message names it.
  - A table it reads is not in the Model, is called the same as another, or has lost a column.

Table.Python(Prev, script, tables = [])
Runs a Python script on the table with the Python pack (a separate process, Parquet in and out).
  script (text; required): The Python script. The table before is df; another table is its nickname, or pivotry.table("tab name") when the Model links it; hand back the result with pivotry.output(...), or leave it in df.
  tables (list of records {name, columns, own}; default []): The other tables the script reads, with the columns each had when the step was saved; own = true is the table's own nickname. A table that is gone or has lost a column stops the step.
Example: Table.Python(Prev, "df = df.filter(pl.col(\"Balance\") > 0)")
Can stop with:
  - Python is not installed or cannot start: the message says what to ask IT.
  - The script stops: the message names the line and the error.
  - The script runs longer than the time limit.

Table.SplitDate(Prev, column, parts, calendar = …, prefix = "")
Adds one column per date part (year, month, fiscal quarter …). A blank date gives blank parts.
  column (column; required): The date column.
  parts (list of: Year, Quarter, YearQuarter, Month, MonthNumber, MonthYear, WeekOfYear, WeekStarting, DayName, DayOfMonth, Date, FiscalYear, FiscalQuarter, FiscalMonth; required): The parts to add, one column each.
  calendar (record {fy_start_month, week_start}; required): The calendar the step was made with (the month the fiscal year starts, the first day of the week).
  prefix (text; default ""): The start of the new column names; "" uses the column's name.
Example: Table.SplitDate(Prev, "Open Date", ["Year", "FiscalYear"], calendar = {fy_start_month = 7, week_start = "Mon"})
Can stop with:
  - Split date: the column was not found.
  - Split date: tick at least one part.
  - Split date: a new column's name is already taken. Change the prefix.

Table.Round(Prev, column, places)
Rounds a number column to the nearest (half away from zero).
  column (column; required): The number column, rounded in place.
  places (whole number 0 to 6; required): Decimal places.
Example: Table.Round(Prev, "Balance", 2)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - The column is not a number column.

Table.RoundUp(Prev, column, places)
Rounds a number column away from zero.
  column (column; required): The number column, rounded in place.
  places (whole number 0 to 6; required): Decimal places.
Example: Table.RoundUp(Prev, "Balance", 0)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - The column is not a number column.

Table.RoundDown(Prev, column, places)
Rounds a number column toward zero.
  column (column; required): The number column, rounded in place.
  places (whole number 0 to 6; required): Decimal places.
Example: Table.RoundDown(Prev, "Balance", 0)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - The column is not a number column.

Text.Upper(Prev, columns = [])
Puts the text of the columns in capitals (Data ▸ Transform ▸ UPPERCASE).
  columns (list of columns; default []): The text columns to change in place; [] means every text column.
Example: Text.Upper(Prev, ["Counterparty"])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Uppercase: a column is not text. Pick text columns only.

Text.Lower(Prev, columns = [])
Puts the text of the columns in small letters.
  columns (list of columns; default []): The text columns to change in place; [] means every text column.
Example: Text.Lower(Prev, ["Email"])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Lowercase: a column is not text. Pick text columns only.

Table.Trim(Prev, columns = [])
Cuts the spaces at the ends of each value and makes every run of spaces, tabs or line breaks inside it one space (Data ▸ Transform ▸ Trim & Clean).
  columns (list of columns; default []): The text columns to clean in place; [] means every text column.
Example: Table.Trim(Prev, ["Counterparty", "Segment"])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Trim: a column is not text. Pick text columns only.

Table.AddColumn(Prev, new_col, formula)
Adds a column worked out from a formula on each row.
  new_col (text; required): The new column's name. The table must not have a column by that name.
  formula (text: an SQL expression; required): Worked out on each row, e.g. "(Rate_Pct - Cost_Of_Funds) * 100" or "CASE WHEN Balance > 0 THEN 'Asset' ELSE 'Liability' END". A column name with spaces goes in double quotes inside it.
Example: Table.AddColumn(Prev, "Spread_Bps", "(Rate_Pct - Cost_Of_Funds) * 100")
Can stop with:
  - Add column: the table already has a column by that name.
  - Add column: the formula could not be read.
  - Add column: the formula uses a column that is not in the table at this step, or mixes text and numbers.

Check.Total(Prev, column, expected, tolerance = 0.005)
Stops the steps when the column's total is not the expected one; otherwise the table goes on unchanged (Data ▸ Transform ▸ Check total).
  column (number column; required): The column to add up.
  expected (number; required): The total it must have, e.g. the control total of the source report.
  tolerance (number 0 or more; default 0.005): The difference allowed, either way.
Example: Check.Total(Prev, "Balance", 2099558191.43)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Check total: the column is not a number column.
  - Check total stopped the steps: the total is not the expected one.

Table.RemoveBlankRows(Prev)
Drops the rows where every cell is blank.
Example: Table.RemoveBlankRows(Prev)
Can stop with:
  - The table could not be read.

Table.Distinct(Prev, columns)
Keeps the first of each set of repeated rows.
  columns (list of columns; required): The columns that must all match for a row to be a repeat; [] compares whole rows.
Example: Table.Distinct(Prev, ["Account_ID"])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.

Table.KeepRows(Prev, keep, first, count)
Keeps the top rows, the bottom rows or a range of rows.
  keep (Top, Bottom or Range; required): Which rows to keep.
  first (whole number; required): For Range, the first row kept (the first row of the table is 1).
  count (whole number 1 or more; required): How many rows to keep.
Example: Table.KeepRows(Prev, "Top", 0, 100)
Can stop with:
  - Keep rows: the number of rows must be 1 or more.

Table.PromoteHeaders(Prev)
Uses the first row as the column names and drops it. A blank name becomes Column N; a repeated one gets a number.
Example: Table.PromoteHeaders(Prev)
Can stop with:
  - Use first row as headers: the table has no rows.

Table.Unpivot(Prev, columns, others)
Turns columns into Attribute and Value rows. Columns of different types become decimal numbers when all are numbers, else text.
  columns (list of columns; required): The columns to unpivot, or with others = true the columns to keep.
  others (true or false; required): true: unpivot every column except the listed ones.
Example: Table.Unpivot(Prev, ["Region"], true)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Unpivot: the table already has an Attribute or Value column.

Table.FillDown(Prev, column)
Fills each blank cell of a column with the value above it.
  column (column; required): The column whose blanks take the value above.
Example: Table.FillDown(Prev, "Branch")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.

Table.SetToDate(Prev, columns, order)
Reads text columns as dates. A value that is not a date stops the step.
  columns (list of text columns; required): The columns to read as dates.
  order (Dmy, Mdy or Iso; required): How the dates are written.
Example: Table.SetToDate(Prev, ["Open Date"], "Dmy")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Set to Date stopped: a value is not a date.

Table.ChangeType(Prev, columns, to)
Changes the type of columns: text, whole number, decimal number or date. A value that does not fit stops the step.
  columns (list of columns; required): The columns to change.
  to (Text, Whole, Decimal or Date; required): The new type. For a text date use Table.SetToDate, which says how the dates are written.
Example: Table.ChangeType(Prev, ["Term Months"], "Text")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Change type stopped: a value does not fit the new type, for example 2.5 as a whole number.

Table.SplitColumn(Prev, column, delimiter, parts)
Splits a text column into numbered columns. A value with more parts than columns stops the step.
  column (text column; required): The column to split.
  delimiter (text; required): The text to split at.
  parts (whole number 2 to 20; required): How many columns to make.
Example: Table.SplitColumn(Prev, "Code", "-", 3)
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Split Column stopped: a value has more parts than the columns.

Table.Bin(Prev, column, new_col, edges)
Adds a column that names the group each number falls in.
  column (number column; required): The column to put into groups.
  new_col (text; required): The new column's name.
  edges (list of numbers; required): Where one group ends and the next starts, smallest first.
Example: Table.Bin(Prev, "Rate", "Rate_Band", [6.0, 9.0])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Bin / Bucket: the edges must go from the smallest to the largest.

Table.AddIndex(Prev, new_col, start, step)
Adds a row number column.
  new_col (text; required): The new column's name.
  start (whole number; required): The first number.
  step (whole number; required): What each row adds.
Example: Table.AddIndex(Prev, "Row_Index", 1, 1)
Can stop with:
  - Index Column: the table already has a column by that name.

Table.DuplicateColumn(Prev, column, new_col)
Adds a copy of a column.
  column (column; required): The column to copy.
  new_col (text; required): The copy's name.
Example: Table.DuplicateColumn(Prev, "Balance", "Balance_Copy")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.

Table.Window(Prev, func, partition, order, new_col)
Ranks rows, or adds up a running total, within each group.
  func (Rank, RunningTotal or PercentRank; required): What to work out, largest order value first.
  partition (column or ""; required): Work it out separately for each value of this column; "" for the whole table.
  order (number or date column; required): The column that sets the order.
  new_col (text; required): The new column's name.
Example: Table.Window(Prev, "Rank", "Segment", "Balance", "Segment_Rank")
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - Window / Rank: a rate is not added up.

Bank.MaturityBucket(Prev, mat_col = …, cutoff_date = …, bucket_def = …, null_as_sight = …, new_col = …)
Adds a column with each row's maturity bucket.
  mat_col (column; required): The maturity date column.
  cutoff_date (date (YYYY-MM-DD); required): The date days to maturity are counted from.
  bucket_def (record {name, rules, overflow_label, overdue_label, null_sight_label, null_long_label}; required): The buckets: rules are {label, max_days}, in order.
  null_as_sight (yes/no; required): true puts a blank maturity in the sight bucket; false in the long bucket.
  new_col (text; required): The name of the new bucket column.
Example: Bank.MaturityBucket(Prev, mat_col = "Matdat", cutoff_date = "2026-06-30", bucket_def = {name = "Two buckets", null_long_label = "Long", null_sight_label = "Sight", overdue_label = "Overdue", overflow_label = "Over 1 Year", rules = [{label = "Up to 1 Year", max_days = 365}]}, null_as_sight = true, new_col = "Maturity_Bucket")
Can stop with:
  - The maturity column is not a date column.
  - The cutoff date is not YYYY-MM-DD.

Bank.RateBand(Prev, rate_col = …, band_def = …, new_col = …)
Puts a rate column into labelled bands ("09. 8%–9%").
  rate_col (column; required): The rate column (percent).
  band_def (record {name, mode, lower_inclusive, numbered}; required): The bands: mode is {Fixed = {start_pct, end_pct, step_pct}} or a list of edges.
  new_col (text; required): The name of the new band column.
Example: Bank.RateBand(Prev, rate_col = "Int Rate", band_def = {lower_inclusive = false, mode = {Fixed = {end_pct = 15.0, start_pct = 0.0, step_pct = 1.0}}, name = "1pt", numbered = true}, new_col = "Rate Band")
Can stop with:
  - The rate column is not a number column.

Bank.RateShock(Prev, bal_col = …, rate_col = …, mat_col = …, cutoff_date = …, shock_bps = …, side_col = …, reprice_col = …, beta_file = …, product_col = …, floor_pct = …)
Works out the change in net interest income (ΔNII) for a rate shock.
  bal_col (column; required): The balance column.
  rate_col (column; required): The rate column (percent).
  mat_col (column; required): The maturity date column.
  cutoff_date (date (YYYY-MM-DD); required): The date the step works from (YYYY-MM-DD).
  shock_bps (number; required): The rate shock in basis points.
  side_col (column or none; required): The asset/liability side column.
  reprice_col (column or none; required): The date a floating rate reprices.
  beta_file (text or none; required): A pass-through (beta) file in portable_data/betas, without .json.
  product_col (column or none; required): The product code column the beta file is read against.
  floor_pct (number or none; required): The shocked rate never goes below this (percent).
Example: Bank.RateShock(Prev, bal_col = "Balance", rate_col = "Int Rate", mat_col = "Matdat", cutoff_date = "2026-06-30", shock_bps = 200.0, side_col = "Side", reprice_col = none, beta_file = none, product_col = none, floor_pct = none)
Can stop with:
  - A column is missing or has the wrong type.
  - A side value is not Asset or Liability.

Bank.FtpCurve(Prev, opndat_col = …, matdat_col = …, bal_col = …, rate_col = …, curve = …, is_liability = …, interpolation = …, curve_mode = …, currency = …)
Gives each deal its funds transfer price (FTP) from a curve.
  opndat_col (column; required): The open date column.
  matdat_col (column; required): The maturity date column.
  bal_col (column; required): The balance column.
  rate_col (column; required): The rate column (percent).
  curve (list of records {tenor_days, ftp_rate}; required): The curve points typed in the step.
  is_liability (yes/no; required): true for deposits (liabilities).
  interpolation (one of: Linear, NextPointUp; required): How rates between curve points are read. Never guessed.
  curve_mode (Inline, or a record naming a stored curve; required): Which curve: the points above, a stored curve on a date, or each deal's curve by its open date.
  currency (text; required): The currency of the stored curves.
Example: Bank.FtpCurve(Prev, opndat_col = "Opndat", matdat_col = "Matdat", bal_col = "Balance", rate_col = "Int Rate", curve = [{ftp_rate = 8.0, tenor_days = 1}, {ftp_rate = 11.75, tenor_days = 1825}], is_liability = false, interpolation = "Linear", curve_mode = "Inline", currency = "BDT")
Can stop with:
  - A date column is not a date.
  - No curve for the currency or the date.

Bank.HygieneAudit(Prev, opndat_col = …, matdat_col = …, clsdat_col = …, acstat_col = …, bal_col = …, rate_col = …, actnum_col = …, cutoff_date = …, only_exceptions = …, active_statuses = …, rate_min_pct = …, rate_max_pct = …)
Flags core banking data problems (dates out of order, closed accounts with balances, odd rates …).
  opndat_col (column; required): The open date column.
  matdat_col (column; required): The maturity date column.
  clsdat_col (column; required): The close date column.
  acstat_col (column; required): The account status column.
  bal_col (column; required): The balance column.
  rate_col (column; required): The rate column (percent).
  actnum_col (column; required): The account number column.
  cutoff_date (date (YYYY-MM-DD); required): The date the step works from (YYYY-MM-DD).
  only_exceptions (yes/no; required): true keeps only the rows with a finding.
  active_statuses (list of text; required): Status codes that mean active (trimmed, any case).
  rate_min_pct (number; required): Rates below this are flagged.
  rate_max_pct (number; required): Rates above this are flagged.
Example: Bank.HygieneAudit(Prev, opndat_col = "Opndat", matdat_col = "Matdat", clsdat_col = "Clsdat", acstat_col = "Acstat", bal_col = "Balance", rate_col = "Int Rate", actnum_col = "Actnum", cutoff_date = "2026-06-30", only_exceptions = false, active_statuses = ["ACT", "OPEN"], rate_min_pct = 0.0, rate_max_pct = 25.0)
Can stop with:
  - A column is missing or has the wrong type.

Bank.Duration(Prev, bal_col = …, rate_col = …, mat_col = …, cutoff_date = …, compounding_freq = …, shock_bps = …, default_sight_years = …, side_col = …)
Works out duration, DV01 and the change in economic value (ΔEVE).
  bal_col (column; required): The balance column.
  rate_col (column; required): The rate column (percent).
  mat_col (column; required): The maturity date column.
  cutoff_date (date (YYYY-MM-DD); required): The date the step works from (YYYY-MM-DD).
  compounding_freq (whole number; required): Compounding periods a year.
  shock_bps (number; required): The rate shock in basis points.
  default_sight_years (number; required): The maturity in years used for sight items.
  side_col (column or none; required): The asset/liability side column.
Example: Bank.Duration(Prev, bal_col = "Balance", rate_col = "Int Rate", mat_col = "Matdat", cutoff_date = "2026-06-30", compounding_freq = 4, shock_bps = 200.0, default_sight_years = 0.0833, side_col = "Side")
Can stop with:
  - A column is missing or has the wrong type.

Bank.ClassifyProvision(Prev, bal_col = …, cl_status_col = …, segment_col = …, suspense_col = …, security_col = …, cutoff_date = …, collateral_type_col = …)
Works out the required provision for classified loans.
  bal_col (column; required): The outstanding balance column.
  cl_status_col (column; required): The classification status column.
  segment_col (column or none; required): The loan segment column.
  suspense_col (column or none; required): The interest suspense column.
  security_col (column or none; required): The eligible security column.
  cutoff_date (date (YYYY-MM-DD) or ""; required): "" uses today and flags it.
  collateral_type_col (column or none; required): The collateral type column (deposit liens skip the floor).
Example: Bank.ClassifyProvision(Prev, bal_col = "Balance", cl_status_col = "CL_Status", segment_col = "Sector", suspense_col = none, security_col = none, cutoff_date = "2026-06-30", collateral_type_col = none)
Can stop with:
  - A status code is not in the rule file: the step names it instead of guessing.

Bank.LimitUtilisation(Prev, limit_col = …, bal_col = …, ccf_pct = …)
Works out limit utilisation and the exposure of the unused limit.
  limit_col (column; required): The sanctioned limit column.
  bal_col (column; required): The outstanding balance column.
  ccf_pct (number; required): The credit conversion factor for the unused limit (percent).
Example: Bank.LimitUtilisation(Prev, limit_col = "Sanctioned_Limit", bal_col = "Balance", ccf_pct = 20.0)
Can stop with:
  - A column is missing or is not a number column.

Bank.Ecl(Prev, segment_col = …, fixed_segment = …, drawn_col = …, undrawn_col = …, eir_col = …, maturity_col = …, dpd_col = …, grade_col = …, classified_stage3 = …, forborne_col = …, sicr_unassessed_col = …, rating_orig_col = …, rating_now_col = …, prev_stage_col = …, days_performing_col = …, cutoff_date = …)
IFRS 9 staging and expected credit loss (adds Stage, Stage_Reason, EAD, ECL and the rule file names).
  segment_col (column or none; required): The segment column.
  fixed_segment (text; required): The segment for every row when there is no segment column.
  drawn_col (column; required): The drawn balance column.
  undrawn_col (column or none; required): The undrawn limit column.
  eir_col (column; required): The effective interest rate column (percent).
  maturity_col (column; required): The maturity date column.
  dpd_col (column or none; required): The days past due column.
  grade_col (column or none; required): The classification grade column.
  classified_stage3 (yes/no; required): true puts classified grades (SS, DF, B/L) in Stage 3.
  forborne_col (column or none; required): The forborne flag column.
  sicr_unassessed_col (column or none; required): The 'credit risk not assessed' flag column.
  rating_orig_col (column or none; required): The rating at the start.
  rating_now_col (column or none; required): The rating now.
  prev_stage_col (column or none; required): The stage last time.
  days_performing_col (column or none; required): Days performing since the last default.
  cutoff_date (date (YYYY-MM-DD); required): The date the step works from (YYYY-MM-DD).
Example: Bank.Ecl(Prev, segment_col = "Segment", fixed_segment = "", drawn_col = "Balance", undrawn_col = none, eir_col = "Int Rate", maturity_col = "Matdat", dpd_col = "DPD", grade_col = none, classified_stage3 = true, forborne_col = none, sicr_unassessed_col = none, rating_orig_col = none, rating_now_col = none, prev_stage_col = none, days_performing_col = none, cutoff_date = "2026-06-30")
Can stop with:
  - A segment is not in the parameter file: the step names it instead of guessing.

Bank.ClassifyOverdue(Prev, category_col = …, fixed_category = …, since_col = …, dpd_col = …, override_col = …, overdue_amount_col = …, cutoff_date = …)
Classifies loans from the overdue period (adds Overdue_Months, CL_Objective, CL_Final, CL_Rule_File).
  category_col (column or none; required): The loan category column.
  fixed_category (text; required): The category for every row when there is no category column.
  since_col (column or none; required): The overdue-since date column (or give dpd_col).
  dpd_col (column or none; required): The days past due column (or give since_col).
  override_col (column or none; required): The subjective (override) grade column.
  overdue_amount_col (column or none; required): The overdue amount column.
  cutoff_date (date (YYYY-MM-DD); required): The date the step works from (YYYY-MM-DD).
Example: Bank.ClassifyOverdue(Prev, category_col = "Category", fixed_category = "", since_col = "Overdue_Since", dpd_col = none, override_col = none, overdue_amount_col = none, cutoff_date = "2026-06-30")
Can stop with:
  - A category code is not mapped: the step names it.
  - A row has an overdue amount but no overdue date.

The Model, Measures, Pivots, Visuals, KPIs, Dashboard and Report pages are written as commands too, Page.Command(…), without Prev: together they are the page as it is now (the step log editor shows them, and Apply changes makes the page match them). Tables are named by their tab name. A change on those pages is the commands between the page before and after it.

Model.Link(data_tab, lookup_tab, keys = …, unmatched_value = none, at = none)
Links a data table to a lookup table by key columns (Data Model ▸ + New Connection).
  data_tab (table name; required): The data table (many rows per key).
  lookup_tab (table name; required): The lookup table (one row per key).
  keys (list of records {data, lookup}; required): The key columns: data is the data table's column, lookup the lookup table's.
  unmatched_value (column or none; default none): The data table's value column whose total the key check shows for keys with no match.
  at (whole number or none; default none): Its place in the list of links (1 = first); none: last.
Example: Model.Link("Deposits", "Branches", keys = [{data = "Branch", lookup = "Branch_Code"}])
Can stop with:
  - No open table has that name, or two do.
  - The two tables are already linked: use Model.EditLink.
  - A key column is not in its table, or the two key columns hold different types.

Model.EditLink(data_tab, lookup_tab, keys = …, unmatched_value = none)
Changes the key columns of a link (Data Model ▸ Edit Relationship).
  data_tab (table name; required): The data table of the link to change.
  lookup_tab (table name; required): The lookup table of the link to change.
  keys (list of records {data, lookup}; required): The key columns from now on.
  unmatched_value (column or none; default none): The value column the key check totals for unmatched keys.
Example: Model.EditLink("Deposits", "Branches", keys = [{data = "Branch", lookup = "Code"}], unmatched_value = "Balance")
Can stop with:
  - No open table has that name, or two do.
  - The two tables are not linked: use Model.Link.

Model.RemoveLink(data_tab, lookup_tab)
Removes a link.
  data_tab (table name; required): The data table of the link.
  lookup_tab (table name; required): The lookup table of the link.
Example: Model.RemoveLink("Deposits", "Branches")
Can stop with:
  - No open table has that name, or two do.
  - The two tables are not linked.

Model.AsOf(date)
Sets the model's as-of date (Data Model ▸ Reporting As-Of Date).
  date (D/M/Y date, or "latest"; required): The date the model's balances are read on; "latest": the latest date in the data.
Example: Model.AsOf("31/12/2026")
Can stop with:
  - The date is not a D/M/Y date.

Model.Calendar(year_starts = none, week_starts = none)
Sets the calendar's fiscal year start and week start (Data Model ▸ Fiscal Year Start). The project must have a calendar.
  year_starts (month name or none; default none): The first month of the fiscal year, e.g. "July"; none: as it is.
  week_starts (day name or none; default none): The first day of the week, e.g. "Saturday"; none: as it is.
Example: Model.Calendar(year_starts = "July", week_starts = "Saturday")
Can stop with:
  - The project has no calendar yet: turn it on in Data Model ▸ Calendar set-up.
  - The month or day name is not one the app knows.

Model.Plan(data_tab, plan_tab, month_column, keys = [], at = none)
Links a budget or target table to a data table by month and keys (Ctrl+K ▸ Model links ▸ Add budget table).
  data_tab (table name; required): The data table the budget or target belongs to.
  plan_tab (table name; required): The plan table (one row per month and key).
  month_column (column; required): The plan table's month column.
  keys (list of records {data, lookup}; default []): The key columns: data is the data table's column, lookup the plan table's.
  at (whole number or none; default none): Its place in the list of plans (1 = first); none: last.
Example: Model.Plan("Deposits", "Budget", "Month", keys = [{data = "Branch", lookup = "Branch"}])
Can stop with:
  - No open table has that name, or two do.
  - The plan table is already linked to that data table: use Model.EditPlan.

Model.EditPlan(data_tab, plan_tab, month_column, keys = [])
Changes the month column and keys of a plan.
  data_tab (table name; required): The data table of the plan to change.
  plan_tab (table name; required): The plan table of the plan to change.
  month_column (column; required): The plan table's month column from now on.
  keys (list of records {data, lookup}; default []): The key columns from now on.
Example: Model.EditPlan("Deposits", "Budget", "Month", keys = [])
Can stop with:
  - No open table has that name, or two do.
  - The plan table is not linked to that data table: use Model.Plan.

Model.RemovePlan(data_tab, plan_tab)
Removes a plan link.
  data_tab (table name; required): The data table of the plan.
  plan_tab (table name; required): The plan table.
Example: Model.RemovePlan("Deposits", "Budget")
Can stop with:
  - No open table has that name, or two do.
  - The plan table is not linked to that data table.

Model.ColumnKind(table, column, kind)
Tags a column as a balance or a flow (Ctrl+K ▸ Model measures ▸ Columns), so time values add it up the right way.
  table (table name; required): The data table.
  column (column; required): A number column of it.
  kind ("Balance", "Flow", "YtdBalance" or none; required): What the column is: a balance on a date, an amount in a period, a year-to-date balance; none: untagged.
Example: Model.ColumnKind("Deposits", "Balance", "Balance")
Can stop with:
  - No open table has that name, or two do.
  - The kind is not one the app knows.

Measure.Add(name, formula, at = none, folder = none, kind = "Flow", time_presets = [], target_band = none, date_column = none, across_dates = "Closing", format = "Number", decimals = 2, scale = "None")
Adds a formula measure with its settings (Measures ▸ + New).
  name (text; required): The measure's name, as [Name] in other formulas.
  formula (text: a formula; required): The formula, e.g. "SUM(Deposits[Balance])".
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
  folder (text or none; default none): The folder it is listed in on the Measures page.
  kind ("Stock", "Flow" or "Ratio"; default "Flow"): Stock: a balance, never added up across dates; Flow: amounts that add up; Ratio: never added up.
  time_presets (list of "Mtd", "Qtd", "Ytd", "Sply", "Rolling3m", "Rolling12m"; default []): The period versions offered with it.
  target_band (record {red_threshold, green_threshold, higher_is_better} or none; default none): The red / amber / green target.
  date_column (column or none; default none): The date column a Stock measure closes on; none: the snapshot date column.
  across_dates ("Closing" or "Average"; default "Closing"): How a Stock measure reads its dates: the last date, or the average of every date.
  format ("Currency", "Percent", "Number" or "Integer"; default "Number"): How the value is shown.
  decimals (whole number; default 2): Decimal places shown.
  scale ("Auto" or "None"; default "None"): Auto: money in the app's unit (status bar Units); None: the plain number.
Example: Measure.Add("Closing balance", "SUM(Deposits[Balance])", kind = "Stock", format = "Currency", scale = "Auto")
Can stop with:
  - A measure by that name already exists.
  - The formula has a syntax error, uses a measure that is not there, or uses itself.

Measure.Edit(name, formula, new_name = none, folder = none, kind = "Flow", time_presets = [], target_band = none, date_column = none, across_dates = "Closing", format = "Number", decimals = 2, scale = "None")
Replaces a formula measure's formula and settings; a setting left out goes back to its default.
  name (text; required): The measure's name, as [Name] in other formulas.
  formula (text: a formula; required): The formula, e.g. "SUM(Deposits[Balance])".
  new_name (text or none; default none): A new name for it; none: the name stays.
  folder (text or none; default none): The folder it is listed in on the Measures page.
  kind ("Stock", "Flow" or "Ratio"; default "Flow"): Stock: a balance, never added up across dates; Flow: amounts that add up; Ratio: never added up.
  time_presets (list of "Mtd", "Qtd", "Ytd", "Sply", "Rolling3m", "Rolling12m"; default []): The period versions offered with it.
  target_band (record {red_threshold, green_threshold, higher_is_better} or none; default none): The red / amber / green target.
  date_column (column or none; default none): The date column a Stock measure closes on; none: the snapshot date column.
  across_dates ("Closing" or "Average"; default "Closing"): How a Stock measure reads its dates: the last date, or the average of every date.
  format ("Currency", "Percent", "Number" or "Integer"; default "Number"): How the value is shown.
  decimals (whole number; default 2): Decimal places shown.
  scale ("Auto" or "None"; default "None"): Auto: money in the app's unit (status bar Units); None: the plain number.
Example: Measure.Edit("Closing balance", "SUM(Deposits[Balance])", kind = "Stock", folder = "Balances")
Can stop with:
  - There is no formula measure by that name.

Measure.Delete(name)
Deletes a formula measure.
  name (text; required): The formula measure to delete.
Example: Measure.Delete("Closing balance")
Can stop with:
  - There is no formula measure by that name.
  - A pivot, KPI card or other measure uses it.

Measure.Meta(name, folder = none, time_presets = [], target_band = none, format = "Number", decimals = 2, scale = "None")
Sets the folder, target and display of a model measure (not a formula measure); all left out takes them off.
  name (text; required): A column, ratio or plan measure of the model.
  folder (text or none; default none): The folder it is listed in.
  time_presets (list of period names; default []): The period versions offered with it.
  target_band (record {red_threshold, green_threshold, higher_is_better} or none; default none): The red / amber / green target.
  format ("Currency", "Percent", "Number" or "Integer"; default "Number"): How the value is shown.
  decimals (whole number; default 2): Decimal places shown.
  scale ("Auto" or "None"; default "None"): Auto: money in the app's unit; None: the plain number.
Example: Measure.Meta("Total balance", folder = "Balances", format = "Currency")
Can stop with:
  - The model has no column, ratio or plan measure by that name.

Pivot.Add(name, table, rows = [], columns = [], values = [], filters = [], row_totals = true, column_totals = true, layout = "SideBySide", display = {collapsed = [], data_bars = false, heatmap = false, hide_repeats = false, spark_field = "", sparklines = false, totals_top = false}, date_fields = [], field_orders = [], model_fields = [], sort_by_value = none, subtotals = false, at = none)
Adds a pivot table.
  name (text; required): The name of a pivot table.
  table (text; required): The data table the pivot is made on (its tab name).
  rows (list of fields; default []): The fields down the side, outer first.
  columns (list of fields; default []): The fields across the top.
  values (list of records {field, agg, weight_col, look}; default []): What is worked out: agg is "Sum", "Count", "CountDistinct", "Average", "Min", "Max", "WeightedAvg" (needs weight_col) or "Formula" (field is a formula measure). look (optional) is {show_as, scale, decimals}.
  filters (list of records {field, values}; default []): Only rows whose field is one of values are used (none: a blank).
  row_totals (true or false; default true): The Total column.
  column_totals (true or false; default true): The Grand total row.
  layout ("SideBySide", "Outline" or {Nested = {blank_line_after_group = false}}; default "SideBySide"): How the pivot is shown.
  display (record {totals_top, hide_repeats, data_bars, heatmap, sparklines, spark_field, collapsed}; default {collapsed = [], data_bars = false, heatmap = false, hide_repeats = false, spark_field = "", sparklines = false, totals_top = false}): What the Pivots page draws on the numbers.
  date_fields (a saved setting; default []): The setting date_fields of a pivot table; Add takes the new one's value.
  field_orders (a saved setting; default []): The setting field_orders of a pivot table; Add takes the new one's value.
  model_fields (a saved setting; default []): The setting model_fields of a pivot table; Add takes the new one's value.
  sort_by_value (a saved setting; default none): The setting sort_by_value of a pivot table; Add takes the new one's value.
  subtotals (a saved setting; default false): The setting subtotals of a pivot table; Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Pivot.Add("Balance by bucket", "Deposits", rows = ["Bucket"], values = [{field = "Balance", agg = "Sum", weight_col = none}])
Can stop with:
  - No open table has that name, or two do.
  - A field is not a column of the table, or a sum is asked of text.
  - There is already a pivot by that name (Add), or none (Edit, Delete).

Pivot.Edit(name, table, rows = [], columns = [], values = [], filters = [], row_totals = true, column_totals = true, layout = "SideBySide", display = {collapsed = [], data_bars = false, heatmap = false, hide_repeats = false, spark_field = "", sparklines = false, totals_top = false}, date_fields = [], field_orders = [], model_fields = [], sort_by_value = none, subtotals = false, new_name = none)
Replaces the group and every setting of a pivot table; a setting left out goes back to its default.
  name (text; required): The name of a pivot table.
  table (text; required): The data table the pivot is made on (its tab name).
  rows (list of fields; default []): The fields down the side, outer first.
  columns (list of fields; default []): The fields across the top.
  values (list of records {field, agg, weight_col, look}; default []): What is worked out: agg is "Sum", "Count", "CountDistinct", "Average", "Min", "Max", "WeightedAvg" (needs weight_col) or "Formula" (field is a formula measure). look (optional) is {show_as, scale, decimals}.
  filters (list of records {field, values}; default []): Only rows whose field is one of values are used (none: a blank).
  row_totals (true or false; default true): The Total column.
  column_totals (true or false; default true): The Grand total row.
  layout ("SideBySide", "Outline" or {Nested = {blank_line_after_group = false}}; default "SideBySide"): How the pivot is shown.
  display (record {totals_top, hide_repeats, data_bars, heatmap, sparklines, spark_field, collapsed}; default {collapsed = [], data_bars = false, heatmap = false, hide_repeats = false, spark_field = "", sparklines = false, totals_top = false}): What the Pivots page draws on the numbers.
  date_fields (a saved setting; default []): The setting date_fields of a pivot table; Add takes the new one's value.
  field_orders (a saved setting; default []): The setting field_orders of a pivot table; Add takes the new one's value.
  model_fields (a saved setting; default []): The setting model_fields of a pivot table; Add takes the new one's value.
  sort_by_value (a saved setting; default none): The setting sort_by_value of a pivot table; Add takes the new one's value.
  subtotals (a saved setting; default false): The setting subtotals of a pivot table; Add takes the new one's value.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Pivot.Edit("Balance by bucket", "Deposits", rows = ["Bucket", "Branch"], values = [{field = "Balance", agg = "Sum", weight_col = none}], new_name = "Balance by bucket and branch")
Can stop with:
  - No open table has that name, or two do.
  - A field is not a column of the table, or a sum is asked of text.
  - There is already a pivot by that name (Add), or none (Edit, Delete).

Pivot.Delete(name)
Deletes a pivot table.
  name (text; required): The name of a pivot table.
Example: Pivot.Delete("Balance by bucket")
Can stop with:
  - No open table has that name, or two do.
  - A field is not a column of the table, or a sum is asked of text.
  - There is already a pivot by that name (Add), or none (Edit, Delete).

Visual.Add(name, table, category = "", series = none, value = none, weight = none, agg = "Sum", kind = "Bar", order = "Natural", order_descending = false, by_value = false, top_n = 30, title = "", style = none, bullet = false, drill = [], drill_path = [], drill_expand = false, value_models = [], python = none, advanced_json = "", annotations = [], average_line = false, bar_status = [], bins = none, category_model = none, category_part = none, colour_map = {slots = []}, data_table = "Off", donut_top = none, facet = none, facet_model = none, facet_order = none, facet_part = none, filters = [], footnote = "", forecast = none, highlight = none, horizontal = false, inside_labels = false, inside_min_pct = 5.0, labels = {decimals = none, mode = "Auto", percent = true, unit = "AsView"}, limit_note = "", limit_ticks = [], measures = [], net_marker = false, pad_axis_below = false, panels = [], ref_bands = [], ref_lines = [], scale = "Follow", segment_labels = false, series_model = none, series_order = none, series_part = none, size = none, sort_ascending = false, stack = "Grouped", stepped = false, subtitle = "", takeaway = "", target = none, template = "", text_size = "Normal", time = none, trend = false, waterfall = "StartStepsEnd", at = none)
Adds a visual (a chart).
  name (text; required): The name of a visual (a chart).
  table (text; required): The table the chart reads (its tab name).
  category (column; default ""): The column on the X axis (the groups).
  series (column or none; default none): A second column that splits each group into series.
  value (column or none; default none): The column that is added up (none with agg = "Count").
  weight (column or none; default none): The weight column of a weighted average.
  agg ("Sum", "Count", "Average", "WeightedAvg", "Min" or "Max"; default "Sum"): How the value is worked out for each group.
  kind (chart kind; default "Bar"): "Bar", "Line", "Area", "Scatter", "Bubble" and the others of the chart gallery.
  order (sort order; default "Natural"): The order of the groups by name: Natural, Tenor, Calendar, Ranges or a sort list. Not used with by_value.
  order_descending (true or false; default false): The order of the groups turned round: Z to A, or the end of the sort list first.
  by_value (true or false; default false): The groups by their value, largest first (smallest first with sort_ascending).
  top_n (whole number; default 30): How many groups are drawn (0: all).
  title (text; default ""): The chart's title; empty: the automatic one.
  style ("ExecutiveClean", "DenseAnalytical", "EditorialMinimal" or none; default none): v6 Q3: the Style Preset; the Visuals page draws the chart as the prototype does. None: the chart studio's look.
  bullet (true or false; default false): v6 Q3: a horizontal bar chart drawn as a bullet chart (a target tick on each bar: the second measure; without one the target or average line; without those the average of the bars).
  drill (list of records; default []): The levels of the X axis, top first.
  drill_path (list of [level, value]; default []): The levels left behind: the value picked in each, or none for every value (Next level).
  drill_expand (true or false; default false): v6 T6: Expand all: the level and the one below together, one bar per pair.
  value_models (list of records; default []): v6 T4: the values read from linked tables, as the Model page links them. Empty: all from the chart's own table.
  python (record or none; default none): v6 P3: a Python chart: {script = "...", tables = []}. The script draws with matplotlib or seaborn and ends with pivotry.show(fig); the settings above are then not used. Its last picture is kept in the project, not written here.
  advanced_json (a saved setting; default ""): The setting advanced_json of a visual (a chart); Add takes the new one's value.
  annotations (a saved setting; default []): The setting annotations of a visual (a chart); Add takes the new one's value.
  average_line (a saved setting; default false): The setting average_line of a visual (a chart); Add takes the new one's value.
  bar_status (a saved setting; default []): The setting bar_status of a visual (a chart); Add takes the new one's value.
  bins (a saved setting; default none): The setting bins of a visual (a chart); Add takes the new one's value.
  category_model (a saved setting; default none): The setting category_model of a visual (a chart); Add takes the new one's value.
  category_part (a saved setting; default none): The setting category_part of a visual (a chart); Add takes the new one's value.
  colour_map (a saved setting; default {slots = []}): The setting colour_map of a visual (a chart); Add takes the new one's value.
  data_table (a saved setting; default "Off"): The setting data_table of a visual (a chart); Add takes the new one's value.
  donut_top (a saved setting; default none): The setting donut_top of a visual (a chart); Add takes the new one's value.
  facet (a saved setting; default none): The setting facet of a visual (a chart); Add takes the new one's value.
  facet_model (a saved setting; default none): The setting facet_model of a visual (a chart); Add takes the new one's value.
  facet_order (a saved setting; default none): The setting facet_order of a visual (a chart); Add takes the new one's value.
  facet_part (a saved setting; default none): The setting facet_part of a visual (a chart); Add takes the new one's value.
  filters (a saved setting; default []): The setting filters of a visual (a chart); Add takes the new one's value.
  footnote (a saved setting; default ""): The setting footnote of a visual (a chart); Add takes the new one's value.
  forecast (a saved setting; default none): The setting forecast of a visual (a chart); Add takes the new one's value.
  highlight (a saved setting; default none): The setting highlight of a visual (a chart); Add takes the new one's value.
  horizontal (a saved setting; default false): The setting horizontal of a visual (a chart); Add takes the new one's value.
  inside_labels (a saved setting; default false): The setting inside_labels of a visual (a chart); Add takes the new one's value.
  inside_min_pct (a saved setting; default 5.0): The setting inside_min_pct of a visual (a chart); Add takes the new one's value.
  labels (a saved setting; default {decimals = none, mode = "Auto", percent = true, unit = "AsView"}): The setting labels of a visual (a chart); Add takes the new one's value.
  limit_note (a saved setting; default ""): The setting limit_note of a visual (a chart); Add takes the new one's value.
  limit_ticks (a saved setting; default []): The setting limit_ticks of a visual (a chart); Add takes the new one's value.
  measures (a saved setting; default []): The setting measures of a visual (a chart); Add takes the new one's value.
  net_marker (a saved setting; default false): The setting net_marker of a visual (a chart); Add takes the new one's value.
  pad_axis_below (a saved setting; default false): The setting pad_axis_below of a visual (a chart); Add takes the new one's value.
  panels (a saved setting; default []): The setting panels of a visual (a chart); Add takes the new one's value.
  ref_bands (a saved setting; default []): The setting ref_bands of a visual (a chart); Add takes the new one's value.
  ref_lines (a saved setting; default []): The setting ref_lines of a visual (a chart); Add takes the new one's value.
  scale (a saved setting; default "Follow"): The setting scale of a visual (a chart); Add takes the new one's value.
  segment_labels (a saved setting; default false): The setting segment_labels of a visual (a chart); Add takes the new one's value.
  series_model (a saved setting; default none): The setting series_model of a visual (a chart); Add takes the new one's value.
  series_order (a saved setting; default none): The setting series_order of a visual (a chart); Add takes the new one's value.
  series_part (a saved setting; default none): The setting series_part of a visual (a chart); Add takes the new one's value.
  size (a saved setting; default none): The setting size of a visual (a chart); Add takes the new one's value.
  sort_ascending (a saved setting; default false): The setting sort_ascending of a visual (a chart); Add takes the new one's value.
  stack (a saved setting; default "Grouped"): The setting stack of a visual (a chart); Add takes the new one's value.
  stepped (a saved setting; default false): The setting stepped of a visual (a chart); Add takes the new one's value.
  subtitle (a saved setting; default ""): The setting subtitle of a visual (a chart); Add takes the new one's value.
  takeaway (a saved setting; default ""): The setting takeaway of a visual (a chart); Add takes the new one's value.
  target (a saved setting; default none): The setting target of a visual (a chart); Add takes the new one's value.
  template (a saved setting; default ""): The setting template of a visual (a chart); Add takes the new one's value.
  text_size (a saved setting; default "Normal"): The setting text_size of a visual (a chart); Add takes the new one's value.
  time (a saved setting; default none): The setting time of a visual (a chart); Add takes the new one's value.
  trend (a saved setting; default false): The setting trend of a visual (a chart); Add takes the new one's value.
  waterfall (a saved setting; default "StartStepsEnd"): The setting waterfall of a visual (a chart); Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Visual.Add("Balance by bucket", "Deposits", category = "Bucket", value = "Balance", agg = "Sum")
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table, or a sum is asked of text.
  - There is already a visual by that name (Add), or none (Edit, Delete).

Visual.Edit(name, table, category = "", series = none, value = none, weight = none, agg = "Sum", kind = "Bar", order = "Natural", order_descending = false, by_value = false, top_n = 30, title = "", style = none, bullet = false, drill = [], drill_path = [], drill_expand = false, value_models = [], python = none, advanced_json = "", annotations = [], average_line = false, bar_status = [], bins = none, category_model = none, category_part = none, colour_map = {slots = []}, data_table = "Off", donut_top = none, facet = none, facet_model = none, facet_order = none, facet_part = none, filters = [], footnote = "", forecast = none, highlight = none, horizontal = false, inside_labels = false, inside_min_pct = 5.0, labels = {decimals = none, mode = "Auto", percent = true, unit = "AsView"}, limit_note = "", limit_ticks = [], measures = [], net_marker = false, pad_axis_below = false, panels = [], ref_bands = [], ref_lines = [], scale = "Follow", segment_labels = false, series_model = none, series_order = none, series_part = none, size = none, sort_ascending = false, stack = "Grouped", stepped = false, subtitle = "", takeaway = "", target = none, template = "", text_size = "Normal", time = none, trend = false, waterfall = "StartStepsEnd", new_name = none)
Replaces the group and every setting of a visual (a chart); a setting left out goes back to its default.
  name (text; required): The name of a visual (a chart).
  table (text; required): The table the chart reads (its tab name).
  category (column; default ""): The column on the X axis (the groups).
  series (column or none; default none): A second column that splits each group into series.
  value (column or none; default none): The column that is added up (none with agg = "Count").
  weight (column or none; default none): The weight column of a weighted average.
  agg ("Sum", "Count", "Average", "WeightedAvg", "Min" or "Max"; default "Sum"): How the value is worked out for each group.
  kind (chart kind; default "Bar"): "Bar", "Line", "Area", "Scatter", "Bubble" and the others of the chart gallery.
  order (sort order; default "Natural"): The order of the groups by name: Natural, Tenor, Calendar, Ranges or a sort list. Not used with by_value.
  order_descending (true or false; default false): The order of the groups turned round: Z to A, or the end of the sort list first.
  by_value (true or false; default false): The groups by their value, largest first (smallest first with sort_ascending).
  top_n (whole number; default 30): How many groups are drawn (0: all).
  title (text; default ""): The chart's title; empty: the automatic one.
  style ("ExecutiveClean", "DenseAnalytical", "EditorialMinimal" or none; default none): v6 Q3: the Style Preset; the Visuals page draws the chart as the prototype does. None: the chart studio's look.
  bullet (true or false; default false): v6 Q3: a horizontal bar chart drawn as a bullet chart (a target tick on each bar: the second measure; without one the target or average line; without those the average of the bars).
  drill (list of records; default []): The levels of the X axis, top first.
  drill_path (list of [level, value]; default []): The levels left behind: the value picked in each, or none for every value (Next level).
  drill_expand (true or false; default false): v6 T6: Expand all: the level and the one below together, one bar per pair.
  value_models (list of records; default []): v6 T4: the values read from linked tables, as the Model page links them. Empty: all from the chart's own table.
  python (record or none; default none): v6 P3: a Python chart: {script = "...", tables = []}. The script draws with matplotlib or seaborn and ends with pivotry.show(fig); the settings above are then not used. Its last picture is kept in the project, not written here.
  advanced_json (a saved setting; default ""): The setting advanced_json of a visual (a chart); Add takes the new one's value.
  annotations (a saved setting; default []): The setting annotations of a visual (a chart); Add takes the new one's value.
  average_line (a saved setting; default false): The setting average_line of a visual (a chart); Add takes the new one's value.
  bar_status (a saved setting; default []): The setting bar_status of a visual (a chart); Add takes the new one's value.
  bins (a saved setting; default none): The setting bins of a visual (a chart); Add takes the new one's value.
  category_model (a saved setting; default none): The setting category_model of a visual (a chart); Add takes the new one's value.
  category_part (a saved setting; default none): The setting category_part of a visual (a chart); Add takes the new one's value.
  colour_map (a saved setting; default {slots = []}): The setting colour_map of a visual (a chart); Add takes the new one's value.
  data_table (a saved setting; default "Off"): The setting data_table of a visual (a chart); Add takes the new one's value.
  donut_top (a saved setting; default none): The setting donut_top of a visual (a chart); Add takes the new one's value.
  facet (a saved setting; default none): The setting facet of a visual (a chart); Add takes the new one's value.
  facet_model (a saved setting; default none): The setting facet_model of a visual (a chart); Add takes the new one's value.
  facet_order (a saved setting; default none): The setting facet_order of a visual (a chart); Add takes the new one's value.
  facet_part (a saved setting; default none): The setting facet_part of a visual (a chart); Add takes the new one's value.
  filters (a saved setting; default []): The setting filters of a visual (a chart); Add takes the new one's value.
  footnote (a saved setting; default ""): The setting footnote of a visual (a chart); Add takes the new one's value.
  forecast (a saved setting; default none): The setting forecast of a visual (a chart); Add takes the new one's value.
  highlight (a saved setting; default none): The setting highlight of a visual (a chart); Add takes the new one's value.
  horizontal (a saved setting; default false): The setting horizontal of a visual (a chart); Add takes the new one's value.
  inside_labels (a saved setting; default false): The setting inside_labels of a visual (a chart); Add takes the new one's value.
  inside_min_pct (a saved setting; default 5.0): The setting inside_min_pct of a visual (a chart); Add takes the new one's value.
  labels (a saved setting; default {decimals = none, mode = "Auto", percent = true, unit = "AsView"}): The setting labels of a visual (a chart); Add takes the new one's value.
  limit_note (a saved setting; default ""): The setting limit_note of a visual (a chart); Add takes the new one's value.
  limit_ticks (a saved setting; default []): The setting limit_ticks of a visual (a chart); Add takes the new one's value.
  measures (a saved setting; default []): The setting measures of a visual (a chart); Add takes the new one's value.
  net_marker (a saved setting; default false): The setting net_marker of a visual (a chart); Add takes the new one's value.
  pad_axis_below (a saved setting; default false): The setting pad_axis_below of a visual (a chart); Add takes the new one's value.
  panels (a saved setting; default []): The setting panels of a visual (a chart); Add takes the new one's value.
  ref_bands (a saved setting; default []): The setting ref_bands of a visual (a chart); Add takes the new one's value.
  ref_lines (a saved setting; default []): The setting ref_lines of a visual (a chart); Add takes the new one's value.
  scale (a saved setting; default "Follow"): The setting scale of a visual (a chart); Add takes the new one's value.
  segment_labels (a saved setting; default false): The setting segment_labels of a visual (a chart); Add takes the new one's value.
  series_model (a saved setting; default none): The setting series_model of a visual (a chart); Add takes the new one's value.
  series_order (a saved setting; default none): The setting series_order of a visual (a chart); Add takes the new one's value.
  series_part (a saved setting; default none): The setting series_part of a visual (a chart); Add takes the new one's value.
  size (a saved setting; default none): The setting size of a visual (a chart); Add takes the new one's value.
  sort_ascending (a saved setting; default false): The setting sort_ascending of a visual (a chart); Add takes the new one's value.
  stack (a saved setting; default "Grouped"): The setting stack of a visual (a chart); Add takes the new one's value.
  stepped (a saved setting; default false): The setting stepped of a visual (a chart); Add takes the new one's value.
  subtitle (a saved setting; default ""): The setting subtitle of a visual (a chart); Add takes the new one's value.
  takeaway (a saved setting; default ""): The setting takeaway of a visual (a chart); Add takes the new one's value.
  target (a saved setting; default none): The setting target of a visual (a chart); Add takes the new one's value.
  template (a saved setting; default ""): The setting template of a visual (a chart); Add takes the new one's value.
  text_size (a saved setting; default "Normal"): The setting text_size of a visual (a chart); Add takes the new one's value.
  time (a saved setting; default none): The setting time of a visual (a chart); Add takes the new one's value.
  trend (a saved setting; default false): The setting trend of a visual (a chart); Add takes the new one's value.
  waterfall (a saved setting; default "StartStepsEnd"): The setting waterfall of a visual (a chart); Add takes the new one's value.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Visual.Edit("Balance by bucket", "Deposits", category = "Bucket", value = "Balance", agg = "Sum", horizontal = true)
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table, or a sum is asked of text.
  - There is already a visual by that name (Add), or none (Edit, Delete).

Visual.Delete(name)
Deletes a visual (a chart).
  name (text; required): The name of a visual (a chart).
Example: Visual.Delete("Balance by bucket")
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table, or a sum is asked of text.
  - There is already a visual by that name (Add), or none (Edit, Delete).

Kpi.Add(title, page, source = {Measure = ""}, unit = "Auto", decimals = 2, compare = "None", target = none, closing_on = none, good_direction = "Up", smooth = "None", sparkline = false, table_stat = none, thresholds = [], visual = "Number", window = "Period", at = none)
Adds a KPI card.
  title (text; required): The name of a KPI card.
  page (text; required): The dashboard page the card is on (its title). The dashboard and its first page are made when there are none.
  source ({Measure = "name"} or {Value = {tab, value}}; default {Measure = ""}): What the card shows: a measure of the model, or a time value of a column of a table (tab is its tab name).
  unit ("Auto", "Crore", "Lakh", "Million", "Absolute", "Percent", "Thousand", "Billion", "Pp" or "AsIs"; default "Auto"): The unit the number is shown in.
  decimals (whole number; default 2): Decimal places shown.
  compare ("None" or a comparison; default "None"): What the change line compares with.
  target (record or none; default none): A target with red / amber / green bands.
  closing_on (a saved setting; default none): The setting closing_on of a KPI card; Add takes the new one's value.
  good_direction (a saved setting; default "Up"): The setting good_direction of a KPI card; Add takes the new one's value.
  smooth (a saved setting; default "None"): The setting smooth of a KPI card; Add takes the new one's value.
  sparkline (a saved setting; default false): The setting sparkline of a KPI card; Add takes the new one's value.
  table_stat (a saved setting; default none): The setting table_stat of a KPI card; Add takes the new one's value.
  thresholds (a saved setting; default []): The setting thresholds of a KPI card; Add takes the new one's value.
  visual (a saved setting; default "Number"): The setting visual of a KPI card; Add takes the new one's value.
  window (a saved setting; default "Period"): The setting window of a KPI card; Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Kpi.Add("Total deposits", "Page 1", source = {Measure = "Closing balance"}, unit = "Crore", decimals = 1)
Can stop with:
  - The dashboard page has no such title.
  - The measure is not in the model.
  - There is already a card by that title (Add), or none (Edit, Delete).

Kpi.Edit(title, page, source = {Measure = ""}, unit = "Auto", decimals = 2, compare = "None", target = none, closing_on = none, good_direction = "Up", smooth = "None", sparkline = false, table_stat = none, thresholds = [], visual = "Number", window = "Period", new_name = none)
Replaces the group and every setting of a KPI card; a setting left out goes back to its default.
  title (text; required): The name of a KPI card.
  page (text; required): The dashboard page the card is on (its title). The dashboard and its first page are made when there are none.
  source ({Measure = "name"} or {Value = {tab, value}}; default {Measure = ""}): What the card shows: a measure of the model, or a time value of a column of a table (tab is its tab name).
  unit ("Auto", "Crore", "Lakh", "Million", "Absolute", "Percent", "Thousand", "Billion", "Pp" or "AsIs"; default "Auto"): The unit the number is shown in.
  decimals (whole number; default 2): Decimal places shown.
  compare ("None" or a comparison; default "None"): What the change line compares with.
  target (record or none; default none): A target with red / amber / green bands.
  closing_on (a saved setting; default none): The setting closing_on of a KPI card; Add takes the new one's value.
  good_direction (a saved setting; default "Up"): The setting good_direction of a KPI card; Add takes the new one's value.
  smooth (a saved setting; default "None"): The setting smooth of a KPI card; Add takes the new one's value.
  sparkline (a saved setting; default false): The setting sparkline of a KPI card; Add takes the new one's value.
  table_stat (a saved setting; default none): The setting table_stat of a KPI card; Add takes the new one's value.
  thresholds (a saved setting; default []): The setting thresholds of a KPI card; Add takes the new one's value.
  visual (a saved setting; default "Number"): The setting visual of a KPI card; Add takes the new one's value.
  window (a saved setting; default "Period"): The setting window of a KPI card; Add takes the new one's value.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Kpi.Edit("Total deposits", "Page 1", source = {Measure = "Closing balance"}, unit = "Lakh")
Can stop with:
  - The dashboard page has no such title.
  - The measure is not in the model.
  - There is already a card by that title (Add), or none (Edit, Delete).

Kpi.Delete(title)
Deletes a KPI card.
  title (text; required): The name of a KPI card.
Example: Kpi.Delete("Total deposits")
Can stop with:
  - The dashboard page has no such title.
  - The measure is not in the model.
  - There is already a card by that title (Add), or none (Edit, Delete).

Measure.Column(name, table, column = "", aggregation = "ClosingBalance", sign = "Plus", filters = [], weight = none, at = none)
Sets a column measure (a column of the table, added up over time): adds it, or replaces the one of that name in its place.
  name (text; required): The name of a column measure (a column of the table, added up over time).
  table (text; required): The data table the measure belongs to (its tab name).
  column (column; default ""): The column it works on.
  aggregation (time aggregation name; default "ClosingBalance"): ClosingBalance, AverageBalance, TotalFlow, PeriodAmount, WAvgAtClosing, Count and the others the Measures dialog lists.
  sign ("Plus" or "Minus"; default "Plus"): Minus subtracts it in a ratio.
  filters (a saved setting; default []): The setting filters of a column measure (a column of the table, added up over time); Add takes the new one's value.
  weight (a saved setting; default none): The setting weight of a column measure (a column of the table, added up over time); Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Measure.Column("Closing balance", "Deposits", column = "Balance", aggregation = "ClosingBalance")
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table.
  - The name is taken by another measure.

Measure.Ratio(name, table, numerator = [], denominator = [], annualise = none, format = "Percent", at = none)
Sets a ratio measure (one measure over others): adds it, or replaces the one of that name in its place.
  name (text; required): The name of a ratio measure (one measure over others).
  table (text; required): The data table the measure belongs to (its tab name).
  numerator (list of records {measure, sign}; default []): The measures added or subtracted on top.
  denominator (list of records {measure, sign}; default []): The measures added or subtracted below.
  annualise ("Actual/365", "Actual/360", "Actual/Actual" or none; default none): Annualise a flow ratio with this day count.
  format (a saved setting; default "Percent"): The setting format of a ratio measure (one measure over others); Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Measure.Ratio("Cost of funds", "Deposits", numerator = [{measure = "Interest paid", sign = "Plus"}], denominator = [{measure = "Closing balance", sign = "Plus"}])
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table.
  - The name is taken by another measure.

Measure.Plan(name, table, plan_tab = "", column = "", show = "Plan", actual = "", agg = "Sum", at = none)
Sets a plan measure (a budget or target of a linked plan table): adds it, or replaces the one of that name in its place.
  name (text; required): The name of a plan measure (a budget or target of a linked plan table).
  table (text; required): The data table the measure belongs to (its tab name).
  plan_tab (table name; default ""): The plan table (its tab name), linked in the Model.
  column (column; default ""): The plan table's amount column.
  show ("Plan", "Variance" or "PercentAchieved"; default "Plan"): What it shows.
  actual (text; default ""): The measure the plan is set against (blank: the plan alone).
  agg (a saved setting; default "Sum"): The setting agg of a plan measure (a budget or target of a linked plan table); Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Measure.Plan("Budget", "Deposits", plan_tab = "Budget", column = "Amount", show = "Plan")
Can stop with:
  - No open table has that name, or two do.
  - A column is not in the table.
  - The name is taken by another measure.

Dashboard.Settings(title = "", default_kpi_unit = "Auto")
Sets the dashboard's own settings. The line stands for "the project has a dashboard"; the first page and KPI cards are made when there are none.
  title (text; default ""): The dashboard's title.
  default_kpi_unit ("Auto", "Crore", "Lakh", "Million", "Absolute", "Percent", "Thousand", "Billion", "Pp" or "AsIs"; default "Auto"): The unit a KPI card shows money in when the card says Auto.
Example: Dashboard.Settings("Board dashboard", default_kpi_unit = "Crore")
Can stop with:
  - The unit is not one the app knows.

Dashboard.AddTemplate(name, blake3 = "", at = none)
Adds a design in the dashboard's library.
  name (text; required): The name of a design in the dashboard's library.
  blake3 (text; default ""): The fingerprint of the design's picture, as the project saves it.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Dashboard.AddTemplate("Board pack", blake3 = "9f2c")
Can stop with:
  - There is already a design by that name (Add), or none (Edit, Delete).

Dashboard.EditTemplate(name, blake3 = "", new_name = none)
Replaces the group and every setting of a design in the dashboard's library; a setting left out goes back to its default.
  name (text; required): The name of a design in the dashboard's library.
  blake3 (text; default ""): The fingerprint of the design's picture, as the project saves it.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Dashboard.EditTemplate("Board pack", blake3 = "9f2d")
Can stop with:
  - There is already a design by that name (Add), or none (Edit, Delete).

Dashboard.DeleteTemplate(name)
Deletes a design in the dashboard's library.
  name (text; required): The name of a design in the dashboard's library.
Example: Dashboard.DeleteTemplate("Board pack")
Can stop with:
  - There is already a design by that name (Add), or none (Edit, Delete).

Dashboard.AddPage(title, layout = {Grid = {per_row = 2}}, filters = [], background = none, slots = [], views = [], allow_overlap = false, grid_per_row = none, grid_rows = none, page_h = none, at = none)
Adds a dashboard page.
  title (text; required): The name of a dashboard page.
  layout ("Columns", "Free" or {Grid = {per_row = 2}}; default {Grid = {per_row = 2}}): How the cards are laid out: the 12-column grid, free places, or a grid of 1 to 4 per row.
  filters (list of records {id, label, tab, field, model, multi, kind}; default []): The page's slicers (at most 8); tab is the table's tab name; kind is "Values", "NumberRange" or "DateRange".
  background (record {name, blake3} or none; default none): The design behind the page (one of the dashboard's library).
  slots (list of records {name, kind, rect}; default []): The empty places of the page's design.
  views (list of records; default []): The page's saved views (named filter picks).
  allow_overlap (a saved setting; default false): The setting allow_overlap of a dashboard page; Add takes the new one's value.
  grid_per_row (a saved setting; default none): The setting grid_per_row of a dashboard page; Add takes the new one's value.
  grid_rows (a saved setting; default none): The setting grid_rows of a dashboard page; Add takes the new one's value.
  page_h (a saved setting; default none): The setting page_h of a dashboard page; Add takes the new one's value.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Dashboard.AddPage("Page 1", layout = "Columns")
Can stop with:
  - There is already a page by that title (Add), or none (Edit, Delete).
  - A page that still has KPI cards cannot be deleted: delete them first (Kpi.Delete).
  - A filter's table is not open.

Dashboard.EditPage(title, layout = {Grid = {per_row = 2}}, filters = [], background = none, slots = [], views = [], allow_overlap = false, grid_per_row = none, grid_rows = none, page_h = none, new_name = none)
Replaces the group and every setting of a dashboard page; a setting left out goes back to its default.
  title (text; required): The name of a dashboard page.
  layout ("Columns", "Free" or {Grid = {per_row = 2}}; default {Grid = {per_row = 2}}): How the cards are laid out: the 12-column grid, free places, or a grid of 1 to 4 per row.
  filters (list of records {id, label, tab, field, model, multi, kind}; default []): The page's slicers (at most 8); tab is the table's tab name; kind is "Values", "NumberRange" or "DateRange".
  background (record {name, blake3} or none; default none): The design behind the page (one of the dashboard's library).
  slots (list of records {name, kind, rect}; default []): The empty places of the page's design.
  views (list of records; default []): The page's saved views (named filter picks).
  allow_overlap (a saved setting; default false): The setting allow_overlap of a dashboard page; Add takes the new one's value.
  grid_per_row (a saved setting; default none): The setting grid_per_row of a dashboard page; Add takes the new one's value.
  grid_rows (a saved setting; default none): The setting grid_rows of a dashboard page; Add takes the new one's value.
  page_h (a saved setting; default none): The setting page_h of a dashboard page; Add takes the new one's value.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Dashboard.EditPage("Page 1", layout = "Free")
Can stop with:
  - There is already a page by that title (Add), or none (Edit, Delete).
  - A page that still has KPI cards cannot be deleted: delete them first (Kpi.Delete).
  - A filter's table is not open.

Dashboard.DeletePage(title)
Deletes a dashboard page.
  title (text; required): The name of a dashboard page.
Example: Dashboard.DeletePage("Page 1")
Can stop with:
  - There is already a page by that title (Add), or none (Edit, Delete).
  - A page that still has KPI cards cannot be deleted: delete them first (Kpi.Delete).
  - A filter's table is not open.

Dashboard.AddCard(title, page, kind = "Chart", content = "", span = none, immune = false, unit = none, slot = none, rect = none, at = none)
Adds a dashboard card (not a KPI card).
  title (text; required): The name of a dashboard card (not a KPI card).
  page (text; required): The dashboard page the card is on (its title).
  kind ("Chart", "Pivot", "Text", "TableChart", "Extended", "Slicer" or "Picture"; default "Chart"): Chart: a chart tab; Pivot: a pivot tab; Text: a text box; TableChart: a chart drawn from a table; Extended: an extended chart form; Slicer: one of the page's filters as a card; Picture: a PNG or JPEG file.
  content (tab name, file location, or a record; default ""): Chart and Pivot: the tab's name. Picture: {file}, the file's location (a backslash written twice). Text: {text, size, bold, align}. TableChart: {tab, chart}. Extended: the saved chart, tab is a tab name. Slicer: {filter, look}, the id of one of the page's filters and "List", "Dropdown" or "Buttons".
  span (record {cols, height} or none; default none): Columns (3 to 12) and height of the card on a 12-column page; none: the card kind's own size.
  immune (true or false; default false): A click on another card does not filter this one.
  unit ("Crore", "Lakh", "Million", "Billion", "Thousand", "Absolute" or none; default none): The unit a pivot card shows money in; none: the app's unit.
  slot (text or none; default none): The empty place of the page's design the card fills.
  rect (record {x, y, w, h} or none; default none): The card's place on a Free page, in page units.
  at (whole number or none; default none): Its place in the list (1 = first); none: last.
Example: Dashboard.AddCard("Branch balances", "Page 1", kind = "Chart", content = "Balance by branch", span = {cols = 6, height = 250})
Can stop with:
  - The dashboard has no page by that title.
  - The tab is not open, or two tabs have its name.
  - There is already a card by that title (Add), or none (Edit, Delete).
  - A picture's file is missing, too big, or not a PNG or JPEG.

Dashboard.EditCard(title, page, kind = "Chart", content = "", span = none, immune = false, unit = none, slot = none, rect = none, new_name = none)
Replaces the group and every setting of a dashboard card (not a KPI card); a setting left out goes back to its default.
  title (text; required): The name of a dashboard card (not a KPI card).
  page (text; required): The dashboard page the card is on (its title).
  kind ("Chart", "Pivot", "Text", "TableChart", "Extended", "Slicer" or "Picture"; default "Chart"): Chart: a chart tab; Pivot: a pivot tab; Text: a text box; TableChart: a chart drawn from a table; Extended: an extended chart form; Slicer: one of the page's filters as a card; Picture: a PNG or JPEG file.
  content (tab name, file location, or a record; default ""): Chart and Pivot: the tab's name. Picture: {file}, the file's location (a backslash written twice). Text: {text, size, bold, align}. TableChart: {tab, chart}. Extended: the saved chart, tab is a tab name. Slicer: {filter, look}, the id of one of the page's filters and "List", "Dropdown" or "Buttons".
  span (record {cols, height} or none; default none): Columns (3 to 12) and height of the card on a 12-column page; none: the card kind's own size.
  immune (true or false; default false): A click on another card does not filter this one.
  unit ("Crore", "Lakh", "Million", "Billion", "Thousand", "Absolute" or none; default none): The unit a pivot card shows money in; none: the app's unit.
  slot (text or none; default none): The empty place of the page's design the card fills.
  rect (record {x, y, w, h} or none; default none): The card's place on a Free page, in page units.
  new_name (text or none; default none): A new name for it; none: the name stays.
Example: Dashboard.EditCard("Branch balances", "Page 1", kind = "Chart", content = "Balance by branch", immune = true)
Can stop with:
  - The dashboard has no page by that title.
  - The tab is not open, or two tabs have its name.
  - There is already a card by that title (Add), or none (Edit, Delete).
  - A picture's file is missing, too big, or not a PNG or JPEG.

Dashboard.DeleteCard(title)
Deletes a dashboard card (not a KPI card).
  title (text; required): The name of a dashboard card (not a KPI card).
Example: Dashboard.DeleteCard("Branch balances")
Can stop with:
  - The dashboard has no page by that title.
  - The tab is not open, or two tabs have its name.
  - There is already a card by that title (Add), or none (Edit, Delete).
  - A picture's file is missing, too big, or not a PNG or JPEG.

Report.Settings(title = "", paper = "A4", orientation = "Portrait", data_tab = "", footer = "", hide_as_of = false, hide_page_numbers = false, watermark = "None", frozen = none, logo = none)
Sets the report's page setup, footer, watermark and frozen values. The line stands for "the report is not blank".
  title (text; default ""): The report's title; empty: the app's own.
  paper ("A4" or "Letter"; default "A4"): The paper size.
  orientation ("Portrait" or "Landscape"; default "Portrait"): The page's direction.
  data_tab (table name or empty; default ""): The table the report's measures are worked out on; empty: the table that is open.
  footer (text; default ""): The words at the left of the footer; empty: none.
  hide_as_of (true or false; default false): Leave the as-of date out of the running header.
  hide_page_numbers (true or false; default false): Leave "Page n of N" out of the footer.
  watermark ("None", "Draft" or "Confidential"; default "None"): The word written faint across every page.
  frozen (record {at, values} or none; default none): The token values fixed when the report was frozen (values: a record of token to text); none: live.
  logo (file location or none; default none): The picture (PNG or JPEG) in the report's header, read from this file; a backslash is written twice. None: no logo.
Example: Report.Settings("Board pack", orientation = "Landscape", watermark = "Draft")
Can stop with:
  - The table is not open.
  - A paper, orientation or watermark that the app does not know.
  - The logo's file is missing, too big, or not a PNG or JPEG.

Report.AddBlock(kind, content = none, width = 0, beside = false, height_mm = 0, same_height = false, unit = none, format = none, format_right = none, at = none)
Adds a block to the report.
  kind ("Heading", "Text", "KpiStrip", "Table", "Chart", "Extended", "PageBreak", "Callout", "Columns" or "SignOff"; required): What the block is.
  content (record, or none; default none): The block's settings: Heading {text}, Text {template}, KpiStrip {measures}, Table or Chart {tab} (tab name), Extended {the saved chart}, Callout {text}, Columns {left, right}, SignOff {prepared_by, approved_by, date}; PageBreak: none.
  width (whole number; default 0): Percent of the page's width (20 to 100); 0: the full width.
  beside (true or false; default false): The block sits to the right of the block before it, on the same line.
  height_mm (whole number; default 0): Height in mm; 0: as tall as its content.
  same_height (true or false; default false): The block takes the height of the tallest block on its line.
  unit ("Crore", "Lakh", "Million", "Billion", "Thousand", "Absolute" or none; default none): The unit a table block shows its amounts in; none: the app's unit.
  format (record {spans, paras} or none; default none): How the text looks. spans: records {from, to, style}, the characters from..to (0 = first) with a style {bold, italic, underline, font, size, colour, highlight}; size in points, colours as "#0F766E". paras: a record {align, list} per line; align "Left", "Centre", "Right" or "Justify", list "None", "Bullets" or "Numbers". None: plain.
  format_right (record {spans, paras} or none; default none): The same for the right box of Columns.
  at (whole number or none; default none): Its place in the report (1 = first); none: last.
Example: Report.AddBlock("Heading", content = {text = "Deposits"})
Can stop with:
  - The block's content is not what its kind reads.
  - A table or chart block's tab is not open.
  - The place is past the end of the report.

Report.EditBlock(at, kind, content = none, width = 0, beside = false, height_mm = 0, same_height = false, unit = none, format = none, format_right = none)
Replaces the block at a place: its kind and every setting; a setting left out goes back to its default.
  at (whole number; required): The block's place in the report (1 = first).
  kind ("Heading", "Text", "KpiStrip", "Table", "Chart", "Extended", "PageBreak", "Callout", "Columns" or "SignOff"; required): What the block is.
  content (record, or none; default none): The block's settings: Heading {text}, Text {template}, KpiStrip {measures}, Table or Chart {tab} (tab name), Extended {the saved chart}, Callout {text}, Columns {left, right}, SignOff {prepared_by, approved_by, date}; PageBreak: none.
  width (whole number; default 0): Percent of the page's width (20 to 100); 0: the full width.
  beside (true or false; default false): The block sits to the right of the block before it, on the same line.
  height_mm (whole number; default 0): Height in mm; 0: as tall as its content.
  same_height (true or false; default false): The block takes the height of the tallest block on its line.
  unit ("Crore", "Lakh", "Million", "Billion", "Thousand", "Absolute" or none; default none): The unit a table block shows its amounts in; none: the app's unit.
  format (record {spans, paras} or none; default none): How the text looks. spans: records {from, to, style}, the characters from..to (0 = first) with a style {bold, italic, underline, font, size, colour, highlight}; size in points, colours as "#0F766E". paras: a record {align, list} per line; align "Left", "Centre", "Right" or "Justify", list "None", "Bullets" or "Numbers". None: plain.
  format_right (record {spans, paras} or none; default none): The same for the right box of Columns.
Example: Report.EditBlock(1, "Heading", content = {text = "Deposits by branch"})
Can stop with:
  - The report has no block at that place.

Report.DeleteBlock(at)
Deletes the block at a place.
  at (whole number; required): The block's place in the report (1 = first).
Example: Report.DeleteBlock(1)
Can stop with:
  - The report has no block at that place.

```
