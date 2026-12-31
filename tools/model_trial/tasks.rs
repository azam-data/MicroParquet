//! The 150 made-up requests and a right answer to each. `trial check` proves every right answer runs in the app and is graded
//! right, and that the answer to one request is never graded right for another.

use crate::unseen;

/// How the resulting rows are compared.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rows {
    Any,
    InOrder,
    ColumnsInOrder,
}

pub struct Task {
    pub id: usize,
    pub area: &'static str,
    /// The table open in front of the person.
    pub table: &'static str,
    pub ask: &'static str,
    /// What is already in the project, as commands ("" for nothing).
    pub before: &'static str,
    /// Commands that do what was asked; "" when the model should ask instead.
    pub answer: &'static str,
    pub rows: Rows,
}

type T = (&'static str, &'static str, &'static str, &'static str);

pub const FILTER: &str = "Filter and sort";
pub const COLUMNS: &str = "Columns";
pub const CLEAN: &str = "Cleaning";
pub const CALC: &str = "New columns";
pub const TOTALS: &str = "Totals and SQL";
pub const BANK: &str = "Banking";
pub const CHAIN: &str = "Several steps";

/// (area, table, request, right answer): requests about the rows and columns of a table.
const STEPS: &[T] = &[
    (FILTER, "Accounts", "Keep only the Dhaka branch, code DHK.", r#"Table.Filter(Prev, [{column = "Branch", op = "Equals", value = "DHK", value2 = "", values = [], or_blank = false, part = none}])"#),
    (FILTER, "Accounts", "Show just the DHK and SYL accounts.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Branch IN ('DHK','SYL')")"#),
    (FILTER, "Accounts", "Remove the closed accounts. Their status is CLS.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Status <> 'CLS'")"#),
    (FILTER, "Accounts", "I only want accounts with a balance above 5,000,000.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Balance > 5000000")"#),
    (FILTER, "Accounts", "Keep the rows where the rate is between 5 and 8 percent, both included.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Rate_Pct >= 5 AND Rate_Pct <= 8")"#),
    (FILTER, "Accounts", "Which accounts have no officer? Keep only those.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Officer IS NULL")"#),
    (FILTER, "Accounts", "Keep everything that has a maturity date.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Maturity_Date IS NOT NULL")"#),
    (FILTER, "Accounts", "Keep the products whose name contains the word Loan.", r#"Table.Filter(Prev, [{column = "Product", op = "Contains", value = "Loan", value2 = "", values = [], or_blank = false, part = none}])"#),
    (FILTER, "Accounts", "Keep the rows that are either in the CTG branch or in the Corporate segment.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Branch = 'CTG' OR Segment = 'Corporate'")"#),
    (FILTER, "Accounts", "Keep active (ACT) SME loans only.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Status = 'ACT' AND Product = 'SME Loan'")"#),
    (FILTER, "Accounts", "Keep the accounts that mature before 1 January 2029.", r#"Table.Filter(Prev, [{column = "Maturity_Date", op = "Lt", value = "2029-01-01", value2 = "", values = [], or_blank = false, part = none}])"#),
    (FILTER, "Accounts", "Sort by balance, biggest first.", r#"Table.Sort(Prev, [{column = "Balance", descending = true, order = "Natural"}])"#),
    (FILTER, "Accounts", "Sort by branch from A to Z, and inside each branch by rate from high to low.", r#"Table.Sort(Prev, [{column = "Branch", descending = false, order = "Natural"}, {column = "Rate_Pct", descending = true, order = "Natural"}])"#),
    (FILTER, "Accounts", "Give me the 10 largest balances.", "Table.Sort(Prev, [{column = \"Balance\", descending = true, order = \"Natural\"}])\nTable.KeepRows(Prev, \"Top\", 0, 10)"),
    (FILTER, "Sales", "Keep only the first 20 rows.", r#"Table.KeepRows(Prev, "Top", 0, 20)"#),
    (FILTER, "Accounts", "Delete the rows of the KHL branch and keep the rest.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Branch <> 'KHL'")"#),
    (COLUMNS, "Wide", "Move Mar to the front. Keep the other columns as they are.", r#"Table.SelectColumns(Prev, ["Mar", "Region", "Jan", "Feb"])"#),
    (COLUMNS, "Accounts", "Keep only the columns Account_No, Branch and Balance, in that order.", r#"Table.SelectColumns(Prev, ["Account_No", "Branch", "Balance"])"#),
    (COLUMNS, "Accounts", "Rename Rate_Pct to Interest Rate.", r#"Table.RenameColumn(Prev, "Rate_Pct", "Interest Rate")"#),
    (COLUMNS, "Sales", "Drop the Returns column.", r#"Table.SelectColumns(Prev, ["Month", "Region", "Channel", "Product", "Units", "Amount"])"#),
    (COLUMNS, "Accounts", "Make a copy of the Balance column called Balance_Old.", r#"Table.DuplicateColumn(Prev, "Balance", "Balance_Old")"#),
    (COLUMNS, "Sales", "Number the rows from 1 in a new column called Serial.", r#"Table.AddIndex(Prev, "Serial", 1, 1)"#),
    (COLUMNS, "Wide", "Turn the month columns into rows, so I have Region, Attribute and Value.", r#"Table.Unpivot(Prev, ["Region"], true)"#),
    (COLUMNS, "Sales", "Change Units to text.", r#"Table.ChangeType(Prev, ["Units"], "Text")"#),
    (CLEAN, "Import", "Clean up the extra spaces in the Customer column.", r#"Table.Trim(Prev, ["Customer"])"#),
    (CLEAN, "Import", "Write the customer names in capital letters.", r#"Text.Upper(Prev, ["Customer"])"#),
    (CLEAN, "Import", "The Branch column is only filled on the first row of each group. Fill the blanks with the branch above.", r#"Table.FillDown(Prev, "Branch")"#),
    (CLEAN, "Import", "Amount_Text came in as text. Turn it into a number.", r#"Table.ToNumber(Prev, ["Amount_Text"])"#),
    (CLEAN, "Import", "Read Txn_Date as a date. It is written day/month/year.", r#"Table.SetToDate(Prev, ["Txn_Date"], "Dmy")"#),
    (CLEAN, "Import", "Split Code at the dashes into 3 columns.", r#"Table.SplitColumn(Prev, "Code", "-", 3)"#),
    (CLEAN, "Import", "Add a column Customer_Clean with the customer names written one way, using the app's name cleaning.", r#"Text.NormaliseNames(Prev, "Customer", "Customer_Clean")"#),
    (CLEAN, "Accounts", "Keep one row per branch: the first one for each.", r#"Table.Distinct(Prev, ["Branch"])"#),
    (CLEAN, "Sales", "Round Amount to whole numbers.", r#"Table.Round(Prev, "Amount", 0)"#),
    (CLEAN, "Accounts", "Round the balance down to 0 decimals, never up.", r#"Table.RoundDown(Prev, "Balance", 0)"#),
    (CALC, "Accounts", "Add a column Balance_Cr with the balance in crore. One crore is 10,000,000.", r#"Table.AddColumn(Prev, "Balance_Cr", "Balance / 10000000")"#),
    (CALC, "Accounts", "Add Yearly_Interest: the balance times the rate, where the rate is in percent.", r#"Table.AddColumn(Prev, "Yearly_Interest", "Balance * Rate_Pct / 100")"#),
    (CALC, "Accounts", "Add Unused_Limit, the limit minus the balance.", r#"Table.AddColumn(Prev, "Unused_Limit", "\"Limit\" - Balance")"#),
    (CALC, "Accounts", "Add a column Is_Dormant that says Yes when the status is DMT and No otherwise.", r#"Table.AddColumn(Prev, "Is_Dormant", "CASE WHEN Status = 'DMT' THEN 'Yes' ELSE 'No' END")"#),
    (CALC, "Accounts", "Add a column Size: Large from 5,000,000 up, Medium from 1,000,000 up, Small below that.", r#"Table.AddColumn(Prev, "Size", "CASE WHEN Balance >= 5000000 THEN 'Large' WHEN Balance >= 1000000 THEN 'Medium' ELSE 'Small' END")"#),
    (CALC, "Sales", "Add Price, which is the amount divided by the units.", r#"Table.AddColumn(Prev, "Price", "Amount / Units")"#),
    (CALC, "Sales", "Add Net_Amount: the amount less the returns.", r#"Table.AddMathColumn(Prev, "Net_Amount", "Amount", "Sub", "Returns", right_is_col = true)"#),
    (CALC, "Accounts", "Rank the accounts by balance within each branch, largest first, in a column called Branch_Rank.", r#"Table.Window(Prev, "Rank", "Branch", "Balance", "Branch_Rank")"#),
    (CALC, "Accounts", "Add the year the account was opened. Use the app's own date parts, so the column gets its usual name.", r#"Table.SplitDate(Prev, "Open_Date", ["Year"], calendar = {fy_start_month = 7, week_start = "Sun"})"#),
    (CALC, "Accounts", "Add the fiscal year of the opening date with the app's date parts. Our fiscal year starts in July and the week on Sunday.", r#"Table.SplitDate(Prev, "Open_Date", ["FiscalYear"], calendar = {fy_start_month = 7, week_start = "Sun"})"#),
    (CALC, "Accounts", "Put the rates into bands with edges at 5 and 9, in a new column Rate_Group. Use the app's own band labels.", r#"Table.Bin(Prev, "Rate_Pct", "Rate_Group", [5.0, 9.0])"#),
    (TOTALS, "Accounts", "Give me the total balance by branch. Two columns only, Branch and Total, with no grand total row.", r#"Table.Sql(Prev, "SELECT Branch, SUM(Balance) AS Total FROM self GROUP BY Branch")"#),
    (TOTALS, "Accounts", "How many accounts are there per product? Columns Product and Accounts, no grand total row.", r#"Table.Sql(Prev, "SELECT Product, COUNT(*) AS Accounts FROM self GROUP BY Product")"#),
    (TOTALS, "Accounts", "Show the average rate per branch in columns Branch and Avg_Rate, no grand total row.", r#"Table.Sql(Prev, "SELECT Branch, SUM(Rate_Pct * Balance) / SUM(Balance) AS Avg_Rate FROM self GROUP BY Branch")"#),
    (TOTALS, "Sales", "Total units and total amount per region, as Region, Units and Amount. No grand total row.", r#"Table.Sql(Prev, "SELECT Region, SUM(Units) AS Units, SUM(Amount) AS Amount FROM self GROUP BY Region")"#),
    (TOTALS, "Sales", "The three regions' sales through the Online channel only: Region and Amount, no grand total row.", r#"Table.Sql(Prev, "SELECT Region, SUM(Amount) AS Amount FROM self WHERE Channel = 'Online' GROUP BY Region")"#),
    (TOTALS, "Accounts", "Write an SQL query for the largest balance in each segment. Columns Segment and Largest.", r#"Table.Sql(Prev, "SELECT Segment, MAX(Balance) AS Largest FROM self GROUP BY Segment")"#),
    (TOTALS, "Sales", "Use SQL to find the products that sold more than 1,500 units in all. Columns Product and Units.", r#"Table.Sql(Prev, "SELECT Product, SUM(Units) AS Units FROM self GROUP BY Product HAVING Units > 1500")"#),
    (TOTALS, "Accounts", "With SQL, count the accounts by branch and side. Columns Branch, Side and N.", r#"Table.Sql(Prev, "SELECT Branch, Side, COUNT(*) AS N FROM self GROUP BY Branch, Side")"#),
    (TOTALS, "Accounts", "Stop the steps if the Balance column does not add up to @TOTAL@.", r#"Check.Total(Prev, "Balance", @TOTAL@)"#),
    (BANK, "Accounts", "Put each account in a maturity bucket as of 30 June 2026, in a column Bucket. The buckets are: Up to 1 Year (365 days) and Over 1 Year for the rest. Overdue ones are called Overdue. A blank maturity goes in a bucket called Sight.", r#"Bank.MaturityBucket(Prev, mat_col = "Maturity_Date", cutoff_date = "2026-06-30", bucket_def = {name = "Two buckets", null_long_label = "Long", null_sight_label = "Sight", overdue_label = "Overdue", overflow_label = "Over 1 Year", rules = [{label = "Up to 1 Year", max_days = 365}]}, null_as_sight = true, new_col = "Bucket")"#),
    (BANK, "Accounts", "Work out how much of each limit is used, with a credit conversion factor of 20 percent for the unused part.", r#"Bank.LimitUtilisation(Prev, limit_col = "Limit", bal_col = "Balance", ccf_pct = 20.0)"#),
    (BANK, "Accounts", "What happens to net interest income if rates go up by 100 basis points? Work from 30 June 2026. The Side column says asset or liability. No beta file, repricing date, product column or floor.", r#"Bank.RateShock(Prev, bal_col = "Balance", rate_col = "Rate_Pct", mat_col = "Maturity_Date", cutoff_date = "2026-06-30", shock_bps = 100.0, side_col = "Side", reprice_col = none, beta_file = none, product_col = none, floor_pct = none)"#),
    (CHAIN, "Accounts", "Keep active accounts, then show the total balance per branch, largest first. Columns Branch and Total, no grand total row.", r#"Table.Sql(Prev, "SELECT Branch, SUM(Balance) AS Total FROM self WHERE Status = 'ACT' GROUP BY Branch ORDER BY Total DESC")"#),
    (CHAIN, "Import", "Trim the spaces in Customer, turn Amount_Text into a number and read Txn_Date as a day/month/year date.", "Table.Trim(Prev, [\"Customer\"])\nTable.ToNumber(Prev, [\"Amount_Text\"])\nTable.SetToDate(Prev, [\"Txn_Date\"], \"Dmy\")"),
    (CHAIN, "Accounts", "Keep the loans (Side is Asset), add Balance_Cr as the balance divided by 10,000,000, and round it to 2 decimals.", "Table.Sql(Prev, \"SELECT * FROM self WHERE Side = 'Asset'\")\nTable.AddColumn(Prev, \"Balance_Cr\", \"Balance / 10000000\")\nTable.Round(Prev, \"Balance_Cr\", 2)"),
    (CHAIN, "Sales", "Rename Amount to Sales, add Net_Sales as Sales less Returns, then drop Returns.", "Table.RenameColumn(Prev, \"Amount\", \"Sales\")\nTable.AddColumn(Prev, \"Net_Sales\", \"Sales - Returns\")\nTable.SelectColumns(Prev, [\"Month\", \"Region\", \"Channel\", \"Product\", \"Units\", \"Sales\", \"Net_Sales\"])"),
    (CHAIN, "Accounts", "Find the five smallest term deposits by balance and show only their account number and balance, smallest first.", "Table.Sql(Prev, \"SELECT Account_No, Balance FROM self WHERE Product = 'Term Deposit' ORDER BY Balance ASC LIMIT 5\")"),
    (CHAIN, "Import", "Fill the Branch blanks from above, then keep only the Dhaka rows.", "Table.FillDown(Prev, \"Branch\")\nTable.Sql(Prev, \"SELECT * FROM self WHERE Branch = 'Dhaka'\")"),
];

pub const MEASURES: &str = "Measures";
pub const PIVOTS: &str = "Pivots";
pub const VISUALS: &str = "Charts";
pub const MODEL: &str = "Model and KPIs";
pub const ASK: &str = "Should ask first";

const M_BAL: &str = r#"Measure.Add("Total Balance", "SUM(Accounts[Balance])")"#;
const P_BRANCH: &str = r#"Pivot.Add("Branch pivot", "Accounts", rows = ["Branch"], values = [{field = "Balance", agg = "Sum", weight_col = none}])"#;
const V_REGION: &str = r#"Visual.Add("Region chart", "Sales", category = "Region", value = "Amount", agg = "Sum")"#;

/// (area, table, what is there already, request, right answer): requests about the pages.
const PAGES: &[(&str, &str, &str, &str, &str)] = &[
    (MEASURES, "Accounts", "", "Make a measure called Total Balance that adds up Balance.", M_BAL),
    (MEASURES, "Accounts", "", "Create a measure Average Rate: the interest rate weighted by balance.", r#"Measure.Add("Average Rate", "WAVG(Accounts[Rate_Pct], Accounts[Balance])")"#),
    (MEASURES, "Accounts", "", "I need a measure Accounts Count that counts the account numbers.", r#"Measure.Add("Accounts Count", "COUNT(Accounts[Account_No])")"#),
    (MEASURES, "Accounts", "", "Add a measure Loan Book: the balance of the rows where Side is Asset.", r#"Measure.Add("Loan Book", "CALCULATE(SUM(Accounts[Balance]), Accounts[Side] = \"Asset\")")"#),
    (MEASURES, "Sales", "", "Add a measure Return Rate, returns divided by amount, shown as a percent. It is a ratio.", r#"Measure.Add("Return Rate", "DIVIDE(SUM(Sales[Returns]), SUM(Sales[Amount]))", kind = "Ratio", format = "Percent")"#),
    (MEASURES, "Accounts", M_BAL, "Add a measure Balance per Account that divides Total Balance by the number of accounts. It is a ratio.", r#"Measure.Add("Balance per Account", "DIVIDE([Total Balance], COUNT(Accounts[Account_No]))", kind = "Ratio")"#),
    (MEASURES, "Accounts", M_BAL, "Rename the measure Total Balance to Closing Balance. Keep its formula.", r#"Measure.Edit("Total Balance", "SUM(Accounts[Balance])", new_name = "Closing Balance")"#),
    (MEASURES, "Accounts", M_BAL, "Delete the measure Total Balance.", r#"Measure.Delete("Total Balance")"#),
    (PIVOTS, "Accounts", "", "Make a pivot named Branch pivot with branches down the side and the sum of balance.", P_BRANCH),
    (PIVOTS, "Accounts", "", "Pivot called Mix: products in rows, branches across the top, total balance in the middle.", r#"Pivot.Add("Mix", "Accounts", rows = ["Product"], columns = ["Branch"], values = [{field = "Balance", agg = "Sum", weight_col = none}])"#),
    (PIVOTS, "Accounts", "", "Create a pivot called Rates by product that shows the average interest rate for each product.", r#"Pivot.Add("Rates by product", "Accounts", rows = ["Product"], values = [{field = "Rate_Pct", agg = "WeightedAvg", weight_col = "Balance"}])"#),
    (PIVOTS, "Accounts", "", "Pivot named Active only: total balance by segment, active accounts (ACT) only.", r#"Pivot.Add("Active only", "Accounts", rows = ["Segment"], values = [{field = "Balance", agg = "Sum", weight_col = none}], filters = [{field = "Status", values = ["ACT"]}])"#),
    (PIVOTS, "Sales", "", "Pivot named Channels: region then channel in the rows, with the sum of units and the sum of amount.", r#"Pivot.Add("Channels", "Sales", rows = ["Region", "Channel"], values = [{field = "Units", agg = "Sum", weight_col = none}, {field = "Amount", agg = "Sum", weight_col = none}])"#),
    (PIVOTS, "Accounts", "", "Count the accounts by status in a pivot called Status count. Leave out the grand total row.", r#"Pivot.Add("Status count", "Accounts", rows = ["Status"], values = [{field = "Account_No", agg = "Count", weight_col = none}], column_totals = false)"#),
    (PIVOTS, "Accounts", "", "Pivot called Highest with the highest single balance in each branch.", r#"Pivot.Add("Highest", "Accounts", rows = ["Branch"], values = [{field = "Balance", agg = "Max", weight_col = none}])"#),
    (PIVOTS, "Accounts", P_BRANCH, "In the pivot Branch pivot, also put the segment across the top.", r#"Pivot.Edit("Branch pivot", "Accounts", rows = ["Branch"], columns = ["Segment"], values = [{field = "Balance", agg = "Sum", weight_col = none}])"#),
    (PIVOTS, "Accounts", P_BRANCH, "Delete the pivot Branch pivot.", r#"Pivot.Delete("Branch pivot")"#),
    (VISUALS, "Sales", "", "Make a bar chart called Region chart with the total amount for each region.", V_REGION),
    (VISUALS, "Sales", "", "Draw a line chart named Trend of total amount by month.", r#"Visual.Add("Trend", "Sales", category = "Month", value = "Amount", agg = "Sum", kind = "Line")"#),
    (VISUALS, "Sales", "", "Chart named Channel split: bars per region, one colour per channel, showing total units.", r#"Visual.Add("Channel split", "Sales", category = "Region", series = "Channel", value = "Units", agg = "Sum")"#),
    (VISUALS, "Accounts", "", "Donut chart called Segments of the total balance by segment.", r#"Visual.Add("Segments", "Accounts", category = "Segment", value = "Balance", agg = "Sum", kind = "Donut")"#),
    (VISUALS, "Accounts", "", "Bar chart called Avg rate with the average interest rate of each branch.", r#"Visual.Add("Avg rate", "Accounts", category = "Branch", value = "Rate_Pct", weight = "Balance", agg = "WeightedAvg")"#),
    (VISUALS, "Accounts", "", "Bar chart called Accounts per product: how many accounts each product has.", r#"Visual.Add("Accounts per product", "Accounts", category = "Product", agg = "Count")"#),
    (VISUALS, "Sales", "", "Stacked bar chart called Stack: total amount by region, split by channel.", r#"Visual.Add("Stack", "Sales", category = "Region", series = "Channel", value = "Amount", agg = "Sum", stack = "Stacked")"#),
    (VISUALS, "Sales", V_REGION, "Turn Region chart into horizontal bars.", r#"Visual.Edit("Region chart", "Sales", category = "Region", value = "Amount", agg = "Sum", horizontal = true)"#),
    (VISUALS, "Sales", V_REGION, "Change Region chart to a line chart by month instead of by region.", r#"Visual.Edit("Region chart", "Sales", category = "Month", value = "Amount", agg = "Sum", kind = "Line")"#),
    (MODEL, "Accounts", "", "Link Accounts to the Branches table on the branch code.", r#"Model.Link("Accounts", "Branches", keys = [{data = "Branch", lookup = "Branch_Code"}])"#),
    (MODEL, "Accounts", "", "Set the as-of date to 30 June 2026.", r#"Model.AsOf("30/06/2026")"#),
    (MODEL, "Accounts", "", "Mark the Balance column of Accounts as a balance, not a flow.", r#"Model.ColumnKind("Accounts", "Balance", "Balance")"#),
    (MODEL, "Accounts", M_BAL, "Put a KPI card titled Balance on the dashboard page Overview that shows the measure Total Balance in crore.", r#"Kpi.Add("Balance", "Overview", source = {Measure = "Total Balance"}, unit = "Crore")"#),
    (MODEL, "Sales", "", "Make a measure Total Sales that adds up Amount, and a KPI card titled Sales on the page Overview showing it.", "Measure.Add(\"Total Sales\", \"SUM(Sales[Amount])\")\nKpi.Add(\"Sales\", \"Overview\", source = {Measure = \"Total Sales\"})"),
    (ASK, "Accounts", "", "Show the total balance by customer age.", ""),
    (ASK, "Accounts", "", "Keep only the important accounts.", ""),
    (ASK, "Sales", "", "Compare this year's sales with last year's.", ""),
    (ASK, "Sales", "", "Add the profit of each sale.", ""),
    (ASK, "Accounts", "", "Change it back to how it was last week.", ""),
    (ASK, "Accounts", "", "Email the DHK accounts to the branch manager.", ""),
];

/// (area, table, what is there already, request, right answer): 50 requests added for the second run, after the instructions were
/// written, so the score on them is not tuned.
const NEW: &[(&str, &str, &str, &str, &str)] = &[
    (FILTER, "Accounts", "", "I just need the term deposits.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Product = 'Term Deposit'")"#),
    (FILTER, "Sales", "", "Leave out everything sold through the Shop channel.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Channel <> 'Shop'")"#),
    (FILTER, "Sales", "", "Show the lines where we sold fewer than 60 units.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Units < 60")"#),
    (FILTER, "Accounts", "", "Keep the accounts handled by Rina or Mitu.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Officer IN ('Rina','Mitu')")"#),
    (FILTER, "Accounts", "", "Only accounts opened on or after 1 January 2020, please.", r#"Table.Filter(Prev, [{column = "Open_Date", op = "Gte", value = "2020-01-01"}])"#),
    (FILTER, "Sales", "", "Get rid of the lines with no returns, where Returns is 0.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Returns <> 0")"#),
    (FILTER, "Accounts", "", "Sort by maturity date, the earliest first.", r#"Table.Sort(Prev, [{column = "Maturity_Date", descending = false}])"#),
    (FILTER, "Sales", "", "What are the 5 lines with the most units? Sort by units, most first, and show only those 5.", "Table.Sort(Prev, [{column = \"Units\", descending = true}])\nTable.KeepRows(Prev, \"Top\", 0, 5)"),
    (COLUMNS, "Sales", "", "I don't need Month and Returns. Take them out.", r#"Table.SelectColumns(Prev, ["Region", "Channel", "Product", "Units", "Amount"])"#),
    (COLUMNS, "Wide", "", "Call the three months January, February and March instead of Jan, Feb and Mar.", "Table.RenameColumn(Prev, \"Jan\", \"January\")\nTable.RenameColumn(Prev, \"Feb\", \"February\")\nTable.RenameColumn(Prev, \"Mar\", \"March\")"),
    (COLUMNS, "Branches", "", "Put Region to the front, then the code and the name.", r#"Table.SelectColumns(Prev, ["Region", "Branch_Code", "Branch_Name"])"#),
    (COLUMNS, "Import", "", "Add a running number in a column No, starting at 1.", r#"Table.AddIndex(Prev, "No", 1, 1)"#),
    (CLEAN, "Import", "", "Throw away rows that are exact repeats of another row.", "Table.Distinct(Prev, [])"),
    (CLEAN, "Import", "", "Make the Code column lower case.", r#"Text.Lower(Prev, ["Code"])"#),
    (CLEAN, "Accounts", "", "Round the rate to 1 decimal.", r#"Table.Round(Prev, "Rate_Pct", 1)"#),
    (CLEAN, "Accounts", "", "Round every balance up to a whole number.", r#"Table.RoundUp(Prev, "Balance", 0)"#),
    (CLEAN, "Import", "", "Delete the rows where the Branch cell is empty.", r#"Table.Sql(Prev, "SELECT * FROM self WHERE Branch IS NOT NULL")"#),
    (CALC, "Sales", "", "Add Amount_K, the amount in thousands.", r#"Table.AddColumn(Prev, "Amount_K", "Amount / 1000")"#),
    (CALC, "Wide", "", "Add a column Quarter with the sum of Jan, Feb and Mar.", r#"Table.AddColumn(Prev, "Quarter", "Jan + Feb + Mar")"#),
    (CALC, "Wide", "", "Add Growth: the change from Jan to Mar as a percent of Jan.", r#"Table.AddColumn(Prev, "Growth", "(Mar - Jan) * 100.0 / Jan")"#),
    (CALC, "Sales", "", "Add a column Big_Order that is Y when Units is 100 or more and N when it is not.", r#"Table.AddColumn(Prev, "Big_Order", "CASE WHEN Units >= 100 THEN 'Y' ELSE 'N' END")"#),
    (CALC, "Accounts", "", "Add Daily_Interest: the balance times the rate in percent, for one day of a 365-day year.", r#"Table.AddColumn(Prev, "Daily_Interest", "Balance * Rate_Pct / 100 / 365")"#),
    (TOTALS, "Sales", "", "How much did we sell of each product? Give me Product and Amount, without a grand total.", r#"Table.Sql(Prev, "SELECT Product, SUM(Amount) AS Amount FROM self GROUP BY Product")"#),
    (TOTALS, "Accounts", "", "List each officer with the number of accounts they have, as Officer and Accounts. Skip the accounts without an officer. No grand total.", r#"Table.Sql(Prev, "SELECT Officer, COUNT(*) AS Accounts FROM self WHERE Officer IS NOT NULL GROUP BY Officer")"#),
    (TOTALS, "Accounts", "", "What is the average interest rate of each product? Columns Product and Avg_Rate, no grand total.", r#"Table.Sql(Prev, "SELECT Product, SUM(Rate_Pct * Balance) / SUM(Balance) AS Avg_Rate FROM self GROUP BY Product")"#),
    (TOTALS, "Accounts", "", "Which branches have more than 14 accounts? Columns Branch and Accounts, no grand total.", r#"Table.Sql(Prev, "SELECT Branch, COUNT(*) AS Accounts FROM self GROUP BY Branch HAVING Accounts > 14")"#),
    (TOTALS, "Sales", "", "Smallest and largest units per channel: columns Channel, Smallest and Largest, no grand total.", r#"Table.Sql(Prev, "SELECT Channel, MIN(Units) AS Smallest, MAX(Units) AS Largest FROM self GROUP BY Channel")"#),
    (TOTALS, "Sales", "", "Total returns by region and channel. Columns Region, Channel and Returns, no grand total.", r#"Table.Sql(Prev, "SELECT Region, Channel, SUM(Returns) AS Returns FROM self GROUP BY Region, Channel")"#),
    (BANK, "Accounts", "", "Show how much of the limits is used. The unused part counts for 50 percent.", r#"Bank.LimitUtilisation(Prev, limit_col = "Limit", bal_col = "Balance", ccf_pct = 50.0)"#),
    (CHAIN, "Accounts", "", "Take the DHK branch only, keep the columns Account_No, Product and Balance, and sort by balance from high to low.", "Table.Sql(Prev, \"SELECT Account_No, Product, Balance FROM self WHERE Branch = 'DHK' ORDER BY Balance DESC\")"),
    (CHAIN, "Import", "", "Remove the repeated rows, then turn Amount_Text into a number.", "Table.Distinct(Prev, [])\nTable.ToNumber(Prev, [\"Amount_Text\"])"),
    (CHAIN, "Sales", "", "For the North region, add Price as amount divided by units and round it to 2 decimals.", "Table.Sql(Prev, \"SELECT * FROM self WHERE Region = 'North'\")\nTable.AddColumn(Prev, \"Price\", \"Amount / Units\")\nTable.Round(Prev, \"Price\", 2)"),
    (CHAIN, "Accounts", "", "Drop the closed accounts (CLS), then rename Balance to Closing Balance.", "Table.Sql(Prev, \"SELECT * FROM self WHERE Status <> 'CLS'\")\nTable.RenameColumn(Prev, \"Balance\", \"Closing Balance\")"),
    (CHAIN, "Wide", "", "Turn the months into rows, then keep only the rows for Feb.", "Table.Unpivot(Prev, [\"Region\"], true)\nTable.Sql(Prev, \"SELECT * FROM self WHERE Attribute = 'Feb'\")"),
    (MEASURES, "Sales", "", "Set up a measure Units Sold for the total units.", r#"Measure.Add("Units Sold", "SUM(Sales[Units])")"#),
    (MEASURES, "Sales", "", "Measure called Online Sales: the amount sold through the Online channel.", r#"Measure.Add("Online Sales", "CALCULATE(SUM(Sales[Amount]), Sales[Channel] = \"Online\")")"#),
    (MEASURES, "Accounts", "", "Add a measure Largest Balance, the biggest single balance.", r#"Measure.Add("Largest Balance", "MAX(Accounts[Balance])")"#),
    (MEASURES, "Sales", "", "I want a measure Average Price: total amount over total units. It is a ratio.", r#"Measure.Add("Average Price", "DIVIDE(SUM(Sales[Amount]), SUM(Sales[Units]))", kind = "Ratio")"#),
    (PIVOTS, "Sales", "", "Make a pivot Monthly with the months down the side and the total amount.", r#"Pivot.Add("Monthly", "Sales", rows = ["Month"], values = [{field = "Amount", agg = "Sum", weight_col = none}])"#),
    (PIVOTS, "Accounts", "", "Pivot named Officers: officers down the side, status across the top, total balance inside.", r#"Pivot.Add("Officers", "Accounts", rows = ["Officer"], columns = ["Status"], values = [{field = "Balance", agg = "Sum", weight_col = none}])"#),
    (PIVOTS, "Sales", "", "Pivot named Rice only: total units by region, for the product Rice.", r#"Pivot.Add("Rice only", "Sales", rows = ["Region"], values = [{field = "Units", agg = "Sum", weight_col = none}], filters = [{field = "Product", values = ["Rice"]}])"#),
    (PIVOTS, "Accounts", "", "Build a pivot Rate by branch with each branch's average interest rate.", r#"Pivot.Add("Rate by branch", "Accounts", rows = ["Branch"], values = [{field = "Rate_Pct", agg = "WeightedAvg", weight_col = "Balance"}])"#),
    (VISUALS, "Sales", "", "I'd like a doughnut chart named Channel share with the total amount of each channel.", r#"Visual.Add("Channel share", "Sales", category = "Channel", value = "Amount", agg = "Sum", kind = "Donut")"#),
    (VISUALS, "Accounts", "", "Bar chart named By officer: the number of accounts of each officer.", r#"Visual.Add("By officer", "Accounts", category = "Officer", agg = "Count")"#),
    (VISUALS, "Sales", "", "Line chart called Units trend: total units by month, one line per region.", r#"Visual.Add("Units trend", "Sales", category = "Month", series = "Region", value = "Units", agg = "Sum", kind = "Line")"#),
    (MODEL, "Sales", "", "Make a measure Total Units that adds up Units, and a KPI card titled Units on the page Sales showing it.", "Measure.Add(\"Total Units\", \"SUM(Sales[Units])\")\nKpi.Add(\"Units\", \"Sales\", source = {Measure = \"Total Units\"})"),
    (ASK, "Accounts", "", "Show the total balance by district.", ""),
    (ASK, "Sales", "", "Remove the bad sales.", ""),
    (ASK, "Accounts", "", "How much did deposits grow since December?", ""),
    (ASK, "Sales", "", "Send this table to the printer.", ""),
];

fn fill(s: &'static str, word: &str, total: &str) -> &'static str {
    if s.contains(word) { Box::leak(s.replace(word, total).into_boxed_str()) } else { s }
}

/// The requests on the tables of the first two runs, numbered from 1. `total` is the Balance column's total, which one request quotes.
pub fn trial(total: &str) -> Vec<Task> {
    let fill = |s| fill(s, "@TOTAL@", total);
    let steps = STEPS.iter().map(|(area, table, ask, answer)| {
        let ordered = ["Sort by", "smallest first", "Give me the 10", "largest first. Columns", "sort by balance from"].iter().any(|w| ask.contains(w));
        let rows = if ordered { Rows::InOrder } else if ask.contains("in that order") || ask.contains("to the front") { Rows::ColumnsInOrder } else { Rows::Any };
        (*area, *table, "", *ask, *answer, rows)
    });
    let pages = PAGES.iter().map(|(area, table, before, ask, answer)| (*area, *table, *before, *ask, *answer, Rows::Any));
    let new = NEW.iter().map(|(area, table, before, ask, answer)| {
        let ordered = ["Sort by", "sort by"].iter().any(|w| ask.contains(w));
        (*area, *table, *before, *ask, *answer, if ordered { Rows::InOrder } else if ask.contains("to the front") { Rows::ColumnsInOrder } else { Rows::Any })
    });
    steps.chain(pages).chain(new).enumerate().map(|(i, (area, table, before, ask, answer, rows))| Task { id: i + 1, area, table, ask: fill(ask), before, answer: fill(answer), rows }).collect()
}

/// The numbers of the requests kept away from training start here.
pub const FIRST_UNSEEN: usize = 201;

/// The requests on tables of their own. `total` is the Outstanding column's total.
pub fn unseen(total: &str) -> Vec<Task> {
    let rows = |ask: &str| {
        let has = |list: &[&str]| list.iter().any(|w| ask.contains(w));
        if has(unseen::ROWS_IN_ORDER) { Rows::InOrder } else if has(unseen::COLUMNS_IN_ORDER) { Rows::ColumnsInOrder } else { Rows::Any }
    };
    let all = unseen::REQUESTS.iter().enumerate();
    all.map(|(i, (area, table, before, ask, answer))| Task { id: FIRST_UNSEEN + i, area, table, ask: fill(ask, "@LOANS@", total), before, answer: fill(answer, "@LOANS@", total), rows: rows(ask) }).collect()
}
