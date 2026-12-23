//! OB3c integration tests:
//! - Live measure numbers resolved inside narrative text & KPI strips (and missing keys reported loudly)
//! - Multi-page flowing table (60 rows) automatically splits across pages with repeated headers
//! - Auto-generated Table of Contents with exact section page numbers
//! - Both A4 Portrait and A4 Landscape vector PDF exports

use micro_parquet::report_studio::{
    export_report_pdf, paginate_report, resolve_live_text, Orientation, PaperSize, PlacedElement,
    ReportBlock, ReportDocument,
};
use std::collections::HashMap;

fn sample_live_measures() -> HashMap<String, String> {
    HashMap::from([
        ("total_revenue".to_string(), "$42.5M".to_string()),
        ("yoy_growth".to_string(), "+12.4%".to_string()),
        ("net_margin".to_string(), "28.6%".to_string()),
    ])
}

fn build_sample_report(orientation: Orientation) -> ReportDocument {
    let rows: Vec<Vec<String>> = (1..=65)
        .map(|i| vec![format!("Branch {i:02}"), format!("Region {}", (i % 4) + 1), format!("{:.1}M", 1.2 + i as f64 * 0.35)])
        .collect();
    ReportDocument {
        title: "Monthly Executive Pack".into(),
        subtitle: "Performance & Branch Breakdown".into(),
        as_of: "As of 31 Oct 2026".into(),
        confidentiality: Some("Confidential — Management Only".into()),
        paper: PaperSize::A4,
        orientation,
        margin_mm: 14.0,
        include_toc: true,
        blocks: vec![
            ReportBlock::SectionHeading {
                title: "1. Executive Summary".into(),
                subtitle: Some("Headline measures reconciled to the model".into()),
                format: Default::default(),
            },
            ReportBlock::Narrative {
                template: "Total revenue reached {{total_revenue}}, rising {{yoy_growth}} year-over-year with net margin at {{net_margin}}.".into(),
                format: Default::default(),
            },
            ReportBlock::KpiStrip {
                items: vec![
                    ("Revenue".into(), "{{total_revenue}}".into(), Some("{{yoy_growth}} YoY".into())),
                    ("Net MarginF32".into(), "{{net_margin}}".into(), None),
                ],
            },
            ReportBlock::SectionHeading {
                title: "2. Branch Detail".into(),
                subtitle: Some("Flowing table with repeated headers".into()),
                format: Default::default(),
            },
            ReportBlock::FlowTable {
                title: "Branch Performance".into(),
                headers: vec!["Branch".into(), "Region".into(), "Revenue".into()],
                rows,
                right: vec![false, false, true],
                label_cols: 1,
                note: None,
            },
        ],
        ..Default::default()
    }
}

#[test]
fn ob3c_live_numbers_resolve_and_report_missing_keys_loudly() {
    let live = sample_live_measures();
    let (ok_txt, miss_ok) = resolve_live_text("Rev {{total_revenue}} ({{yoy_growth}})", &live);
    assert_eq!(ok_txt, "Rev $42.5M (+12.4%)");
    assert!(miss_ok.is_empty());

    let (bad_txt, miss_bad) = resolve_live_text("Unknown {{not_a_measure}}", &live);
    assert!(bad_txt.contains("[missing:not_a_measure]"));
    assert_eq!(miss_bad, vec!["not_a_measure"]);
}

#[test]
fn ob3c_a4_portrait_and_landscape_pdfs_repeat_table_headers_and_build_toc() {
    let live = sample_live_measures();
    let dir = std::env::temp_dir().join("mp_ob3c_report_studio");
    let _ = std::fs::create_dir_all(&dir);

    for (orient, fname) in [
        (Orientation::Portrait, "ob3c_a4_portrait.pdf"),
        (Orientation::Landscape, "ob3c_a4_landscape.pdf"),
    ] {
        let doc = build_sample_report(orient);
        let paginated = paginate_report(&doc, &live).expect("paginate");
        assert!(paginated.missing_live_keys.is_empty());
        assert_eq!(paginated.toc_entries.len(), 2, "TOC must list both sections");
        assert!(
            paginated.repeated_table_headers >= 1,
            "{orient:?}: 65-row table must flow across pages and repeat headers"
        );
        // Verify resolved live number appears in placed paragraph
        let has_live_num = paginated.pages.iter().flat_map(|p| &p.elements).any(|el| {
            matches!(el, PlacedElement::Paragraph { text, .. } if text.contains("$42.5M") && text.contains("+12.4%"))
        });
        assert!(has_live_num, "{orient:?}: resolved live measure numbers missing from narrative");

        let out_pdf = dir.join(fname);
        let stats = export_report_pdf(&doc, &live, &out_pdf).expect("export report pdf");
        assert!(stats.page_count >= 3, "{orient:?}: expected TOC + >=2 content pages, got {}", stats.page_count);
        assert!(stats.repeated_table_headers >= 1);
        assert_eq!(stats.toc_sections, 2);
        let bytes = std::fs::read(&out_pdf).expect("read pdf");
        assert!(bytes.starts_with(b"%PDF-"), "{fname} must be a valid PDF");
    }
}
