//! OB3a integration tests:
//! - 5-level Nested pivot (`Region > Country > Branch > Product > Channel`) with every level indented
//!   and exported cleanly to Excel, PPTX, and PDF (no 3-level cap).
//! - 6-panel shell model, Author vs Viewer visibility, studio insert guard (refuses raw data tables).
//! - Measures metadata (folders, Stock/Flow/Ratio date-sum guard, time presets, RAG target band).
//! - change::UndoStack bounded undo/redo.

use micro_parquet::dashboard::{DashItemKind, DashRect, ItemData, TableData};
use micro_parquet::dashboard_pdf::{export_dashboard_pdf, DashPdfPlan, PdfDashItem, PdfDashPage};
use micro_parquet::measures::{MeasureKind, MeasureMeta, RagBand, RagStatus, TimePreset};
use micro_parquet::models::{PivotAgg, PivotLayout, PivotSpec, PivotValue};
use micro_parquet::pivot_table::build_pivot;
use micro_parquet::pivot_view::build_nested;
use micro_parquet::pptx::{build_pptx, PptxPlan, PptxSlide};
use micro_parquet::shell6::{
    dash_item_allowed_in_studio, studio_allows_insert, AppMode, Panel6,
    StudioInsertKind,
};
use polars::prelude::*;

#[test]
fn ob3a_five_level_nested_pivot_indents_all_five_levels_and_exports() {
    let df = df!(
        "Region" => &["EMEA", "EMEA", "EMEA", "APAC", "APAC", "APAC"],
        "Country" => &["UK", "UK", "DE", "BD", "BD", "SG"],
        "Branch" => &["London", "Manchester", "Berlin", "Dhaka", "Sylhet", "Marina"],
        "Product" => &["Savings", "Savings", "Term", "Savings", "Term", "Term"],
        "Channel" => &["Direct", "Online", "Direct", "Direct", "Online", "Partner"],
        "Amount" => &[100.0, 150.0, 200.0, 300.0, 120.0, 250.0],
    )
    .expect("5-level df");

    let spec = PivotSpec {
        rows: vec![
            "Region".into(),
            "Country".into(),
            "Branch".into(),
            "Product".into(),
            "Channel".into(),
        ],
        columns: vec![],
        values: vec![PivotValue {
            field: "Amount".into(),
            agg: PivotAgg::Sum,
            weight_col: None,
            time: None,
            ..Default::default()
        }],
        row_totals: true,
        column_totals: true,
        layout: PivotLayout::Nested { blank_line_after_group: false },
        ..Default::default()
    };

    let flat = build_pivot(df.clone().lazy(), &spec).expect("5-level pivot builds").df;
    let nested = build_nested(df.lazy(), &spec).expect("nested view builds");

    // Verify every indent level 0..=4 is present (5 distinct levels, no cap at 3)
    for lvl in 0..5usize {
        assert!(
            nested.rows.iter().any(|r| r.level == lvl),
            "5-level nested pivot missing indent level {lvl}"
        );
    }

    // Verify PDF & PPTX export of the 5-level pivot succeed cleanly
    let item_data = ItemData::Table(Box::new(TableData {
        df: flat.clone(),
        label_columns: 5,
        nested: Some(nested),
        notes: vec![],
        kinds: vec![],
        shape: Default::default(),
    }));

    let pdf_path = std::env::temp_dir().join("mp_ob3a_5level_pivot.pdf");
    let pdf_plan = DashPdfPlan {
        title: "5-Level Pivot".into(),
        pages: vec![PdfDashPage {
            title: "Nested 5 Levels".into(),
            page_h: 560.0,
            items: vec![PdfDashItem {
                id: "p5".into(),
                title: "Amount by 5 Levels".into(),
                rect: DashRect { x: 20.0, y: 20.0, w: 960.0, h: 500.0 },
                data: item_data.clone(),
                scale: (1.0, 1, String::new()),
                kpi: None,
            }],
            background: None,
            footer: "OB3a 5-level test".into(),
        }],
    };
    let rep = export_dashboard_pdf(&pdf_plan, &pdf_path).expect("5-level PDF export");
    assert_eq!(rep.placed.len(), 1);

    let pptx_bytes = build_pptx(&PptxPlan {
        title: "5-Level Pivot Deck".into(),
        slides: vec![PptxSlide {
            title: "Amount by 5 Levels".into(),
            data: item_data,
            scale: (1.0, 1, String::new()),
            kpi: None,
            footnote: "OB3a 5-level test".into(),
        }],
        background: None,
    })
    .expect("5-level PPTX export");
    assert!(pptx_bytes.len() > 1000);
}

#[test]
fn ob3a_six_panel_model_viewer_mode_studio_guard_and_global_undo() {
    assert_eq!(Panel6::ALL.len(), 10, "nine pages of v6 S1, and Slides");

    // Author sees all 10; Viewer sees only the Dashboard, the KPIs, the Report and the Slides
    for p in Panel6::ALL {
        assert!(p.visible_in(AppMode::Author));
        let viewer_ok = matches!(p, Panel6::DashboardStudio | Panel6::Kpis | Panel6::ReportStudio | Panel6::Slides);
        assert_eq!(p.visible_in(AppMode::Viewer), viewer_ok);
    }

    // Studio insert guard: visuals, measures, text, pictures allowed; raw data tables refused
    assert!(studio_allows_insert(StudioInsertKind::Visual));
    assert!(studio_allows_insert(StudioInsertKind::Measure));
    assert!(studio_allows_insert(StudioInsertKind::Text));
    assert!(studio_allows_insert(StudioInsertKind::Image));
    assert!(!studio_allows_insert(StudioInsertKind::RawDataTable));
    assert!(dash_item_allowed_in_studio(&DashItemKind::Chart("c1".into())));

    // Global undo/redo stack
    let mut stack = micro_parquet::change::UndoStack::default();
    assert!(!stack.can_undo());
    stack.push("Add chart tile", 10u32);
    stack.push("Rename page", 20u32);
    assert_eq!(stack.next_undo_label(), Some("Rename page"));
    let (lbl, v) = stack.undo(30u32).expect("undo 1");
    assert_eq!((lbl.as_str(), v), ("Rename page", 20));
    let (lbl2, v2) = stack.redo(20u32).expect("redo 1");
    assert_eq!((lbl2.as_str(), v2), ("Rename page", 30));
}

#[test]
fn ob3a_measures_metadata_stock_guard_and_rag_band() {
    assert!(!MeasureKind::Stock.allows_date_sum());
    assert!(MeasureKind::Flow.allows_date_sum());
    assert!(!MeasureKind::Ratio.allows_date_sum());

    let growth_band = RagBand { red_threshold: 5.0, green_threshold: 10.0, higher_is_better: true };
    assert_eq!(growth_band.evaluate(12.0), RagStatus::Green);
    assert_eq!(growth_band.evaluate(7.5), RagStatus::Amber);
    assert_eq!(growth_band.evaluate(2.0), RagStatus::Red);

    let churn_band = RagBand { red_threshold: 5.0, green_threshold: 2.0, higher_is_better: false };
    assert_eq!(churn_band.evaluate(1.5), RagStatus::Green);
    assert_eq!(churn_band.evaluate(3.5), RagStatus::Amber);
    assert_eq!(churn_band.evaluate(6.0), RagStatus::Red);

    let meta = MeasureMeta {
        folder: Some("Profitability".into()),
        kind: MeasureKind::Ratio,
        time_presets: vec![TimePreset::Ytd, TimePreset::Sply],
        target_band: Some(growth_band),
        date_column: None,
        across_dates: micro_parquet::measures::AcrossDates::Average,
        format: micro_parquet::measures::ValueFormat::Percent,
        decimals: 3,
        scale: micro_parquet::measures::ScaleUnit::None,
    };
    let json = serde_json::to_string(&meta).unwrap();
    let back: MeasureMeta = serde_json::from_str(&json).unwrap();
    assert_eq!(meta, back);
}
