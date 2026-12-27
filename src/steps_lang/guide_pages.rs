//! v6 G3a: the guide of the commands of the pages other than Data (Model and Measures; G3b and G3c add Pivots, Visuals,
//! KPIs, Dashboard and Report here). Like the Data steps' guide, the reader and the writer use only these entries.
//! Page commands do not start with `Prev`: they change the page, not a table's rows.

use super::guide::{ArgGuide, CommandGuide};

macro_rules! arg {
    ($name:literal, $kind:literal, $about:literal) => {
        ArgGuide { name: $name, kind: $kind, default: None, about: $about }
    };
    ($name:literal, $kind:literal, = $default:literal, $about:literal) => {
        ArgGuide { name: $name, kind: $kind, default: Some($default), about: $about }
    };
}

/// The pages that have commands besides Data, in the step log's order. A page command's `kind` is its page.
pub const PAGES: &[&str] = &["Model", "Measures", "Pivots", "Visuals", "KPIs", "Dashboard", "Report"];

/// The Model page's commands.
pub const MODEL_LINK: &str = "Model.Link";
pub const MODEL_EDIT_LINK: &str = "Model.EditLink";
pub const MODEL_REMOVE_LINK: &str = "Model.RemoveLink";
pub const MODEL_AS_OF: &str = "Model.AsOf";
pub const MODEL_CALENDAR: &str = "Model.Calendar";
pub const MODEL_PLAN: &str = "Model.Plan";
pub const MODEL_EDIT_PLAN: &str = "Model.EditPlan";
pub const MODEL_REMOVE_PLAN: &str = "Model.RemovePlan";
pub const MODEL_COLUMN_KIND: &str = "Model.ColumnKind";

/// The Measures page's commands.
pub const MEASURE_ADD: &str = "Measure.Add";
pub const MEASURE_EDIT: &str = "Measure.Edit";
pub const MEASURE_DELETE: &str = "Measure.Delete";
pub const MEASURE_META: &str = "Measure.Meta";

const NO_TABLE: &str = "No open table has that name, or two do.";

/// A formula measure's settings, as the project saves them (`MeasureMeta`), with the defaults of a new measure.
macro_rules! meta_args {
    ($($extra:expr),*) => {
        &[
            arg!("name", "text", "The measure's name, as [Name] in other formulas."),
            arg!("formula", "text: a formula", "The formula, e.g. \"SUM(Deposits[Balance])\"."),
            $($extra,)*
            arg!("folder", "text or none", = "none", "The folder it is listed in on the Measures page."),
            arg!("kind", "\"Stock\", \"Flow\" or \"Ratio\"", = "\"Flow\"", "Stock: a balance, never added up across dates; Flow: amounts that add up; Ratio: never added up."),
            arg!("time_presets", "list of \"Mtd\", \"Qtd\", \"Ytd\", \"Sply\", \"Rolling3m\", \"Rolling12m\"", = "[]", "The period versions offered with it."),
            arg!("target_band", "record {red_threshold, green_threshold, higher_is_better} or none", = "none", "The red / amber / green target."),
            arg!("date_column", "column or none", = "none", "The date column a Stock measure closes on; none: the snapshot date column."),
            arg!("across_dates", "\"Closing\" or \"Average\"", = "\"Closing\"", "How a Stock measure reads its dates: the last date, or the average of every date."),
            arg!("format", "\"Currency\", \"Percent\", \"Number\" or \"Integer\"", = "\"Number\"", "How the value is shown."),
            arg!("decimals", "whole number", = "2", "Decimal places shown."),
            arg!("scale", "\"Auto\" or \"None\"", = "\"None\"", "Auto: money in the app's unit (status bar Units); None: the plain number."),
        ]
    };
}

/// Every page command, Model first, then Measures.
pub static PAGE_COMMANDS: &[CommandGuide] = &[
    CommandGuide {
        name: MODEL_LINK,
        kind: "Model",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("data_tab", "table name", "The data table (many rows per key)."),
            arg!("lookup_tab", "table name", "The lookup table (one row per key)."),
            arg!("keys", "list of records {data, lookup}", "The key columns: data is the data table's column, lookup the lookup table's."),
            arg!("unmatched_value", "column or none", = "none", "The data table's value column whose total the key check shows for keys with no match."),
            arg!("at", "whole number or none", = "none", "Its place in the list of links (1 = first); none: last."),
        ],
        about: "Links a data table to a lookup table by key columns (Data Model \u{25b8} + New Connection).",
        example: r#"Model.Link("Deposits", "Branches", keys = [{data = "Branch", lookup = "Branch_Code"}])"#,
        errors: &[NO_TABLE, "The two tables are already linked: use Model.EditLink.", "A key column is not in its table, or the two key columns hold different types."],
    },
    CommandGuide {
        name: MODEL_EDIT_LINK,
        kind: "Model",
        fixed: &[],
        by_place: 2,
        args: &[
            arg!("data_tab", "table name", "The data table of the link to change."),
            arg!("lookup_tab", "table name", "The lookup table of the link to change."),
            arg!("keys", "list of records {data, lookup}", "The key columns from now on."),
            arg!("unmatched_value", "column or none", = "none", "The value column the key check totals for unmatched keys."),
        ],
        about: "Changes the key columns of a link (Data Model \u{25b8} Edit Relationship).",
        example: r#"Model.EditLink("Deposits", "Branches", keys = [{data = "Branch", lookup = "Code"}], unmatched_value = "Balance")"#,
        errors: &[NO_TABLE, "The two tables are not linked: use Model.Link."],
    },
    CommandGuide {
        name: MODEL_REMOVE_LINK,
        kind: "Model",
        fixed: &[],
        by_place: 2,
        args: &[arg!("data_tab", "table name", "The data table of the link."), arg!("lookup_tab", "table name", "The lookup table of the link.")],
        about: "Removes a link.",
        example: r#"Model.RemoveLink("Deposits", "Branches")"#,
        errors: &[NO_TABLE, "The two tables are not linked."],
    },
    CommandGuide {
        name: MODEL_AS_OF,
        kind: "Model",
        fixed: &[],
        by_place: 1,
        args: &[arg!("date", "D/M/Y date, or \"latest\"", "The date the model's balances are read on; \"latest\": the latest date in the data.")],
        about: "Sets the model's as-of date (Data Model \u{25b8} Reporting As-Of Date).",
        example: r#"Model.AsOf("31/12/2026")"#,
        errors: &["The date is not a D/M/Y date."],
    },
    CommandGuide {
        name: MODEL_CALENDAR,
        kind: "Model",
        fixed: &[],
        by_place: 0,
        args: &[
            arg!("year_starts", "month name or none", = "none", "The first month of the fiscal year, e.g. \"July\"; none: as it is."),
            arg!("week_starts", "day name or none", = "none", "The first day of the week, e.g. \"Saturday\"; none: as it is."),
        ],
        about: "Sets the calendar's fiscal year start and week start (Data Model \u{25b8} Fiscal Year Start). The project must have a calendar.",
        example: r#"Model.Calendar(year_starts = "July", week_starts = "Saturday")"#,
        errors: &["The project has no calendar yet: turn it on in Data Model \u{25b8} Calendar set-up.", "The month or day name is not one the app knows."],
    },
    CommandGuide {
        name: MODEL_PLAN,
        kind: "Model",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("data_tab", "table name", "The data table the budget or target belongs to."),
            arg!("plan_tab", "table name", "The plan table (one row per month and key)."),
            arg!("month_column", "column", "The plan table's month column."),
            arg!("keys", "list of records {data, lookup}", = "[]", "The key columns: data is the data table's column, lookup the plan table's."),
            arg!("at", "whole number or none", = "none", "Its place in the list of plans (1 = first); none: last."),
        ],
        about: "Links a budget or target table to a data table by month and keys (Ctrl+K \u{25b8} Model links \u{25b8} Add budget table).",
        example: r#"Model.Plan("Deposits", "Budget", "Month", keys = [{data = "Branch", lookup = "Branch"}])"#,
        errors: &[NO_TABLE, "The plan table is already linked to that data table: use Model.EditPlan."],
    },
    CommandGuide {
        name: MODEL_EDIT_PLAN,
        kind: "Model",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("data_tab", "table name", "The data table of the plan to change."),
            arg!("plan_tab", "table name", "The plan table of the plan to change."),
            arg!("month_column", "column", "The plan table's month column from now on."),
            arg!("keys", "list of records {data, lookup}", = "[]", "The key columns from now on."),
        ],
        about: "Changes the month column and keys of a plan.",
        example: r#"Model.EditPlan("Deposits", "Budget", "Month", keys = [])"#,
        errors: &[NO_TABLE, "The plan table is not linked to that data table: use Model.Plan."],
    },
    CommandGuide {
        name: MODEL_REMOVE_PLAN,
        kind: "Model",
        fixed: &[],
        by_place: 2,
        args: &[arg!("data_tab", "table name", "The data table of the plan."), arg!("plan_tab", "table name", "The plan table.")],
        about: "Removes a plan link.",
        example: r#"Model.RemovePlan("Deposits", "Budget")"#,
        errors: &[NO_TABLE, "The plan table is not linked to that data table."],
    },
    CommandGuide {
        name: MODEL_COLUMN_KIND,
        kind: "Model",
        fixed: &[],
        by_place: 3,
        args: &[
            arg!("table", "table name", "The data table."),
            arg!("column", "column", "A number column of it."),
            arg!("kind", "\"Balance\", \"Flow\", \"YtdBalance\" or none", "What the column is: a balance on a date, an amount in a period, a year-to-date balance; none: untagged."),
        ],
        about: "Tags a column as a balance or a flow (Ctrl+K \u{25b8} Model measures \u{25b8} Columns), so time values add it up the right way.",
        example: r#"Model.ColumnKind("Deposits", "Balance", "Balance")"#,
        errors: &[NO_TABLE, "The kind is not one the app knows."],
    },
    CommandGuide {
        name: MEASURE_ADD,
        kind: "Measures",
        fixed: &[],
        by_place: 2,
        args: meta_args!(arg!("at", "whole number or none", = "none", "Its place in the list (1 = first); none: last.")),
        about: "Adds a formula measure with its settings (Measures \u{25b8} + New).",
        example: r#"Measure.Add("Closing balance", "SUM(Deposits[Balance])", kind = "Stock", format = "Currency", scale = "Auto")"#,
        errors: &["A measure by that name already exists.", "The formula has a syntax error, uses a measure that is not there, or uses itself."],
    },
    CommandGuide {
        name: MEASURE_EDIT,
        kind: "Measures",
        fixed: &[],
        by_place: 2,
        args: meta_args!(arg!("new_name", "text or none", = "none", "A new name for it; none: the name stays.")),
        about: "Replaces a formula measure's formula and settings; a setting left out goes back to its default.",
        example: r#"Measure.Edit("Closing balance", "SUM(Deposits[Balance])", kind = "Stock", folder = "Balances")"#,
        errors: &["There is no formula measure by that name."],
    },
    CommandGuide {
        name: MEASURE_DELETE,
        kind: "Measures",
        fixed: &[],
        by_place: 1,
        args: &[arg!("name", "text", "The formula measure to delete.")],
        about: "Deletes a formula measure.",
        example: r#"Measure.Delete("Closing balance")"#,
        errors: &["There is no formula measure by that name.", "A pivot, KPI card or other measure uses it."],
    },
    CommandGuide {
        name: MEASURE_META,
        kind: "Measures",
        fixed: &[],
        by_place: 1,
        args: &[
            arg!("name", "text", "A column, ratio or plan measure of the model."),
            arg!("folder", "text or none", = "none", "The folder it is listed in."),
            arg!("time_presets", "list of period names", = "[]", "The period versions offered with it."),
            arg!("target_band", "record {red_threshold, green_threshold, higher_is_better} or none", = "none", "The red / amber / green target."),
            arg!("format", "\"Currency\", \"Percent\", \"Number\" or \"Integer\"", = "\"Number\"", "How the value is shown."),
            arg!("decimals", "whole number", = "2", "Decimal places shown."),
            arg!("scale", "\"Auto\" or \"None\"", = "\"None\"", "Auto: money in the app's unit; None: the plain number."),
        ],
        about: "Sets the folder, target and display of a model measure (not a formula measure); all left out takes them off.",
        example: r#"Measure.Meta("Total balance", folder = "Balances", format = "Currency")"#,
        errors: &["The model has no column, ratio or plan measure by that name."],
    },
];

/// Every page command: the ones written above, then the Pivots, Visuals and KPIs pages' (v6 G3b), whose arguments are built from
/// their saved settings (`record_page::guides`).
pub fn all_commands() -> &'static [CommandGuide] {
    static ALL: std::sync::OnceLock<Vec<CommandGuide>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        use super::record_page::guides;
        let mut v: Vec<CommandGuide> = PAGE_COMMANDS.to_vec();
        for k in [&super::pivot_cmds::KIND, &super::visual_cmds::KIND, &super::kpi_cmds::KIND, &super::model_measure_cmds::COLUMN_KIND, &super::model_measure_cmds::RATIO_KIND, &super::model_measure_cmds::PLAN_KIND] {
            v.extend(guides(k));
        }
        v.extend(super::dashboard_cmds::guides());
        v.extend(super::report_cmds::guides());
        v
    })
}

/// The guide entry of page command `name`.
pub fn page_command(name: &str) -> Option<&'static CommandGuide> {
    all_commands().iter().find(|c| c.name == name)
}

/// True for a page command's guide entry (it does not start with `Prev`).
pub fn is_page_command(c: &CommandGuide) -> bool {
    PAGES.contains(&c.kind)
}

/// The page whose commands start like `command` ("Model.Link" is the Model page's), if it is a page command's prefix.
pub fn page_of(command: &str) -> Option<&'static str> {
    let prefix = command.split_once('.').map(|(p, _)| p)?;
    all_commands().iter().find(|c| c.name.split_once('.').map(|(p, _)| p) == Some(prefix)).map(|c| c.kind)
}
