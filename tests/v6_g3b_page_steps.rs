//! v6 G3b: the Pivots, Visuals and KPIs pages, the model's plans and column tags, and the column, ratio and plan measures as
//! written commands. The rules (as for G3a): a page's state written and read back is the same state; the commands of a change,
//! run on the state before, give exactly the state after; every guide example reads; every default is the saved default.

use micro_parquet::charts::spec::{ChartAgg, ChartSpec};
use micro_parquet::dates::{CalendarSettings, DatePart};
use micro_parquet::kpi::{KpiSource, KpiSpec, KpiUnit};
use micro_parquet::measures::{ColumnKind, ColumnTag, NamedMeasure, PlanShow, Sign, Term};
use micro_parquet::model::{AsOf, KeyPair, PlanLink};
use micro_parquet::models::{PivotAgg, PivotLayout, PivotSpec, PivotValue, TimeAgg};
use micro_parquet::steps_lang::guide_pages::{self as gp, all_commands};
use micro_parquet::steps_lang::measure_cmds::{self as mc, MeasuresState};
use micro_parquet::steps_lang::model_cmds::{self as mo, ModelState};
use micro_parquet::steps_lang::pages::Names;
use micro_parquet::steps_lang::record_page::{self as rp, Entry, Kind, ListState};
use micro_parquet::steps_lang::{kpi_cmds, model_measure_cmds as mm, pivot_cmds, syntax, visual_cmds};

fn names() -> Names {
    Names::new(vec![("Deposits".into(), Some("t1".into()), 1), ("Branches".into(), Some("t2".into()), 2), ("Budget".into(), Some("t3".into()), 3), ("Loans".into(), None, 4)])
}

fn sum(field: &str) -> PivotValue {
    PivotValue { field: field.into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }
}

fn pivot(name: &str, rows: &[&str], table: &str) -> Entry {
    let spec = PivotSpec { rows: rows.iter().map(|r| r.to_string()).collect(), values: vec![sum("Balance")], row_totals: true, column_totals: true, data_tab: table.into(), ..Default::default() };
    pivot_cmds::entry(name, &spec).expect("entry")
}

fn visual(name: &str, cat: &str, table: &str) -> Entry {
    visual_cmds::entry(name, table, &ChartSpec { category: cat.into(), value: Some("Balance".into()), agg: ChartAgg::Sum, ..Default::default() }).expect("entry")
}

fn card(title: &str, page: &str, measure: &str) -> Entry {
    kpi_cmds::entry(title, page, &KpiSpec { title: title.into(), source: KpiSource::Measure(measure.into()), ..Default::default() }).expect("entry")
}

fn list(items: Vec<Entry>) -> ListState {
    ListState { items }
}

fn run(k: &Kind, before: &ListState, lines: &[String]) -> ListState {
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        rp::apply(k, &mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    s
}

/// The commands of the change give exactly the state after; the whole state reads back to itself.
fn exact(k: &Kind, before: &ListState, after: &ListState) -> Vec<String> {
    let lines = rp::diff(k, before, after, &names()).expect("written");
    assert_eq!(&run(k, before, &lines), after, "the commands {lines:?} do not give the state after");
    let text = rp::write_state(k, after, &names()).expect("written");
    let again = rp::read_state(k, &syntax::read_calls(&text).expect("reads"), &names()).expect("reads");
    assert_eq!(&again, after, "{text}");
    lines
}

#[test]
fn g3b_pivot_changes_are_written_as_commands_that_give_exactly_the_change() {
    let k = &pivot_cmds::KIND;
    let a = list(vec![pivot("By bucket", &["Bucket"], "t1"), pivot("By branch", &["Branch"], "t1")]);
    // an edit in place, with a new name
    let mut b = a.clone();
    b.items[0] = pivot("By bucket and branch", &["Bucket", "Branch"], "t1");
    let lines = exact(k, &a, &b);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(r#"Pivot.Edit("By bucket", "Deposits", rows = ["Bucket", "Branch"]"#) && lines[0].ends_with(r#"new_name = "By bucket and branch")"#), "{lines:?}");
    // added first and in the middle, deleted, moved to another table, reordered
    let mut c = a.clone();
    c.items.insert(0, pivot("New", &["Region"], "t2"));
    exact(k, &a, &c);
    let mut d = a.clone();
    d.items.remove(0);
    assert_eq!(exact(k, &a, &d), [r#"Pivot.Delete("By bucket")"#]);
    let mut e = a.clone();
    e.items[1] = pivot("By branch", &["Branch"], "t2");
    exact(k, &a, &e);
    let swapped = list(vec![a.items[1].clone(), a.items[0].clone()]);
    exact(k, &a, &swapped);
    exact(k, &list(vec![]), &a);
    // a setting that is not the default is written, one that is, is left out
    let line = rp::write_state(k, &a, &names()).expect("written");
    assert_eq!(line.lines().next(), Some(r#"Pivot.Add("By bucket", "Deposits", rows = ["Bucket"], values = [{agg = "Sum", field = "Balance", weight_col = none}])"#));
}

#[test]
fn g3b_a_pivot_with_every_kind_of_setting_reads_back_to_the_same_pivot() {
    let spec = PivotSpec {
        rows: vec!["Bucket".into(), "Open Date \u{b7} Month".into()],
        columns: vec!["Bank".into()],
        values: vec![PivotValue { field: "Rate".into(), agg: PivotAgg::WeightedAvg, weight_col: Some("Balance".into()), time: None, ..Default::default() }, sum("Balance")],
        filters: vec![micro_parquet::models::PivotFilter { field: "Bank".into(), values: vec![Some("A".into()), None] }],
        row_totals: false,
        column_totals: true,
        subtotals: true,
        layout: PivotLayout::Nested { blank_line_after_group: true },
        date_fields: vec![micro_parquet::dates::DateFieldRef { name: "Open Date \u{b7} Month".into(), column: "Open Date".into(), part: DatePart::Month, calendar: CalendarSettings::default() }],
        data_tab: "t1".into(),
        ..Default::default()
    };
    let e = pivot_cmds::entry("Mix", &spec).expect("entry");
    let s = list(vec![e]);
    exact(&pivot_cmds::KIND, &list(vec![]), &s);
    assert_eq!(pivot_cmds::spec(&s.items[0]).expect("spec"), spec);
    // a pivot made outside a project has no table: it cannot be written
    let e = pivot_cmds::entry("Loose", &PivotSpec::default()).expect_err("no table");
    assert!(format!("{e:#}").contains("has no table in the project"), "{e:#}");
}

#[test]
fn g3b_visual_and_kpi_changes_give_exactly_the_change() {
    let k = &visual_cmds::KIND;
    let a = list(vec![visual("By bucket", "Bucket", "t1"), visual("By branch", "Branch", "t2")]);
    let mut b = a.clone();
    let mut spec = visual_cmds::spec(&a.items[0]).expect("spec");
    spec.horizontal = true;
    spec.top_n = 7;
    spec.average_line = true;
    spec.title = "Deposits by bucket".into();
    b.items[0] = visual_cmds::entry("By bucket", "t1", &spec).expect("entry");
    let lines = exact(k, &a, &b);
    assert!(lines[0].contains("horizontal = true") && lines[0].contains("average_line = true") && lines[0].contains("top_n = 7"), "{lines:?}");
    assert_eq!(visual_cmds::spec(&b.items[0]).expect("spec"), spec);
    exact(k, &b, &a);
    exact(k, &a, &list(vec![]));
    let k = &kpi_cmds::KIND;
    let a = list(vec![card("Total deposits", "Page 1", "Closing balance"), card("Cost of funds", "Page 1", "CoF")]);
    let mut b = a.clone();
    let mut spec = kpi_cmds::spec(&a.items[0]).expect("spec");
    spec.unit = KpiUnit::Lakh;
    spec.decimals = 0;
    b.items[0] = kpi_cmds::entry("Total deposits", "Page 2", &spec).expect("entry");
    exact(k, &a, &b);
    let mut c = a.clone();
    c.items.insert(1, card("Loans", "Page 1", "Closing balance"));
    c.items.remove(0);
    exact(k, &a, &c);
    // a card on a column of a table: the table is named by its tab name
    let on_column = KpiSpec { title: "Rows".into(), source: KpiSource::Value { tab: "t1".into(), value: sum("Balance") }, ..Default::default() };
    let s = list(vec![kpi_cmds::entry("Rows", "Page 1", &on_column).expect("entry")]);
    exact(k, &list(vec![]), &s);
    assert!(rp::write_state(k, &s, &names()).expect("written").contains(r#"{Value = {tab = "Deposits""#));
}

#[test]
fn g3b_a_mistake_in_a_line_is_refused_with_its_line() {
    let k = &pivot_cmds::KIND;
    let err = |text: &str| {
        let calls = syntax::read_calls(text).expect("reads");
        let mut s = list(vec![pivot("By bucket", &["Bucket"], "t1")]);
        calls.iter().find_map(|c| rp::apply(k, &mut s, c, &names()).err()).map(|e| format!("{e:#}")).expect("refused")
    };
    assert!(err(r#"Pivot.Add("X", "Nowhere", rows = ["A"])"#).contains("Line 1: no open table is named \"Nowhere\""));
    assert!(err(r#"Pivot.Add("By bucket", "Deposits")"#).contains("already one named \"By bucket\""));
    assert!(err(r#"Pivot.Edit("Ghost", "Deposits")"#).contains("no item named \"Ghost\""));
    assert!(err(r#"Pivot.Delete("Ghost")"#).contains("no item named \"Ghost\" to delete"));
    assert!(err(r#"Pivot.Add("X", "Deposits", colours = ["A"])"#).contains("has no argument colours"));
    assert!(err("Pivot.Add(\"A\", \"Deposits\")\nPivot.Add(\"B\", \"Deposits\", at = 9)").contains("at must be a whole number from 1 to"));
}

#[test]
fn g3b_two_items_with_one_name_cannot_be_written() {
    let s = list(vec![pivot("Same", &["A"], "t1"), pivot("Same", &["B"], "t1")]);
    let e = rp::write_state(&pivot_cmds::KIND, &s, &names()).expect_err("refused");
    assert!(format!("{e:#}").contains("Two of the Pivots are named \"Same\""), "{e:#}");
    // a table that is not open cannot be named
    let e = rp::write_state(&pivot_cmds::KIND, &list(vec![pivot("Lost", &["A"], "t9")]), &names()).expect_err("refused");
    assert!(format!("{e:#}").contains("not open"), "{e:#}");
}

fn base(name: &str, tab: &str, column: &str) -> NamedMeasure {
    NamedMeasure::Base { name: name.into(), tab: tab.into(), column: column.into(), aggregation: TimeAgg::ClosingBalance, filters: Vec::new(), sign: Sign::Plus, weight: None }
}

fn flow(name: &str, tab: &str, column: &str) -> NamedMeasure {
    NamedMeasure::Base { name: name.into(), tab: tab.into(), column: column.into(), aggregation: TimeAgg::TotalFlow, filters: Vec::new(), sign: Sign::Plus, weight: None }
}

fn ratio(name: &str, tab: &str, num: &str, den: &str) -> NamedMeasure {
    NamedMeasure::Ratio { name: name.into(), tab: tab.into(), numerator: vec![Term { measure: num.into(), sign: Sign::Plus }], denominator: vec![Term { measure: den.into(), sign: Sign::Plus }], annualise: Some(micro_parquet::measures::DayCount::Actual365), format: Default::default() }
}

fn plan_measure(name: &str, tab: &str, actual: &str) -> NamedMeasure {
    NamedMeasure::Plan { name: name.into(), tab: tab.into(), plan_tab: "t3".into(), column: "Amount".into(), agg: Default::default(), show: PlanShow::Variance, actual: actual.into() }
}

fn measures(model: Vec<NamedMeasure>) -> MeasuresState {
    MeasuresState { formulas: Vec::new(), model: mm::sorted(model), meta: Default::default() }
}

fn exact_measures(before: &MeasuresState, after: &MeasuresState) -> Vec<String> {
    let lines = mc::diff(before, after, &names()).expect("written");
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        mc::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    assert_eq!(&s, after, "the commands {lines:?} do not give the state after");
    let text = mc::write_state(after, &names()).expect("written");
    assert_eq!(&mc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads"), after, "{text}");
    lines
}

#[test]
fn g3b_column_ratio_and_plan_measures_are_commands() {
    let a = measures(vec![base("Closing balance", "t1", "Balance"), flow("Interest", "t1", "Interest"), ratio("Cost of funds", "t1", "Interest", "Closing balance"), plan_measure("Budget gap", "t1", "Closing balance")]);
    let mut b = a.clone();
    b.model[1] = NamedMeasure::Base { name: "Interest".into(), tab: "t1".into(), column: "Interest".into(), aggregation: TimeAgg::TotalFlow, filters: Vec::new(), sign: Sign::Minus, weight: None };
    let lines = exact_measures(&a, &b);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with(r#"Measure.Column("Interest", "Deposits", column = "Interest", aggregation = "TotalFlow""#), "{lines:?}");
    // a rename is a delete and an add in its place; a delete; a new one first
    let mut c = a.clone();
    c.model[0] = base("Closing", "t1", "Balance");
    let lines = exact_measures(&a, &c);
    assert_eq!(lines[0], r#"Measure.Delete("Closing balance")"#);
    let mut d = a.clone();
    d.model.remove(2);
    assert_eq!(exact_measures(&a, &d), [r#"Measure.Delete("Cost of funds")"#]);
    exact_measures(&measures(vec![]), &a);
    let text = mc::write_state(&a, &names()).expect("written");
    assert!(text.contains(r#"Measure.Plan("Budget gap", "Deposits", plan_tab = "Budget", column = "Amount", show = "Variance", actual = "Closing balance")"#), "{text}");
    // the checks are the Measures dialog's
    assert_eq!(mc::check(&a), Ok(()));
    let mut twice = a.clone();
    twice.model.push(base("Interest", "t1", "Other"));
    assert!(mc::check(&twice).expect_err("refused").contains("already exists"));
    let mut blank = a.clone();
    blank.model.push(base("Empty", "t1", ""));
    assert!(mc::check(&blank).expect_err("refused").contains("pick the column"));
    let mut no_num = a.clone();
    no_num.model.push(NamedMeasure::Ratio { name: "R".into(), tab: "t1".into(), numerator: vec![], denominator: vec![], annualise: None, format: Default::default() });
    assert!(mc::check(&no_num).expect_err("refused").contains("numerator"));
}

#[test]
fn g3b_plans_and_column_tags_are_model_commands() {
    let plan = |data: &str, plan: &str| PlanLink { data_tab: data.into(), plan_tab: plan.into(), month_column: "Month".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Branch".into() }] };
    let state = |plans: Vec<PlanLink>, kinds: Vec<ColumnKind>| ModelState { links: Vec::new(), as_of: AsOf::Latest, calendar: None, plans, column_kinds: mo::sorted_kinds(kinds) };
    let kind = |tab: &str, column: &str, kind: ColumnTag| ColumnKind { tab: tab.into(), column: column.into(), kind };
    let a = state(vec![plan("t1", "t3")], vec![kind("t1", "Balance", ColumnTag::Balance)]);
    let check = |before: &ModelState, after: &ModelState| -> Vec<String> {
        let lines = mo::diff(before, after, &names()).expect("written");
        let mut s = before.clone();
        for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
            mo::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
        }
        assert_eq!(&s, after, "{lines:?}");
        let text = mo::write_state(after, &names()).expect("written");
        assert_eq!(&mo::read_state(&syntax::read_calls(&text).expect("reads"), None, &names()).expect("reads"), after, "{text}");
        lines
    };
    let mut b = a.clone();
    b.plans[0].month_column = "Period".into();
    b.plans.push(plan("t1", "t2"));
    b.column_kinds = mo::sorted_kinds(vec![kind("t1", "Balance", ColumnTag::Flow), kind("t1", "Interest", ColumnTag::YtdBalance)]);
    let lines = check(&a, &b);
    assert!(lines.contains(&r#"Model.ColumnKind("Deposits", "Balance", "Flow")"#.to_string()), "{lines:?}");
    let mut c = b.clone();
    c.plans.remove(0);
    c.column_kinds.remove(0);
    let lines = check(&b, &c);
    assert!(lines.contains(&r#"Model.RemovePlan("Deposits", "Budget")"#.to_string()) && lines.contains(&r#"Model.ColumnKind("Deposits", "Balance", none)"#.to_string()), "{lines:?}");
    check(&state(vec![], vec![]), &b);
}

#[test]
fn g3b_every_example_reads_and_every_default_is_the_saved_default() {
    for k in [&pivot_cmds::KIND, &visual_cmds::KIND, &kpi_cmds::KIND] {
        let (group, other) = if k.group_is_table { ("Deposits", "t1") } else { ("Page 1", "Page 1") };
        let _ = (group, other);
        let seed = list(vec![Entry { name: k.example_delete.split('"').nth(1).unwrap_or("").to_string(), group: if k.group_is_table { "t1".into() } else { "Page 1".into() }, rec: (k.defaults)() }]);
        for (cmd, example) in [(k.add, k.example_add), (k.edit, k.example_edit), (k.delete, k.example_delete)] {
            let calls = syntax::read_calls(example).expect(example);
            assert_eq!((calls.len(), calls[0].command.as_str()), (1, cmd), "{example}");
            let mut s = if cmd == k.add { list(vec![]) } else { seed.clone() };
            rp::apply(k, &mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{example}: {e:#}"));
        }
        // every saved setting is an argument with the new item's value as its default
        let defaults = (k.defaults)();
        let g = gp::page_command(k.add).expect("guide");
        for (field, value) in &defaults {
            if k.skip.contains(&field.as_str()) {
                continue;
            }
            let a = g.args.iter().find(|a| a.name == field).unwrap_or_else(|| panic!("{} lacks {field}", k.add));
            assert_eq!(&syntax::read_value(a.default.expect("a default")).expect("reads"), value, "{}: {field}", k.add);
        }
    }
    for k in mm::kinds() {
        let calls = syntax::read_calls(k.example_add).expect(k.example_add);
        let mut s = MeasuresState::default();
        mc::apply(&mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", k.example_add));
        assert_eq!(s.model.len(), 1);
    }
    for name in [gp::MODEL_PLAN, gp::MODEL_EDIT_PLAN, gp::MODEL_REMOVE_PLAN, gp::MODEL_COLUMN_KIND] {
        let c = gp::page_command(name).expect(name);
        let calls = syntax::read_calls(c.example).expect(name);
        let mut s = ModelState { links: Vec::new(), as_of: AsOf::Latest, calendar: None, plans: vec![PlanLink { data_tab: "t1".into(), plan_tab: "t3".into(), month_column: "M".into(), keys: vec![] }], column_kinds: Vec::new() };
        if name == gp::MODEL_PLAN {
            s.plans.clear();
        }
        mo::apply(&mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", c.example));
    }
    // the guide lists every page's commands, and a command belongs to its page
    for (cmd, page) in [("Pivot.Add", "Pivots"), ("Visual.Edit", "Visuals"), ("Kpi.Delete", "KPIs"), ("Measure.Ratio", "Measures"), ("Model.Plan", "Model")] {
        assert_eq!(gp::page_of(cmd), Some(page), "{cmd}");
        assert!(all_commands().iter().any(|c| c.name == cmd), "{cmd}");
    }
}
