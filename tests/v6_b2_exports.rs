//! v6 B2: the dashboard's Excel file and JSON blueprint.
use micro_parquet::dash_excel::*;
use micro_parquet::dash_export::{ExportItemSrc, ExportPageSrc, ExportSrc};
use micro_parquet::dashboard::*;
use micro_parquet::kpi::{KpiUnit, KpiValue};
use polars::prelude::*;

fn text_item(title: &str, text: &str) -> ExportItemSrc {
    ExportItemSrc {
        id: title.into(),
        title: title.into(),
        source: ItemSource::Text(TextSpec { text: text.into(), ..Default::default() }),
        data_tab: None,
        scale: (1.0, 0, String::new()),
        kpi: None,
        rect: DashRect { x: 0.0, y: 0.0, w: 100.0, h: 50.0 },
        picks: vec![],
        drill: vec![],
    }
}

fn src(items: Vec<ExportItemSrc>) -> ExportSrc {
    let page = ExportPageSrc { id: "p".into(), title: "Page 1".into(), page_h: 600.0, items, filters: vec![], values: vec![], filter_text: vec![], background: None };
    ExportSrc { title: "D".into(), pages: vec![page], kpi_unit: KpiUnit::default(), temp_dir: std::env::temp_dir() }
}

#[test]
fn b2_sheet_names_are_legal_and_unique() {
    let mut used = vec!["Contents".to_string()];
    let a = sheet_name("Deposits / Loans: [Q1]?", &used);
    assert_eq!(a, "Deposits   Loans   Q1");
    used.push(a);
    assert_eq!(sheet_name("deposits   loans   q1", &used), "deposits   loans   q1 (2)");
    assert_eq!(sheet_name("Contents", &used), "Contents (2)");
    let long = sheet_name(&"x".repeat(50), &used);
    assert_eq!(long.chars().count(), 31);
    used.push(long);
    assert!(sheet_name(&"x".repeat(50), &used).chars().count() <= 31);
    assert_eq!(sheet_name("  ", &used), "Tile");
}

#[test]
fn b2_table_rows_keep_numbers_and_gaps() {
    let df = df!("Branch" => ["Gulshan", "Motijheel"], "Balance" => [Some(12.5f64), None]).unwrap();
    let data = ItemData::Table(Box::new(TableData { df, label_columns: 1, nested: None, notes: vec!["Month-end".into()], kinds: vec![] }));
    let rows = tile_rows(&data).unwrap().unwrap();
    assert_eq!(rows[0], vec![Cell::Text("Branch".into()), Cell::Text("Balance".into())]);
    assert_eq!(rows[1], vec![Cell::Text("Gulshan".into()), Cell::Num(12.5)]);
    assert_eq!(rows[2], vec![Cell::Text("Motijheel".into()), Cell::Blank], "a missing value stays blank, never 0");
    assert!(rows.iter().any(|r| r.contains(&Cell::Text("Month-end".into()))));
}

#[test]
fn b2_kpi_without_value_says_why() {
    let k = KpiValue { current: None, reason: Some("No balance in Nov 2026".into()), period: "Nov 2026".into(), ..Default::default() };
    let rows = tile_rows(&ItemData::Kpi(Box::new(k))).unwrap().unwrap();
    assert!(rows.contains(&vec![Cell::Text("Value".into()), Cell::Blank]));
    assert!(rows.iter().any(|r| r.contains(&Cell::Text("No balance in Nov 2026".into()))));
}

#[test]
fn b2_excel_has_a_sheet_per_tile_and_refuses_an_empty_dashboard() {
    let dir = std::env::temp_dir().join(format!("b2_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("d.xlsx");
    let msg = export_excel(&src(vec![text_item("Note", "Hello"), text_item("Note", "Again")]), &path).unwrap();
    assert!(msg.contains("2 sheet"), "{msg}");
    assert!(std::fs::metadata(&path).unwrap().len() > 1000, "the workbook is empty");
    let err = export_excel(&src(vec![]), &dir.join("e.xlsx")).unwrap_err().to_string();
    assert!(err.contains("no tiles"), "{err}");
}

#[test]
fn b2_blueprint_is_json_without_design_pictures() {
    let mut d = Dashboard { title: "ALCO".into(), pages: vec![DashPage::default()], ..Default::default() };
    d.templates.push(TemplateData::default());
    let v: serde_json::Value = serde_json::from_str(&blueprint_json(&d).unwrap()).unwrap();
    assert_eq!(v["kind"], "pivotry-dashboard-blueprint");
    assert_eq!(v["dashboard"]["title"], "ALCO");
    assert!(v["dashboard"].get("templates").is_none());
    assert!(export_blueprint(&Dashboard::default(), &std::env::temp_dir().join("x.json")).is_err());
}
