//! v6 E1: the guide of the step language, kept next to the code that reads and writes it.
//!
//! Each Data step kind has one entry (or several, when one kind is written as several commands, like Round, Round up and
//! Round down). The reader and the writer use these entries, so the guide is the language: a command, argument or default
//! that is not here cannot be read or written. `tests/v6_e1_step_language.rs` fails when a step kind has no entry, when an
//! entry's arguments are not exactly the step's saved fields, or when its example does not read back to itself.

/// One argument of a command.
#[derive(Debug)]
pub struct ArgGuide {
    /// The name, as in the project file.
    pub name: &'static str,
    /// What kind of value it takes, in plain words.
    pub kind: &'static str,
    /// The value used when the argument is left out, as written in the language. `None`: the argument must be given.
    pub default: Option<&'static str>,
    pub about: &'static str,
}

/// One command of the step language.
#[derive(Debug, Clone, Copy)]
pub struct CommandGuide {
    /// As written: `Page.Command`.
    pub name: &'static str,
    /// The step kind it makes, as saved in the project file.
    pub kind: &'static str,
    /// Saved fields the command name decides (not written as arguments), each with its value in the language.
    pub fixed: &'static [(&'static str, &'static str)],
    /// How many of the first arguments are written by their place, without `name =`.
    pub by_place: usize,
    pub args: &'static [ArgGuide],
    /// What the step does.
    pub about: &'static str,
    /// One line that reads back to the same step.
    pub example: &'static str,
    /// The errors the step can stop with when it runs.
    pub errors: &'static [&'static str],
}

macro_rules! arg {
    ($name:literal, $kind:literal, $about:literal) => {
        ArgGuide { name: $name, kind: $kind, default: None, about: $about }
    };
    ($name:literal, $kind:literal, = $default:literal, $about:literal) => {
        ArgGuide { name: $name, kind: $kind, default: Some($default), about: $about }
    };
}

const NO_COLUMN: &str = "A column it names is not in the table at this step: pick it again, or check an earlier rename.";

/// The commands of the steps every edition has.
pub static COMMANDS: &[CommandGuide] = &[
    CommandGuide {
        name: "Table.SelectColumns",
        kind: "SelectAndReorderColumns",
        fixed: &[],
        by_place: 1,
        args: &[arg!("cols", "list of columns", "The columns to keep, in the order they will be shown. Every other column is removed.")],
        about: "Keeps only the listed columns, in the listed order.",
        example: r#"Table.SelectColumns(Prev, ["Branch", "Balance", "Int Rate"])"#,
        errors: &[NO_COLUMN],
    },
    CommandGuide {
        name: "Table.RenameColumn",
        kind: "RenameColumn",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("old_name", "column", "The column to rename."),
            arg!("new_name", "text", "Its new name. It must not be the name of another column."),
        ],
        about: "Gives one column a new name.",
        example: r#"Table.RenameColumn(Prev, "Brancd", "Branch")"#,
        errors: &[NO_COLUMN, "Another column already has the new name."],
    },
    CommandGuide {
        name: "Table.ToNumber",
        kind: "ConvertToNumber",
        fixed: &[],
        by_place: 1,
        args: &[arg!("columns", "list of columns", "Text columns to read as numbers (Float64), with the rules of a number column in Columns and types.")],
        about: "Reads text columns as numbers (\"Set to Number\").",
        example: r#"Table.ToNumber(Prev, ["Balance"])"#,
        errors: &["Set to Number: a column does not exist at this step.", "A value is not a number: the step stops and names it instead of leaving it blank."],
    },
    CommandGuide {
        name: "Table.FilterColumn",
        kind: "FilterRows",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("column", "column", "The column to test."),
            arg!("operator", "one of: Eq, NotEq, Gt, Gte, Lt, Lte, Contains, StartsWith, IsNull, IsNotNull, InList, NotInList", "How to compare."),
            arg!("value", "text", "The value to compare with (for InList, values split by commas). Empty for IsNull and IsNotNull."),
            arg!("keep_matching", "yes/no", = "true", "true keeps the rows that match; false deletes them."),
        ],
        about: "A filter with one condition (made by older versions; Table.Filter is the filter the app makes now).",
        example: r#"Table.FilterColumn(Prev, "Brancd", "NotEq", "XXX")"#,
        errors: &[NO_COLUMN, "The value does not fit the column's type (e.g. text for a number column)."],
    },
    CommandGuide {
        name: "Table.Filter",
        kind: "FilterGroup",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("conditions", "list of records {column, op, value, value2, values, or_blank, part}", "The conditions. op is one of Equals, NotEquals, Gt, Gte, Lt, Lte, Between, Contains, StartsWith, EndsWith, InList, NotInList, IsBlank, IsNotBlank. value2 is the upper end for Between; values is the list for InList and NotInList; part is a date part (or none)."),
            arg!("join", "one of: And, Or", = "\"And\"", "And: a row must meet every condition. Or: any one."),
            arg!("keep_matching", "yes/no", = "true", "true keeps the matching rows; false deletes them. A row whose test is unknown (a blank compared with a value) never matches."),
        ],
        about: "Keeps (or deletes) the rows that meet the conditions.",
        example: r#"Table.Filter(Prev, [{column = "Brancd", op = "InList", or_blank = false, part = none, value = "", value2 = "", values = ["DHK", "SYL"]}])"#,
        errors: &["Filter: column was not found. Pick it again in the filter editor.", "A value does not fit the column's type, or a date is not YYYY-MM-DD."],
    },
    CommandGuide {
        name: "Table.Sort",
        kind: "SortRows",
        fixed: &[],
        by_place: 1,
        args: &[arg!("levels", "list of records {column, descending, order}", "The sort columns, first one first. order is Natural, Tenor or {List = {…}} (a sort list).")],
        about: "Sorts the rows by one or more columns. Blanks always go last; rows that tie keep their order.",
        example: r#"Table.Sort(Prev, [{column = "Balance", descending = true, order = "Natural"}])"#,
        errors: &["Sort: column was not found. Pick it again in the sort editor."],
    },
    CommandGuide {
        name: "Table.AddConditionalColumn",
        kind: "ConditionalColumn",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("new_col", "text", "The name of the new column."),
            arg!("rules", "list of records {col_name, op, compare_val, compare_is_col, values, output_val}", "The rules, tried in order; the first that matches gives the value. op is one of Eq, NotEq, Gt, Gte, Lt, Lte, Contains, StartsWith, IsNull, IsNotNull, InList, NotInList."),
            arg!("fallback", "text", "The value when no rule matches."),
            arg!("output_as_float", "yes/no", = "false", "true makes the new column a number column."),
            arg!("blank_result", "FallThrough or {Result = \"text\"}", = "\"FallThrough\"", "What a rule gives when a column it compares is blank: go on to the next rule, or this value."),
        ],
        about: "Adds a column whose value comes from if/then rules.",
        example: r#"Table.AddConditionalColumn(Prev, "Is_Dormant", rules = [{col_name = "Acstat", compare_is_col = false, compare_val = "DMT", op = "Eq", output_val = "Y", values = []}], fallback = "N")"#,
        errors: &["Column was not found. Check the column chosen in this conditional column.", "A number column is asked for but a value is not a number."],
    },
    CommandGuide {
        name: "Table.AddMathColumn",
        kind: "MathFormula",
        fixed: &[],
        by_place: 4,
        args: &[
            arg!("new_col", "text", "The name of the new column."),
            arg!("left_col", "column", "The number column on the left."),
            arg!("op", "one of: Add, Sub, Mul, Div", "+, −, × or ÷."),
            arg!("right_val_or_col", "text", "A number, or a column name when right_is_col is true."),
            arg!("right_is_col", "yes/no", = "false", "true when the right side is a column."),
        ],
        about: "Adds a column worked out from a number column and a number or another column.",
        example: r#"Table.AddMathColumn(Prev, "Balance_Cr", "Balance", "Div", "10000000")"#,
        errors: &[NO_COLUMN, "The right side is not a number.", "A column used is not a number column."],
    },
    CommandGuide {
        name: "Text.NormaliseNames",
        kind: "NormalizeEntity",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("source_col", "column", "The text column with names."),
            arg!("new_col", "text", "The name of the new column with the cleaned names."),
        ],
        about: "Adds a column with names written one way (case, spaces and legal endings like Ltd made the same).",
        example: r#"Text.NormaliseNames(Prev, "Acttit", "Acttit_Norm")"#,
        errors: &[NO_COLUMN],
    },
    CommandGuide {
        name: "Text.CleanLineBreaks",
        kind: "CleanLineBreaks",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("columns", "list of columns", = "[]", "The text columns to clean; [] means every text column."),
            arg!("trim_all", "yes/no", = "false", "true also trims the spaces at the ends of every text value."),
        ],
        about: "Replaces line breaks inside text values with one space and trims the values that had one.",
        example: r#"Text.CleanLineBreaks(Prev, ["Address"], trim_all = true)"#,
        errors: &["Clean line breaks: the column was not found. Choose the columns again.", "Clean line breaks: a column is not text. Choose text columns only."],
    },
    CommandGuide {
        name: "Table.Group",
        kind: "GroupByPivot",
        fixed: &[],
        by_place: 0,
        args: &[
            arg!("group_cols", "list of columns", "The columns to group by."),
            arg!("aggs", "list of records {target_col, func, weight_col, alias, format_spec}", "The totals. func is one of Sum, Count, Mean, Min, Max, WeightedAvg, PctOfTotal; weight_col is the weight for WeightedAvg (or none)."),
            arg!("pivot_col", "column or none", = "none", "A column whose values become columns."),
            arg!("sort_by_col", "column or none", = "none", "Sorts the result by this column, largest first."),
            arg!("top_n", "whole number or none", = "none", "Keeps only this many rows after sorting."),
        ],
        about: "Groups rows and adds totals (made by older versions; Table.Pivot is the pivot the app makes now).",
        example: r#"Table.Group(Prev, group_cols = ["Branch"], aggs = [{alias = "Total_Balance", format_spec = {decimals = 2, fmt_type = "Auto"}, func = "Sum", target_col = "Balance", weight_col = none}])"#,
        errors: &[NO_COLUMN, "A weighted average has no weight column."],
    },
    CommandGuide {
        name: "Table.Pivot",
        kind: "PivotTable",
        fixed: &[],
        by_place: 0,
        args: &[
            arg!("rows", "list of columns", = "[]", "The fields down the side."),
            arg!("columns", "list of columns", = "[]", "The fields across the top."),
            arg!("values", "list of records {field, agg, weight_col, look}", = "[]", "The numbers. agg is one of Sum, Count, CountDistinct, Average, Min, Max, WeightedAvg, Formula; weight_col is the weight (or none); look (optional) is {show_as, scale, decimals}: show_as is NoCalculation, PctOfRowTotal, PctOfColumnTotal or PctOfGrandTotal, scale is Global, Plain, Thousand, Lakh, Million, Crore or Billion."),
            arg!("filters", "list of records {field, values}", = "[]", "Fields that limit the rows, each with the values kept."),
            arg!("row_totals", "yes/no", = "true", "Shows a total column at the right."),
            arg!("column_totals", "yes/no", = "true", "Shows a total row at the bottom."),
            arg!("subtotals", "yes/no", = "false", "Shows a subtotal after each group."),
            arg!("sort_by_value", "record {value_index, descending} or none", = "none", "Sorts the rows by one of the values."),
            arg!("field_orders", "list of records {field, order, descending}", = "[]", "The sort order of each field (Natural, Tenor or a sort list); descending = true turns it round."),
            arg!("date_fields", "list of records", = "[]", "Date parts used as fields."),
            arg!("model_fields", "list of records", = "[]", "Columns of linked model tables used as fields."),
            arg!("layout", "SideBySide, Outline or {Nested = {blank_line_after_group}}", = "\"SideBySide\"", "Tabular (side by side), Outline or Compact (nested) rows; the numbers are the same."),
            arg!("data_tab", "text", = "\"\"", "The data tab the pivot was made on (its key in the project)."),
            arg!("display", "record {totals_top, hide_repeats, data_bars, heatmap, sparklines, spark_field, collapsed}", = "{}", "What the Pivots page draws on the numbers: the total's place, repeated labels, data bars, heatmap, sparklines and folded groups."),
        ],
        about: "Makes a pivot table: rows, columns, values and filters, with totals.",
        example: r#"Table.Pivot(Prev, rows = ["Brancd"], values = [{agg = "Sum", field = "Balance", weight_col = none}])"#,
        errors: &[NO_COLUMN, "A value is a text column but its total needs numbers.", "A weighted average has no weight column."],
    },
    CommandGuide {
        name: "Table.Sql",
        kind: "SqlQuery",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("query", "text", "The SQL query. The table before is called self; another table is read by its nickname, or by its tab name when the Model links it (in double quotes when it has a space)."),
            arg!("tables", "list of records {name, columns, own}", = "[]", "The other tables the query reads, with the columns each had when the step was saved; own = true is the table's own nickname. A table that is gone or has lost a column stops the step."),
        ],
        about: "Runs an SQL query on the table (Polars SQL).",
        example: r#"Table.Sql(Prev, "SELECT * FROM self ORDER BY Balance DESC")"#,
        errors: &["The query has a mistake: the message names it.", "A table it reads is not in the Model, is called the same as another, or has lost a column."],
    },
    CommandGuide {
        name: "Table.Python",
        kind: "PythonScript",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("script", "text", "The Python script. The table before is df; another table is its nickname, or pivotry.table(\"tab name\") when the Model links it; hand back the result with pivotry.output(...), or leave it in df."),
            arg!("tables", "list of records {name, columns, own}", = "[]", "The other tables the script reads, with the columns each had when the step was saved; own = true is the table's own nickname. A table that is gone or has lost a column stops the step."),
        ],
        about: "Runs a Python script on the table with the Python pack (a separate process, Parquet in and out).",
        example: r#"Table.Python(Prev, "df = df.filter(pl.col(\"Balance\") > 0)")"#,
        errors: &["Python is not installed or cannot start: the message says what to ask IT.", "The script stops: the message names the line and the error.", "The script runs longer than the time limit."],
    },
    CommandGuide {
        name: "Table.SplitDate",
        kind: "SplitDate",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("column", "column", "The date column."),
            arg!("parts", "list of: Year, Quarter, YearQuarter, Month, MonthNumber, MonthYear, WeekOfYear, WeekStarting, DayName, DayOfMonth, Date, FiscalYear, FiscalQuarter, FiscalMonth", "The parts to add, one column each."),
            arg!("calendar", "record {fy_start_month, week_start}", "The calendar the step was made with (the month the fiscal year starts, the first day of the week)."),
            arg!("prefix", "text", = "\"\"", "The start of the new column names; \"\" uses the column's name."),
        ],
        about: "Adds one column per date part (year, month, fiscal quarter …). A blank date gives blank parts.",
        example: r#"Table.SplitDate(Prev, "Open Date", ["Year", "FiscalYear"], calendar = {fy_start_month = 7, week_start = "Mon"})"#,
        errors: &["Split date: the column was not found.", "Split date: tick at least one part.", "Split date: a new column's name is already taken. Change the prefix."],
    },
    CommandGuide {
        name: "Table.Round",
        kind: "RoundColumn",
        fixed: &[("mode", "\"Nearest\"")],
        by_place: 2,
        args: &[
            arg!("column", "column", "The number column, rounded in place."),
            arg!("places", "whole number 0 to 6", "Decimal places."),
        ],
        about: "Rounds a number column to the nearest (half away from zero).",
        example: r#"Table.Round(Prev, "Balance", 2)"#,
        errors: &[NO_COLUMN, "The column is not a number column."],
    },
    CommandGuide {
        name: "Table.RoundUp",
        kind: "RoundColumn",
        fixed: &[("mode", "\"Up\"")],
        by_place: 2,
        args: &[
            arg!("column", "column", "The number column, rounded in place."),
            arg!("places", "whole number 0 to 6", "Decimal places."),
        ],
        about: "Rounds a number column away from zero.",
        example: r#"Table.RoundUp(Prev, "Balance", 0)"#,
        errors: &[NO_COLUMN, "The column is not a number column."],
    },
    CommandGuide {
        name: "Table.RoundDown",
        kind: "RoundColumn",
        fixed: &[("mode", "\"Down\"")],
        by_place: 2,
        args: &[
            arg!("column", "column", "The number column, rounded in place."),
            arg!("places", "whole number 0 to 6", "Decimal places."),
        ],
        about: "Rounds a number column toward zero.",
        example: r#"Table.RoundDown(Prev, "Balance", 0)"#,
        errors: &[NO_COLUMN, "The column is not a number column."],
    },
    CommandGuide {
        name: "Text.Upper",
        kind: "ChangeCase",
        fixed: &[("case", "\"Upper\"")],
        by_place: 1,
        args: &[arg!("columns", "list of columns", = "[]", "The text columns to change in place; [] means every text column.")],
        about: "Puts the text of the columns in capitals (Data \u{25b8} Transform \u{25b8} UPPERCASE).",
        example: r#"Text.Upper(Prev, ["Counterparty"])"#,
        errors: &[NO_COLUMN, "Uppercase: a column is not text. Pick text columns only."],
    },
    CommandGuide {
        name: "Text.Lower",
        kind: "ChangeCase",
        fixed: &[("case", "\"Lower\"")],
        by_place: 1,
        args: &[arg!("columns", "list of columns", = "[]", "The text columns to change in place; [] means every text column.")],
        about: "Puts the text of the columns in small letters.",
        example: r#"Text.Lower(Prev, ["Email"])"#,
        errors: &[NO_COLUMN, "Lowercase: a column is not text. Pick text columns only."],
    },
    CommandGuide {
        name: "Table.Trim",
        kind: "TrimText",
        fixed: &[],
        by_place: 1,
        args: &[arg!("columns", "list of columns", = "[]", "The text columns to clean in place; [] means every text column.")],
        about: "Cuts the spaces at the ends of each value and makes every run of spaces, tabs or line breaks inside it one space (Data \u{25b8} Transform \u{25b8} Trim & Clean).",
        example: r#"Table.Trim(Prev, ["Counterparty", "Segment"])"#,
        errors: &[NO_COLUMN, "Trim: a column is not text. Pick text columns only."],
    },
    CommandGuide {
        name: "Table.AddColumn",
        kind: "FormulaColumn",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("new_col", "text", "The new column's name. The table must not have a column by that name."),
            arg!("formula", "text: an SQL expression", "Worked out on each row, e.g. \"(Rate_Pct - Cost_Of_Funds) * 100\" or \"CASE WHEN Balance > 0 THEN 'Asset' ELSE 'Liability' END\". A column name with spaces goes in double quotes inside it."),
        ],
        about: "Adds a column worked out from a formula on each row.",
        example: r#"Table.AddColumn(Prev, "Spread_Bps", "(Rate_Pct - Cost_Of_Funds) * 100")"#,
        errors: &["Add column: the table already has a column by that name.", "Add column: the formula could not be read.", "Add column: the formula uses a column that is not in the table at this step, or mixes text and numbers."],
    },
    CommandGuide {
        name: "Check.Total",
        kind: "CheckTotal",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("column", "number column", "The column to add up."),
            arg!("expected", "number", "The total it must have, e.g. the control total of the source report."),
            arg!("tolerance", "number 0 or more", = "0.005", "The difference allowed, either way."),
        ],
        about: "Stops the steps when the column's total is not the expected one; otherwise the table goes on unchanged (Data \u{25b8} Transform \u{25b8} Check total).",
        example: r#"Check.Total(Prev, "Balance", 2099558191.43)"#,
        errors: &[NO_COLUMN, "Check total: the column is not a number column.", "Check total stopped the steps: the total is not the expected one."],
    },
    CommandGuide {
        name: "Table.RemoveBlankRows",
        kind: "RemoveBlankRows",
        fixed: &[],
        by_place: 0,
        args: &[
        ],
        about: "Drops the rows where every cell is blank.",
        example: r#"Table.RemoveBlankRows(Prev)"#,
        errors: &["The table could not be read."],
    },
    CommandGuide {
        name: "Table.Distinct",
        kind: "RemoveDuplicateRows",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("columns", "list of columns", "The columns that must all match for a row to be a repeat; [] compares whole rows."),
        ],
        about: "Keeps the first of each set of repeated rows.",
        example: r#"Table.Distinct(Prev, ["Account_ID"])"#,
        errors: &[NO_COLUMN],
    },
    CommandGuide {
        name: "Table.KeepRows",
        kind: "KeepRows",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("keep", "Top, Bottom or Range", "Which rows to keep."),
            arg!("first", "whole number", "For Range, the first row kept (the first row of the table is 1)."),
            arg!("count", "whole number 1 or more", "How many rows to keep."),
        ],
        about: "Keeps the top rows, the bottom rows or a range of rows.",
        example: r#"Table.KeepRows(Prev, "Top", 0, 100)"#,
        errors: &["Keep rows: the number of rows must be 1 or more."],
    },
    CommandGuide {
        name: "Table.PromoteHeaders",
        kind: "PromoteHeaders",
        fixed: &[],
        by_place: 0,
        args: &[
        ],
        about: "Uses the first row as the column names and drops it. A blank name becomes Column N; a repeated one gets a number.",
        example: r#"Table.PromoteHeaders(Prev)"#,
        errors: &["Use first row as headers: the table has no rows."],
    },
    CommandGuide {
        name: "Table.Unpivot",
        kind: "Unpivot",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("columns", "list of columns", "The columns to unpivot, or with others = true the columns to keep."),
            arg!("others", "true or false", "true: unpivot every column except the listed ones."),
        ],
        about: "Turns columns into Attribute and Value rows. Columns of different types become decimal numbers when all are numbers, else text.",
        example: r#"Table.Unpivot(Prev, ["Region"], true)"#,
        errors: &[NO_COLUMN, "Unpivot: the table already has an Attribute or Value column."],
    },
    CommandGuide {
        name: "Table.FillDown",
        kind: "FillDown",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("column", "column", "The column whose blanks take the value above."),
        ],
        about: "Fills each blank cell of a column with the value above it.",
        example: r#"Table.FillDown(Prev, "Branch")"#,
        errors: &[NO_COLUMN],
    },
    CommandGuide {
        name: "Table.SetToDate",
        kind: "ConvertToDate",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("columns", "list of text columns", "The columns to read as dates."),
            arg!("order", "Dmy, Mdy or Iso", "How the dates are written."),
        ],
        about: "Reads text columns as dates. A value that is not a date stops the step.",
        example: r#"Table.SetToDate(Prev, ["Open Date"], "Dmy")"#,
        errors: &[NO_COLUMN, "Set to Date stopped: a value is not a date."],
    },
    CommandGuide {
        name: "Table.ChangeType",
        kind: "ChangeType",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("columns", "list of columns", "The columns to change."),
            arg!("to", "Text, Whole, Decimal or Date", "The new type. For a text date use Table.SetToDate, which says how the dates are written."),
        ],
        about: "Changes the type of columns: text, whole number, decimal number or date. A value that does not fit stops the step.",
        example: r#"Table.ChangeType(Prev, ["Term Months"], "Text")"#,
        errors: &[NO_COLUMN, "Change type stopped: a value does not fit the new type, for example 2.5 as a whole number."],
    },
    CommandGuide {
        name: "Table.SplitColumn",
        kind: "SplitColumn",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("column", "text column", "The column to split."),
            arg!("delimiter", "text", "The text to split at."),
            arg!("parts", "whole number 2 to 20", "How many columns to make."),
        ],
        about: "Splits a text column into numbered columns. A value with more parts than columns stops the step.",
        example: r#"Table.SplitColumn(Prev, "Code", "-", 3)"#,
        errors: &[NO_COLUMN, "Split Column stopped: a value has more parts than the columns."],
    },
    CommandGuide {
        name: "Table.Bin",
        kind: "BinColumn",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("column", "number column", "The column to put into groups."),
            arg!("new_col", "text", "The new column's name."),
            arg!("edges", "list of numbers", "Where one group ends and the next starts, smallest first."),
        ],
        about: "Adds a column that names the group each number falls in.",
        example: r#"Table.Bin(Prev, "Rate", "Rate_Band", [6.0, 9.0])"#,
        errors: &[NO_COLUMN, "Bin / Bucket: the edges must go from the smallest to the largest."],
    },
    CommandGuide {
        name: "Table.AddIndex",
        kind: "IndexColumn",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("new_col", "text", "The new column's name."),
            arg!("start", "whole number", "The first number."),
            arg!("step", "whole number", "What each row adds."),
        ],
        about: "Adds a row number column.",
        example: r#"Table.AddIndex(Prev, "Row_Index", 1, 1)"#,
        errors: &["Index Column: the table already has a column by that name."],
    },
    CommandGuide {
        name: "Table.DuplicateColumn",
        kind: "DuplicateColumn",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("column", "column", "The column to copy."),
            arg!("new_col", "text", "The copy's name."),
        ],
        about: "Adds a copy of a column.",
        example: r#"Table.DuplicateColumn(Prev, "Balance", "Balance_Copy")"#,
        errors: &[NO_COLUMN],
    },
    CommandGuide {
        name: "Table.Window",
        kind: "WindowColumn",
        fixed: &[],
        by_place: 4,
        args: &[
            arg!("func", "Rank, RunningTotal or PercentRank", "What to work out, largest order value first."),
            arg!("partition", "column or \"\"", "Work it out separately for each value of this column; \"\" for the whole table."),
            arg!("order", "number or date column", "The column that sets the order."),
            arg!("new_col", "text", "The new column's name."),
        ],
        about: "Ranks rows, or adds up a running total, within each group.",
        example: r#"Table.Window(Prev, "Rank", "Segment", "Balance", "Segment_Rank")"#,
        errors: &[NO_COLUMN, "Window / Rank: a rate is not added up."],
    },
];

/// The rules every command shares, shown at the top of the guide.
pub const GENERAL: &str = "Every step is written Page.Command(Prev, …): Prev is the table the step before gives. \
Arguments come by their place first, then as name = value, in any order. Values: \"text\" (with \\\" and \\n inside), \
numbers like 2, -0.5 or 2099558191.43 (no commas), true, false, none, lists [a, b] and records {name = value}. \
An argument with a default can be left out. off = true writes a step that is turned off. // starts a note.";

/// The rules of the other pages' commands (v6 G3a), shown before them in the guide.
pub const PAGES_GENERAL: &str = "The Model, Measures, Pivots, Visuals, KPIs, Dashboard and Report pages are written as commands too, Page.Command(…), without Prev: \
together they are the page as it is now (the step log editor shows them, and Apply changes makes the page match them). \
Tables are named by their tab name. A change on those pages is the commands between the page before and after it.";

/// The guide of one command, as plain text: syntax, arguments with their kind and default, example, what it does, errors.
pub fn command_text(c: &CommandGuide) -> String {
    let mut sig: Vec<String> = if super::guide_pages::is_page_command(c) { Vec::new() } else { vec!["Prev".to_string()] };
    for (i, a) in c.args.iter().enumerate() {
        sig.push(match (i < c.by_place, a.default) {
            (true, None) => a.name.to_string(),
            (true, Some(d)) | (false, Some(d)) => format!("{} = {}", a.name, d),
            (false, None) => format!("{} = …", a.name),
        });
    }
    let mut out = format!("{}({})\n{}\n", c.name, sig.join(", "), c.about);
    for a in c.args {
        let default = a.default.map_or("required".to_string(), |d| format!("default {d}"));
        out.push_str(&format!("  {} ({}; {}): {}\n", a.name, a.kind, default, a.about));
    }
    out.push_str(&format!("Example: {}\n", c.example));
    if !c.errors.is_empty() {
        out.push_str("Can stop with:\n");
        for e in c.errors {
            out.push_str(&format!("  - {e}\n"));
        }
    }
    out
}
