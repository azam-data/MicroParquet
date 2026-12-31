//! Made-up files that use the saved format as widely as possible: every step, chart form, card, report block, measure and setting
//! that a project can hold. `v6_file_format.rs` writes them once per format and checks for ever after that they still open.

use micro_parquet::blueprint::TabName;
use micro_parquet::change::LogLine;
use micro_parquet::charts::spec::*;
use micro_parquet::dash_columns::CardSpan;
use micro_parquet::dashboard::*;
use micro_parquet::dates::{CalendarSettings, DateFieldRef, DatePart};
use micro_parquet::kpi::*;
use micro_parquet::charts::looks::{ChartPalette, Marks, RoundShape};
use micro_parquet::designs::{DesignPick, DesignUse, LookKind, OnlyRows};
use micro_parquet::measures::*;
use micro_parquet::model::*;
use micro_parquet::models::*;
use micro_parquet::project::*;
use micro_parquet::recipes::{RecipeField, RecipePick, RecipeUse, Takes};
use micro_parquet::report_studio::*;
use micro_parquet::saved_code::{CodeCell, CodeKind, SavedCode};
use micro_parquet::charts::data::ChartData;
use micro_parquet::slides::content::{KpiText, Line, SlideData, TableText};
use micro_parquet::slides::*;
use micro_parquet::slicers::{SlicerKind, SlicerLook, SlicerSpec};
use micro_parquet::split_tables::{MasterSpec, SplitPart, SplitSpec};
use micro_parquet::steps_lang;
use micro_parquet::tool_runs::*;
use serde_json::json;

/// The version the samples say they were saved by: not the app's own, so that a new app version changes no sample.
const APP: &str = "sample";

pub fn steps(banking: bool) -> Vec<TransformStep> {
    let mut v: Vec<TransformStep> = steps_lang::commands()
        .filter(|c| c.name.starts_with("Bank.") == banking)
        .map(|c| steps_lang::read_step(c.example).unwrap_or_else(|e| panic!("{}: {e:#}", c.name)))
        .collect();
    let last = v.last().cloned().expect("there are steps");
    v.push(TransformStep::Skipped { step: Box::new(last) });
    v
}

fn field(part: DatePart) -> DateFieldRef {
    DateFieldRef { name: format!("Open Date \u{b7} {part:?}"), column: "Open Date".into(), part, calendar: CalendarSettings::default() }
}

fn region() -> ModelFieldRef {
    ModelFieldRef { name: "Branches \u{b7} Region".into(), data_tab: "loans".into(), lookup_tab: "branches".into(), link_name: "Loans \u{2192} Branches".into(), column: "Region".into() }
}

fn time() -> TimeValue {
    TimeValue { agg: TimeAgg::AverageBalance, window: TimeWindow::Ytd, shift: TimeShift::Sply, show: TimeShow::PercentChange, partial: TimePartial::FullPeriod, smooth: Smooth::Moving3 }
}

fn pivot() -> PivotSpec {
    let value = |agg: PivotAgg| PivotValue { field: "Balance".into(), agg, weight_col: None, time: None, look: ValueLook { show_as: PivotShowAs::PctOfRowTotal, scale: PivotScale::Lakh, decimals: Some(1) } };
    let mut values: Vec<PivotValue> = PivotAgg::all().iter().cloned().map(value).collect();
    values.push(PivotValue { field: "Rate".into(), agg: PivotAgg::WeightedAvg, weight_col: Some("Balance".into()), time: Some(time()), look: ValueLook::default() });
    PivotSpec {
        rows: vec!["Branch".into(), region().name],
        columns: vec![field(DatePart::MonthYear).name],
        values,
        filters: vec![PivotFilter { field: "Branch".into(), values: vec![Some("Dhaka".into()), None] }],
        row_totals: false,
        column_totals: true,
        subtotals: true,
        sort_by_value: Some(PivotSortByValue { value_index: 1, descending: true }),
        field_orders: vec![PivotFieldOrder { descending: true, field: "Branch".into(), order: micro_parquet::sort_lists::SortOrder::Tenor }],
        date_fields: vec![field(DatePart::MonthYear), field(DatePart::FiscalYear)],
        model_fields: vec![region()],
        layout: PivotLayout::Nested { blank_line_after_group: true },
        data_tab: "loans".into(),
        display: PivotDisplay { totals_top: true, hide_repeats: true, data_bars: true, heatmap: true, sparklines: true, spark_field: "Branch".into(), collapsed: vec![vec![Some("Dhaka".into()), None]] },
    }
}

/// One chart of each form; the first uses every setting.
pub fn charts() -> Vec<ChartSpec> {
    let mut all: Vec<ChartSpec> = ChartKind::all().iter().map(|k| ChartSpec { kind: *k, category: "Branch".into(), value: Some("Balance".into()), ..Default::default() }).collect();
    let mut c = all[0].clone();
    let measure = MeasureSpec { column: Some("Rate".into()), agg: ChartAgg::WeightedAvg, weight: Some("Balance".into()), label: "Rate".into(), pct: true, time: Some(time()), ..Default::default() };
    c.series = Some("Wing".into());
    c.weight = Some("Balance".into());
    c.time = Some(time());
    c.by_value = true;
    c.measures = vec![measure.clone(), MeasureSpec::default()];
    c.size = Some(measure);
    c.facet = Some("Wing".into());
    c.panels = vec![PanelSpec { kind: ChartKind::Line, measures: vec![0], title: "Rate".into(), single: true }];
    c.horizontal = true;
    c.bins = Some(8);
    c.title = "Balance by branch".into();
    c.subtitle = "Synthetic".into();
    c.footnote = "Made-up numbers".into();
    c.takeaway = "Dhaka leads".into();
    c.ref_lines = Status::all().iter().map(|s| RefLine { value: 5.0, label: s.label().into(), status: *s, panel: 0 }).collect();
    c.ref_bands = vec![RefBand { from: 1.0, to: 2.0, label: "Core".into(), panel: 0, status: Some(Status::Good) }];
    c.limit_ticks = vec![LimitTick { panel: 0, category: "Dhaka".into(), value: 3.0, status: Status::Critical, breach: "Breach".into() }];
    c.bar_status = vec![BarStatus { category: "Dhaka".into(), status: Status::Warning, label: "Below".into() }];
    c.limit_note = "red ticks: limits".into();
    c.highlight = Some("Dhaka".into());
    c.advanced_json = "{}".into();
    c.labels = LabelSpec { decimals: Some(1), percent: false, ..Default::default() };
    c.donut_top = Some(5);
    c.category_part = Some(field(DatePart::Quarter));
    c.category_model = Some(region());
    c.drill = vec![DrillLevel::column("Branch"), DrillLevel::of_part(&field(DatePart::Year)), DrillLevel::of_model(&region())];
    c.drill_path = vec![("Branch".into(), Some("Dhaka".into()))];
    c.annotations = vec![ChartNote { category: "Dhaka".into(), text: "Moved in March".into() }];
    c.target = Some(ChartTarget { value: 5.0, unit: KpiUnit::Crore, direction: micro_parquet::target::Direction::Down, label: "Limit".into(), ..Default::default() });
    c.forecast = Some(Default::default());
    c.average_line = true;
    c.trend = true;
    c.sort_ascending = true;
    c.order_descending = true;
    c.style = Some(StylePreset::DenseAnalytical);
    c.palette = ChartPalette::Colourful;
    c.marks = Marks { smooth: true, no_dots: true, round_bars: true, round: RoundShape::HalfDonut };
    c.filters = vec![FilterCondition { column: "Branch".into(), op: CondOp::InList, values: vec!["Dhaka".into()], ..Default::default() }];
    c.bullet = true;
    c.value_models = vec![region()];
    c.python = Some(PythonChart { script: "print(1)".into(), tables: vec![micro_parquet::linked_tables::StepTable { name: "Loans".into(), columns: vec!["Balance".into()], own: false }], last: Some(picture()) });
    all.insert(0, c);
    all
}

fn picture() -> ImageSpec {
    ImageSpec { name: "logo.png".into(), png_b64: "aGk=".into(), w: 1, h: 1, file: "logo.png".into() }
}

fn chart_recipe() -> RecipeUse {
    let field = |key: &str, takes: Takes| RecipeField { key: key.into(), label: "Group".into(), about: "Any column".into(), takes, total: takes == Takes::Number, optional: takes == Takes::Date };
    RecipeUse {
        name: "Bars".into(), author: "A".into(), licence: "MIT".into(), text: "{\"mark\":\"bar\"}".into(), fields: vec![field("a", Takes::Any), field("b", Takes::Number), field("c", Takes::Date)], every_row: true,
        picks: vec![RecipePick { field: "a".into(), column: "Branch".into(), total: false }, RecipePick { field: "b".into(), column: "Balance".into(), total: true }],
    }
}

fn design() -> DesignUse {
    DesignUse { id: "packed".into(), picks: vec![DesignPick { role: "n".into(), column: "Branch".into() }], only: Some(OnlyRows { column: "Wing".into(), value: "Main".into() }), look: LookKind::Colourful }
}

fn extended() -> SavedExtendedChart {
    SavedExtendedChart {
        id: "x1".into(), title: "Pace".into(), kind: "Gauge".into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Rate".into(), date_col: "Open Date".into(), end_col: "Maturity".into(),
        level2_col: "Wing".into(), target_col: "Limit".into(), target: Some(7.5), rate_cols: vec!["Rate".into()], weight_col: "Balance".into(), top_n: Some(10), months_ahead: Some(9), map: "bangladesh_divisions".into(), tab: "loans".into(), recipe: Some(chart_recipe()), design: Some(design()), palette: ChartPalette::Colourful,
    }
}

fn model() -> Model {
    let base = NamedMeasure::Base { name: "Closing".into(), tab: "loans".into(), column: "Balance".into(), aggregation: TimeAgg::ClosingBalance, filters: vec![FilterCondition { column: "Branch".into(), op: CondOp::NotInList, values: vec!["Khulna".into()], or_blank: true, part: Some(field(DatePart::Year)), lookup: Some(region()), no_match: true, blank_key: true, ..Default::default() }], sign: Sign::default(), weight: Some("Balance".into()) };
    let term = |m: &str| Term { measure: m.into(), sign: Sign::Plus };
    Model {
        links: vec![Link { data_tab: "loans".into(), lookup_tab: "branches".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Name".into() }], unmatched_value: Some("Balance".into()) }],
        plans: vec![PlanLink { data_tab: "loans".into(), plan_tab: "plan".into(), month_column: "Month".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Branch".into() }] }],
        calendar: Some(ModelCalendar { settings: CalendarSettings { fy_start_month: 7, ..Default::default() }, date_links: vec![DateLink { data_tab: "loans".into(), column: "Open Date".into() }], tab: "calendar".into() }),
        column_kinds: ColumnTag::all().iter().map(|t| serde_json::from_value(json!({"tab": "loans", "column": format!("{t:?}"), "tag": t})).expect("a column tag")).collect(),
        measures: vec![
            base,
            NamedMeasure::Ratio { name: "Yield".into(), tab: "loans".into(), numerator: vec![term("Interest")], denominator: vec![term("Closing")], annualise: Some(DayCount::Actual365), format: Default::default() },
            NamedMeasure::Plan { name: "Gap to budget".into(), tab: "loans".into(), plan_tab: "plan".into(), column: "Budget".into(), agg: PlanAgg::Closing, show: PlanShow::Variance, actual: "Closing".into() },
        ],
        formula_measures: vec![SavedFormulaMeasure {
            name: "Total".into(),
            formula: "SUM(Loans[Balance])".into(),
            meta: MeasureMeta { folder: Some("Balances".into()), kind: MeasureKind::Stock, time_presets: TimePreset::ALL.to_vec(), target_band: Some(RagBand { red_threshold: 1.0, green_threshold: 2.0, higher_is_better: true }), date_column: Some("Open Date".into()), across_dates: AcrossDates::Average, format: ValueFormat::Currency, decimals: 3, scale: ScaleUnit::Auto },
        }],
        measure_meta: [("Closing".to_string(), MeasureMeta::default())].into(),
        as_of: AsOf::Date("2026-10-31".into()),
        what_if: micro_parquet::whatif::WhatIf { scenarios: micro_parquet::whatif::WhatIf::starter(), active: "Stressed".into(), marked: vec![micro_parquet::whatif::Marked { measure: "Closing".into(), role: micro_parquet::whatif::Role::Rate }] },
    }
}

/// The dashboard; `plain`: without the design pictures, which a blueprint leaves out.
pub fn dashboard(plain: bool) -> Dashboard {
    let value = KpiSource::Value { tab: "loans".into(), value: PivotValue { field: "Balance".into(), time: Some(time()), ..Default::default() } };
    let kpi = KpiSpec {
        title: "Total".into(),
        source: value,
        unit: KpiUnit::Crore,
        compare: KpiCompare::Sply,
        good_direction: GoodDirection::Down,
        thresholds: vec![Threshold { op: ThresholdOp::Above, limit: 80.0, colour: ThresholdColour::Red }],
        sparkline: true,
        window: TimeWindow::Rolling3,
        smooth: Smooth::Moving6,
        target: Some(KpiTarget { source: TargetSource::Fixed(5.0), bands: Default::default() }),
        visual: KpiVisual::Bullet,
        closing_on: Some("Open Date".into()),
        ..Default::default()
    };
    let stat = |s: TableStat| DashItemKind::Kpi(KpiSpec { source: KpiSource::Measure("Total".into()), table_stat: Some(s), ..Default::default() });
    let kinds = vec![
        DashItemKind::Chart("chart1".into()),
        DashItemKind::Pivot("pivot".into()),
        DashItemKind::Kpi(kpi),
        stat(TableStat::Rows),
        stat(TableStat::Value),
        stat(TableStat::BlankCells),
        stat(TableStat::TopShare { dim: "Branch".into(), k: 3 }),
        DashItemKind::Text(TextSpec { text: "Notes".into(), bold: true, ..Default::default() }),
        DashItemKind::Image(picture()),
        DashItemKind::TableChart(Box::new(TableChartSpec { tab: "loans".into(), chart: charts().remove(0) })),
        DashItemKind::Extended(extended()),
        DashItemKind::Slicer(SlicerSpec { filter: "f1".into(), look: SlicerLook::List }),
        DashItemKind::Slicer(SlicerSpec { filter: "f1".into(), look: SlicerLook::Buttons }),
        DashItemKind::Slicer(SlicerSpec { filter: "f2".into(), look: SlicerLook::Dropdown }),
        DashItemKind::Slicer(SlicerSpec { filter: "f3".into(), look: SlicerLook::List }),
    ];
    let items = kinds
        .into_iter()
        .enumerate()
        .map(|(n, kind)| DashItem { id: format!("i{n}"), kind, rect: Some(DashRect { x: 1.0, y: 2.0, w: 300.0, h: 200.0 }), title_override: Some(format!("Card {n}")), slot: (n == 0 && !plain).then(|| "A".into()), unit: Some(ItemUnit::Lakh), span: Some(CardSpan { cols: 6, height: 250 }), immune: true })
        .collect();
    let cross = CrossPick { dimension: "Branch".into(), value: "Dhaka".into(), item: "i0".into(), tab: "loans".into(), ..Default::default() };
    let slot = Slot { name: "A".into(), kind: SlotKind::Chart, rect: DashRect::default() };
    let design = TemplateRef { name: "Board".into(), blake3: "ab12".into() };
    let mut page = DashPage {
        id: "p1".into(),
        title: "Overview".into(),
        layout: PageLayout::Columns,
        items,
        filters: vec![
            PageFilter { id: "f1".into(), label: "Region".into(), tab: "loans".into(), field: region().name, model: Some(region()), multi: true, kind: SlicerKind::Values },
            PageFilter { id: "f2".into(), label: "Balance".into(), tab: "loans".into(), field: "Balance".into(), model: None, multi: false, kind: SlicerKind::NumberRange },
            PageFilter { id: "f3".into(), label: "Date".into(), tab: "loans".into(), field: "Open Date".into(), model: None, multi: false, kind: SlicerKind::DateRange },
        ],
        page_h: Some(700.0),
        allow_overlap: true,
        grid_per_row: Some(3),
        grid_rows: Some(2),
        views: vec![SavedView { name: "Dhaka".into(), picks: vec![("f1".into(), vec!["North".into()]), ("f2".into(), vec!["10".into(), String::new()])], cross: Some(cross.clone()), latest: vec!["f1".into()] }],
        ..Default::default()
    };
    page.state.cross = Some(cross);
    page.state.filter_picks[0] = Some(vec!["North".into()]);
    page.state.filter_picks[1] = Some(vec!["10".into(), String::new()]);
    page.state.filter_picks[2] = Some(vec!["2026-01-01".into(), "2026-10-31".into()]);
    page.state.drill = [("i0".to_string(), vec!["Dhaka".to_string()])].into();
    if !plain {
        page.background = Some(design.clone());
        page.slots = vec![slot.clone()];
    }
    let blank = |id: &str, layout| DashPage { id: id.into(), title: id.into(), layout, ..Default::default() };
    Dashboard {
        id: "d1".into(),
        title: "Board".into(),
        pages: vec![page, blank("p2", PageLayout::Grid { per_row: 3 }), blank("p3", PageLayout::Free)],
        template_library: vec![design],
        templates: if plain { Vec::new() } else { vec![TemplateData { name: "Board".into(), blake3: "ab12".into(), w: 10, h: 10, png_b64: "aGk=".into(), slots: vec![slot] }] },
        default_kpi_unit: KpiUnit::Lakh,
    }
}

/// Two decks: one live with every layout, look and kind of item, one frozen with every kind of number it can keep.
fn slides() -> SlideBook {
    let mut b = SlideBook::default();
    b.add_deck("ALCO");
    let mut list: Vec<Slide> = LayoutKind::ALL.into_iter().map(|l| b.new_slide(l, l.label())).collect();
    let only = ShowOnly { field: PageFilter { id: "only.s".into(), label: "Region".into(), tab: "loans".into(), field: region().name, model: Some(region()), ..Default::default() }, values: vec!["North".into()] };
    let kinds: Vec<What> = dashboard(true).pages.remove(0).items.into_iter().filter(|i| !matches!(i.kind, DashItemKind::Text(_) | DashItemKind::Slicer(_))).map(|i| What::Item(i.kind)).chain(WordSize::ALL.map(|size| What::Words { text: "- Total {{Total}}\n**bold**".into(), size })).collect();
    for (n, what) in kinds.into_iter().enumerate() {
        let mut i = b.new_item(what);
        (i.head, i.name, i.long, i.unit) = (n % 2 == 0, (n % 3 == 0).then(|| format!("Item {n}")), if n % 2 == 0 { LongTable::Next } else { LongTable::Top }, (n % 2 == 0).then_some(ItemUnit::Lakh));
        let four = list.iter_mut().filter(|s| s.layout == LayoutKind::Four || s.layout == LayoutKind::Cards2 || s.layout == LayoutKind::Three || s.layout == LayoutKind::Cards1);
        if let Some(space) = four.flat_map(|s| s.items.iter_mut()).find(|x| x.is_none()) {
            *space = Some(i);
        }
    }
    let s = &mut list[2];
    (s.sub, s.notes, s.filter, s.split, s.title_from, s.left_out) = ("Position".into(), "Say this".into(), Some(only), 40, TitleFrom::Idea(1), true);
    b.insert(None, list);
    b.copy_deck();
    for (n, d) in b.decks.iter_mut().enumerate() {
        (d.logo, d.show_logo, d.footer, d.look) = (Some(picture()), n == 0, "Treasury".into(), Look::built_in()[n + 1].clone());
        (d.size, d.cover, d.watermark) = if n == 0 { (SlideSize::Wide, Cover::Colour, Watermark::Draft) } else { (SlideSize::Narrow, Cover::White, Watermark::Confidential) };
    }
    let line = |bold| Line { cells: vec!["Dhaka".into(), "5.00".into()], nums: vec![Some(5e7), None], level: 1, bold };
    let table = TableText { head: vec!["Branch".into(), "Balance (Cr)".into()], names: vec!["Balance".into(), "Share".into()], kinds: vec![CellKind::Plain, CellKind::Share], labels: 1, lines: vec![line(false)], total: Some(line(true)), unit: Some(ItemUnit::Crore), fields: vec!["Branch".into()], rank: vec![0], adds_up: vec![true, false], additive: vec![true, false], measure: "Balance".into(), rate: Some(1), dated: true, notes: vec!["Note".into()], of: vec!["Dhaka".into()] };
    let chart = ChartData { spec: charts().remove(0), categories: vec!["Dhaka".into()], series: vec!["".into()], values: vec![vec![Some(5e7)]], rows: vec![vec![3]], total_rows: 3, ..Default::default() };
    let items = [
        SlideData::Chart { data: Box::new(chart), scale: (1e7, 2, "Cr".into()) },
        SlideData::Table(Box::new(table)),
        SlideData::Kpi(KpiText { title: "Total".into(), value: "5.00 Cr".into(), line: "+2% vs last month".into(), dot: Some(ThresholdColour::Green), blank: true }),
        SlideData::Image(Box::new(picture())),
        SlideData::Problem("The table is not open.".into()),
    ];
    b.decks[1].frozen = Some(FrozenDeck { at: "25 Dec 2026 23:20".into(), as_of: "18 Dec 2026".into(), items: items.into_iter().enumerate().map(|(n, d)| (format!("n{n}"), d)).collect() });
    b.open = 1;
    b
}

fn report() -> ReportDesign {
    let mut kinds: Vec<DesignBlockKind> = DesignBlockKind::starters().to_vec();
    kinds.push(DesignBlockKind::Extended { chart: extended() });
    kinds.push(DesignBlockKind::KpiStrip { measures: vec!["Total".into()] });
    let format: micro_parquet::report_text::TextFormat = serde_json::from_value(json!({
        "spans": [{"from": 0, "to": 4, "style": {"bold": true, "italic": true, "underline": true, "size": 14, "colour": "#0F766E", "highlight": "#FFFF00"}}],
        "paras": [{"align": "Centre", "list": "Bullets"}, {"align": "Justify", "list": "Numbers"}]
    }))
    .expect("a text format");
    let blocks = kinds.into_iter().enumerate().map(|(n, kind)| DesignBlock { id: format!("b{n}"), kind, width: 50, beside: n % 2 == 1, height_mm: 60, same_height: true, unit: Some(ItemUnit::Million), format: format.clone(), format_right: format.clone() }).collect();
    ReportDesign { title: "Pack".into(), data_tab: "loans".into(), blocks, next_id: 20, logo: Some(picture()), footer: "Confidential".into(), hide_as_of: true, hide_page_numbers: true, watermark: Watermark::Draft, frozen: Some(FrozenValues { at: "21 Dec 2026 06:40".into(), values: [("Total".to_string(), "5.00".to_string())].into() }), ..Default::default() }
}

fn config() -> IngestionConfig {
    let col = |name: &str, dtype: ColDataType| ColumnSchemaConfig { name: name.into(), dtype, ..Default::default() };
    let mut rate = col("Rate", ColDataType::Float64);
    rate.treat_as = Some(micro_parquet::treat_as::TreatAs::Rate);
    rate.sample_values = vec!["9.5".into()];
    IngestionConfig { columns: vec![col("Branch", ColDataType::Utf8), col("Balance", ColDataType::Float64), rate, col("Open Date", ColDataType::DateDMY)], pii_salt: "sample".into(), auto_apply: true, ..Default::default() }
}

fn tab(key: &str, recipe: Recipe, steps: Vec<TransformStep>) -> ProjectTab {
    ProjectTab { key: key.into(), title: key.into(), nickname: (!matches!(recipe, Recipe::Chart(_))).then(|| format!("nick_{key}")), recipe, steps, col_formats: Default::default(), summary: Default::default(), control_col: None, chart: None }
}

/// A run of each tool of one edition.
pub fn runs(banking: bool) -> Vec<ToolRun> {
    let names: &[&str] = if banking {
        &["repricing_gap", "gap_ladder", "irrbb_ladder", "irrbb_six", "cl_migration", "mudaraba", "cl1_summary", "liquidity", "ecl_summary"]
    } else {
        &["calendar", "mom_variance", "dq_scorecard", "top_movers", "period_reconcile", "join", "stack", "split", "pivot_tab"]
    };
    let mut v: Vec<ToolRun> = names.iter().map(|t| serde_json::from_value(json!({ "tool": t })).unwrap_or_else(|e| panic!("{t}: {e}"))).collect();
    if !banking {
        v.push(ToolRun::Join(JoinRun { left: "loans".into(), right: "branches".into(), keys: vec!["Branch".into()], right_cols_to_keep: vec!["Region".into()], ..Default::default() }));
        v.push(ToolRun::PivotTab(PivotTabRun { source: "loans".into(), pivot: Some(TransformStep::from_pivot_spec(pivot())) }));
        let master = MasterSpec { name: "Branch master".into(), keys: vec!["Branch".into()], columns: vec!["Region".into()] };
        for part in [SplitPart::Main, SplitPart::Master(0), SplitPart::Check] {
            v.push(ToolRun::Split(SplitRun {
                files: vec![StackFileRun { path: "/data/loans.csv".into(), is_parquet: false, config: config() }],
                stacked: true,
                include_source_col: true,
                steps: steps(false),
                spec: SplitSpec { masters: vec![master.clone()] },
                part,
            }));
        }
    }
    v
}

/// Everything a project can hold. `banking`: the banking steps and tools instead of the general ones.
pub fn project(banking: bool) -> Project {
    let file = FileRecipe { source: SourceFile { file: FileRef { name: "loans.csv".into(), path: "/data/loans.csv".into(), rel_path: "loans.csv".into(), size: 1, modified: 2, blake3: "ab".into() }, columns: vec!["Branch".into()] }, is_parquet: false, config: config() };
    let mut loans = tab("loans", Recipe::File(file), steps(banking));
    loans.col_formats = MetricFormatType::all().iter().map(|f| (format!("{f:?}"), ColumnFormatSpec { fmt_type: *f, decimals: 1 })).collect();
    loans.summary = SummaryAgg::all().iter().map(|a| (format!("{a:?}"), SummarySpec { agg: a.clone(), weight_col: Some("Balance".into()) })).collect();
    loans.control_col = Some("Balance".into());
    loans.chart = Some(serde_json::to_value(&charts()[1]).expect("a chart"));
    let mut tabs = vec![loans];
    tabs.extend(runs(banking).into_iter().enumerate().map(|(n, run)| tab(&format!("run{n}"), Recipe::Run(RunRecipe { run, stack_files: Vec::new() }), Vec::new())));
    let mut p = Project { app_version: APP.into(), saved_at: "2026-12-24T10:00:00+06:00".into(), active_tab: "loans".into(), ..Default::default() };
    p.saved_code = vec![
        SavedCode { name: "Loans query".into(), kind: CodeKind::Sql, table: "loans".into(), cells: vec![CodeCell::code("SELECT * FROM self")] },
        SavedCode { name: "Loans notebook".into(), kind: CodeKind::Notebook, table: "loans".into(), cells: vec![CodeCell::note("# Totals"), CodeCell::code("df.head()")] },
        SavedCode { name: "Loans script".into(), kind: CodeKind::Script, table: "loans".into(), cells: vec![CodeCell::code("df = df.head()")] },
    ];
    if !banking {
        tabs.extend(charts().into_iter().enumerate().map(|(n, spec)| tab(&format!("chart{n}"), Recipe::Chart(ChartRecipe { source: "loans".into(), spec }), Vec::new())));
        p.model = model();
        p.dashboard = Some(dashboard(false));
        p.report_design = Some(report());
        p.report_tabs = vec!["chart1".into()];
        p.slides = slides();
        p.extended_charts = vec![extended()];
        p.visual_only_tabs = vec!["chart2".into()];
        p.step_log = vec![LogLine { page: "Data".into(), at: "2026-12-24 10:00:00".into(), who: "sample".into(), change: "Add a filter".into() }];
        p.viewer_only = true;
    }
    p.tabs = tabs;
    p
}

/// A recipe file with every setting of its first line.
pub fn recipe(banking: bool) -> MacroRecipe {
    MacroRecipe {
        name: "Monthly \"clean\"".into(),
        description: "Every step".into(),
        created_at: "2026-12-24".into(),
        enforce_balance_control: true,
        control_column: Some("Balance".into()),
        optional_ingestion_schema: Some(config()),
        steps: steps(banking),
        summary: [("Balance".to_string(), SummarySpec { agg: SummaryAgg::Sum, weight_col: None })].into(),
    }
}

pub fn blueprint_tabs() -> Vec<TabName> {
    [("loans", "Loans"), ("chart1", "By branch"), ("pivot", "Mix")].map(|(k, t)| TabName { key: k.into(), title: t.into() }).to_vec()
}

/// A small project that opens and is worked out: four loans, a filter, a pivot with a weighted rate and a chart.
pub fn small() -> Project {
    let file = FileRecipe { source: SourceFile { file: FileRef { name: "loans.csv".into(), rel_path: "loans.csv".into(), ..Default::default() }, columns: config().columns.iter().map(|c| c.name.clone()).collect() }, is_parquet: false, config: config() };
    let keep = steps_lang::read_step("Table.Filter(Prev, [{column = \"Balance\", op = \"Gt\", value = \"0\"}])").expect("a filter");
    let value = |field: &str, agg: PivotAgg, w: Option<&str>| PivotValue { field: field.into(), agg, weight_col: w.map(Into::into), ..Default::default() };
    let spec = PivotSpec { rows: vec!["Branch".into()], values: vec![value("Balance", PivotAgg::Sum, None), value("Rate", PivotAgg::WeightedAvg, Some("Balance"))], row_totals: false, column_totals: false, ..Default::default() };
    let chart = ChartSpec { category: "Branch".into(), value: Some("Balance".into()), ..Default::default() };
    Project {
        app_version: APP.into(),
        active_tab: "loans".into(),
        tabs: vec![
            tab("loans", Recipe::File(file), vec![keep]),
            tab("pivot", Recipe::Run(RunRecipe { run: ToolRun::PivotTab(PivotTabRun { source: "loans".into(), pivot: Some(TransformStep::from_pivot_spec(spec)) }), stack_files: Vec::new() }), Vec::new()),
            tab("chart", Recipe::Chart(ChartRecipe { source: "loans".into(), spec: chart }), Vec::new()),
        ],
        ..Default::default()
    }
}

pub const LOANS_CSV: &str = "Branch,Balance,Rate,Open Date\nDhaka,100,10,31/01/2026\nDhaka,300,6,28/02/2026\nKhulna,200,9,31/03/2026\nKhulna,-50,5,30/04/2026\n";

pub fn pack() -> micro_parquet::packs::ReportPack {
    use micro_parquet::packs::*;
    let item = |title: &str, source: PackItemKind| PackItem { title: title.into(), sheet: title.into(), source, ..Default::default() };
    ReportPack {
        name: "Monthly".into(),
        inputs: vec![PackInput { slot: "loans".into(), schema: Some(config()), steps: steps(false), required_columns: vec!["Balance".into()], ..Default::default() }],
        items: vec![
            item("Loans", PackItemKind::Steps { slot: "loans".into() }),
            item("Mix", PackItemKind::Pivot { slot: "loans".into(), pivot: Some(TransformStep::from_pivot_spec(pivot())) }),
            item("Movers", PackItemKind::Run { run: ToolRun::TopMovers(TopMoversRun { source: "loans".into(), ..Default::default() }) }),
        ],
        output: PackOutput { pdf: true, scale: NumberDisplayFormat::BdtCrore, decimals: 1, html_charts: true },
    }
}

pub fn settings() -> micro_parquet::settings::Settings {
    micro_parquet::settings::Settings {
        right_panel_width: Some(320.0),
        default_zoom: Some(1.25),
        side_panel_hidden: vec!["SQL".into()],
        pdf_title: "Pack".into(),
        pdf_portrait: true,
        pdf_legal: true,
        pdf_chart_tables: true,
        chart: [("loans.csv".to_string(), serde_json::to_value(&charts()[1]).expect("a chart"))].into(),
        calendar: CalendarSettings { fy_start_month: 7, ..Default::default() },
        recent_projects: vec!["Loans.mpproj".into()],
        pivot_popout_rect: Some([1.0, 2.0, 300.0, 400.0]),
        last_view: Some("Data".into()),
        reduce_motion: true,
        compact_density: true,
        theme_preset: Some("Teal".into()),
        window_maximized: Some(true),
        rail_starts_open: true,
        open_maximised: Some(false),
        assistant_open: true,
        assistant_autostart: true,
        ..Default::default()
    }
}

/// A PDF recipe with fixed columns, one marked by hand, and one that reads sentences.
pub fn pdf_recipes() -> Vec<micro_parquet::pdf_publications::PdfTableRecipe> {
    let base = json!({"id": "r", "publication": "Made up", "table_name": "Balances", "unit": "BDT crore", "anchors": ["Table 1"], "columns": [{"name": "Bank", "x_min": 0.0, "x_max": 100.0}, {"name": "June", "x_min": 100.0, "x_max": 200.0, "unit": "percent"}],
        "y_bounds": [10.0, 500.0], "default_indicator": "Balance", "stop_keywords": ["source:"], "required_header_tokens": ["June"], "start_keywords": ["Table 1"], "auto_columns": {"label_name": "Bank", "min_value_cols": 1, "max_value_cols": 7},
        "rules": {"pair_percent_line": true, "carry_fiscal_year_down": true, "label_map": {"Sept": "September"}, "join_wrapped_labels": true, "strip_serial_numbers": true, "heading_keywords": ["Banks"], "year_from_title": "during the month of"}});
    let mut marked = base.clone();
    marked["box_table"] = json!({"area": {"page": 1, "x_min": 10.0, "x_max": 200.0, "y_top": 500.0, "y_bottom": 10.0}, "header_lines": 1, "dividers": [100.0], "start_text": "Bank", "start_gap": 4.0, "stop_text": "Source", "headings": ["Bank", "June"], "names": ["", "Jun"], "follow_headings": true});
    let mut sentences = base.clone();
    sentences["sentences"] = json!([{"name": "Total", "pattern": [], "period_line": "June", "nth": 1, "count": 2, "printed": "Total was 5", "anchor": "Total was"}]);
    // written out in full, as the app saves them
    [base, marked, sentences].into_iter().map(|v| serde_json::from_value(v).expect("a PDF recipe")).collect()
}

pub fn sort_list() -> micro_parquet::sort_lists::SortList {
    micro_parquet::sort_lists::SortList { name: "Wings".into(), values: vec!["Conventional".into(), "Islami".into(), "OBU".into()], case_insensitive: false, apply_to_columns: vec!["Wing".into()] }
}

pub fn dq_rules() -> micro_parquet::dq::DqRuleSet {
    use micro_parquet::dq::*;
    let kinds = [
        DqKind::Completeness { column: "Branch".into() },
        DqKind::Range { column: "Rate".into(), min: Some(0.0), max: Some(30.0) },
        DqKind::AllowedValues { column: "Branch".into(), values: vec!["Dhaka".into()], code_map: None, case_insensitive: true },
        DqKind::ControlTotal { column: "Balance".into(), gl_total: 600.0, tolerance_pct: 0.5 },
    ];
    DqRuleSet { name: "Monthly".into(), as_of: "2026-12-24".into(), source: "Made up".into(), sample: true, green_min: 98.0, amber_min: 95.0, rules: kinds.into_iter().map(|kind| DqRule { name: String::new(), kind }).collect() }
}
