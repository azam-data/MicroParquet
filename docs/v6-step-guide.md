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

Table.Pivot(Prev, rows = [], columns = [], values = [], filters = [], row_totals = true, column_totals = true, subtotals = false, show_as = "NoCalculation", scale = "Global", sort_by_value = none, field_orders = [], date_fields = [], model_fields = [], layout = "SideBySide", data_tab = "")
Makes a pivot table: rows, columns, values and filters, with totals.
  rows (list of columns; default []): The fields down the side.
  columns (list of columns; default []): The fields across the top.
  values (list of records {field, agg, weight_col}; default []): The numbers. agg is one of Sum, Count, CountDistinct, Average, Min, Max, WeightedAvg, Formula; weight_col is the weight (or none).
  filters (list of records {field, values}; default []): Fields that limit the rows, each with the values kept.
  row_totals (yes/no; default true): Shows a total column at the right.
  column_totals (yes/no; default true): Shows a total row at the bottom.
  subtotals (yes/no; default false): Shows a subtotal after each group.
  show_as (one of: NoCalculation, PctOfRowTotal, PctOfColumnTotal, PctOfGrandTotal; default "NoCalculation"): Shows values as they are or as a share of a total.
  scale (one of: Global, Plain, Thousand, Lakh, Million, Crore, Billion; default "Global"): The unit of the numbers; Global follows the app's unit.
  sort_by_value (record {value_index, descending} or none; default none): Sorts the rows by one of the values.
  field_orders (list of records {field, order}; default []): The sort order of each field (Natural, Tenor or a sort list).
  date_fields (list of records; default []): Date parts used as fields.
  model_fields (list of records; default []): Columns of linked model tables used as fields.
  layout (SideBySide or {Nested = {blank_line_after_group}}; default "SideBySide"): Tabular (side by side) or Compact (nested) rows; the numbers are the same.
  data_tab (text; default ""): The data tab the pivot was made on (its key in the project).
Example: Table.Pivot(Prev, rows = ["Brancd"], values = [{agg = "Sum", field = "Balance", weight_col = none}])
Can stop with:
  - A column it names is not in the table at this step: pick it again, or check an earlier rename.
  - A value is a text column but its total needs numbers.
  - A weighted average has no weight column.

Table.Sql(Prev, query, tables = [])
Runs an SQL query on the table (Polars SQL).
  query (text; required): The SQL query. The table before is called self; a table linked in the Model is read by its tab name, in double quotes when it has a space.
  tables (list of records {name, columns}; default []): The Model tables the query reads, with the columns each had when the step was saved. A table that is gone or has lost a column stops the step.
Example: Table.Sql(Prev, "SELECT * FROM self ORDER BY Balance DESC")
Can stop with:
  - The query has a mistake: the message names it.
  - A table it reads is not in the Model, is called the same as another, or has lost a column.

Table.Python(Prev, script, tables = [])
Runs a Python script on the table with the Python pack (a separate process, Parquet in and out).
  script (text; required): The Python script. The table before is df; a table linked in the Model is pivotry.table("tab name"); hand back the result with pivotry.output(...), or leave it in df.
  tables (list of records {name, columns}; default []): The Model tables the script reads, with the columns each had when the step was saved. A table that is gone or has lost a column stops the step.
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

```
