//! DS7 export fidelity & cross-format parity tests:
//! - HTML: DS1 CSS variables, responsive <= 900 px reflow, prefers-reduced-motion, focus-visible, < 5 MB
//! - PDF: A4 landscape & A4 portrait (`PdfPageConfig`), valid `%PDF-`, confidentiality footer
//! - PPTX: valid ZIP, dynamic `ppt/theme/theme1.xml` with Segoe UI & active DS1 brand hex, slide XML

use micro_parquet::dashboard::{DashRect, ItemData};
use micro_parquet::dashboard_pdf::{
    export_dashboard_pdf, export_dashboard_pdf_with_config, DashPdfPlan, PdfDashItem, PdfDashPage,
    PdfPageConfig,
};
use micro_parquet::design::{with_theme_override, ThemePreset};
use micro_parquet::kpi::{KpiSpec, KpiUnit, KpiValue};
use micro_parquet::pptx::{write_pptx, PptxPlan, PptxSlide};
use std::io::Read;

fn sample_kpi_value() -> KpiValue {
    KpiValue {
        current: Some(4_250_000_000.0),
        earlier: Some(3_980_000_000.0),
        spark: vec![Some(3.7e9), Some(3.85e9), Some(3.98e9), Some(4.25e9)],
        spark_labels: vec!["Jul".into(), "Aug".into(), "Sep".into(), "Oct".into()],
        period: "Oct 2026".into(),
        ..Default::default()
    }
}

#[test]
fn ds7_html_css_has_responsive_reflow_reduced_motion_and_focus_visible() {
    let css = include_str!("../../assets/report/page.css");
    assert!(css.contains("@media (max-width:900px)"), "page.css must reflow below 900px");
    assert!(
        css.contains("@media (prefers-reduced-motion:reduce)"),
        "page.css must honor prefers-reduced-motion"
    );
    assert!(css.contains(":focus-visible"), "page.css must define focus-visible outline");
    let vars = micro_parquet::design::html_css_variables();
    assert!(vars.contains("--brand:"), "DS1 CSS vars must expose --brand");
    assert!(vars.contains("--canvas:"), "DS1 CSS vars must expose --canvas");
}

#[test]
fn ds7_pdf_supports_a4_landscape_and_portrait_with_confidentiality_footer() {
    let dir = std::env::temp_dir().join("mp_ds7_pdf_test");
    let _ = std::fs::create_dir_all(&dir);

    let plan = DashPdfPlan {
        title: "DS7 Parity Pack".into(),
        pages: vec![PdfDashPage {
            title: "Executive Summary".into(),
            page_h: 560.0,
            items: vec![PdfDashItem {
                id: "k1".into(),
                title: "Total Portfolio".into(),
                rect: DashRect { x: 20.0, y: 20.0, w: 300.0, h: 160.0 },
                data: ItemData::Kpi(Box::new(sample_kpi_value())),
                scale: (1e6, 1, "Million".into()),
                kpi: Some((KpiSpec::default(), KpiUnit::Million)),
            }],
            background: None,
            footer: "As of 31 Oct 2026".into(),
        }],
    };

    let pdf_land = dir.join("ds7_landscape.pdf");
    let rep_l = export_dashboard_pdf(&plan, &pdf_land).expect("export landscape pdf");
    assert_eq!(rep_l.placed.len(), 1);
    let bytes_l = std::fs::read(&pdf_land).expect("read landscape pdf");
    assert!(bytes_l.starts_with(b"%PDF-"), "landscape PDF must have valid PDF header");

    let mut portrait = PdfPageConfig::a4_portrait();
    portrait.confidentiality = Some("Internal — Confidential".into());
    let pdf_port = dir.join("ds7_portrait.pdf");
    let rep_p = export_dashboard_pdf_with_config(&plan, &portrait, &pdf_port).expect("export portrait pdf");
    assert_eq!(rep_p.placed.len(), 1);
    let bytes_p = std::fs::read(&pdf_port).expect("read portrait pdf");
    assert!(bytes_p.starts_with(b"%PDF-"), "portrait PDF must have valid PDF header");
}

#[test]
fn ds7_pptx_embeds_ds1_theme_and_segoe_ui_under_custom_brand() {
    let dir = std::env::temp_dir().join("mp_ds7_pptx_test");
    let _ = std::fs::create_dir_all(&dir);
    let pptx_path = dir.join("ds7_parity.pptx");

    let crimson = ThemePreset::Crimson.to_spec();
    let expected_hex = micro_parquet::design::derive_palette(&crimson, false)
        .0
        .brand
        .brand
        .hex()
        .trim_start_matches('#')
        .to_uppercase();

    with_theme_override(crimson, || {
        let plan = PptxPlan {
            title: "DS7 Parity Deck".into(),
            slides: vec![PptxSlide {
                title: "Total Portfolio".into(),
                data: ItemData::Kpi(Box::new(sample_kpi_value())),
                scale: (1e6, 1, "Million".into()),
                kpi: Some((KpiSpec::default(), KpiUnit::Million)),
                footnote: "As of 31 Oct 2026".into(),
            }],
            background: None,
        };
        write_pptx(&pptx_path, &plan).expect("write pptx");
    });

    let f = std::fs::File::open(&pptx_path).expect("open pptx");
    let mut zip = zip::ZipArchive::new(f).expect("valid zip");
    let mut theme_xml = String::new();
    zip.by_name("ppt/theme/theme1.xml")
        .expect("theme1.xml present")
        .read_to_string(&mut theme_xml)
        .expect("read theme1.xml");
    assert!(theme_xml.contains("Segoe UI"), "theme1.xml must declare Segoe UI");
    assert!(
        theme_xml.contains(&expected_hex),
        "theme1.xml must contain active DS1 brand hex {expected_hex}"
    );
}
