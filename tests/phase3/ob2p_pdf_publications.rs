//! OB2p — Bangladesh Bank PDF Publication Recipes, Layout-Change Refusal,
//! Vintage Series Store & Reconciliation Cross-Checks.

use std::path::Path;

use micro_parquet::pdf_publications::{
    check_components_vs_total, check_cross_table, extract_pdf_text_boxes, load_recipe_pack,
    observations_to_df, run_recipe, CheckKind, TidyObservation, VintageStore,
};

/// Build a minimal valid multi-page text-layer PDF containing positioned `(x, y, text)` entries.
fn build_text_pdf(pages: &[Vec<(f64, f64, &str)>]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.4\n");
    for (idx, page_items) in pages.iter().enumerate() {
        let mut stream = String::new();
        for (x, y, txt) in page_items {
            let escaped = txt.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
            stream.push_str(&format!("BT\n1 0 0 1 {x:.1} {y:.1} Tm\n({escaped}) Tj\nET\n"));
        }
        out.push_str(&format!(
            "{} 0 obj\n<< /Length {} >>\nstream\n{}endstream\nendobj\n",
            idx + 1,
            stream.len(),
            stream
        ));
    }
    out.push_str("%%EOF\n");
    out.into_bytes()
}

#[test]
fn ob2p_bangladesh_bank_starter_pack_extracts_all_three_publications_and_refuses_changed_layout() {
    let pack_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("pdf_recipes")
        .join("bangladesh_bank");
    let recipes = load_recipe_pack(&pack_dir).expect("load Bangladesh Bank starter recipe pack");
    assert_eq!(recipes.len(), 3, "expected 3 starter BB publication recipes");

    let mei_recipe = recipes.iter().find(|r| r.id == "bb_mei_money_reserve").unwrap();
    let trends_recipe = recipes.iter().find(|r| r.id == "bb_econ_trends_ia").unwrap();
    let remit_recipe = recipes.iter().find(|r| r.id == "bb_remittance_inflows").unwrap();

    // 1. Major Economic Indicators (paired bracketed % lines + missing tokens --- / N A)
    let mei_pdf = build_text_pdf(&[vec![
        (40.0, 760.0, "Major Economic Indicators"),
        (40.0, 740.0, "Broad Money"),
        (40.0, 700.0, "Net Foreign Assets"),
        (260.0, 700.0, "285,410.5"),
        (390.0, 700.0, "290,120.0"),
        (260.0, 686.0, "(+4.2%)"),
        (390.0, 686.0, "(+5.8%)"),
        (40.0, 660.0, "Reserve Money"),
        (260.0, 660.0, "---"),
        (390.0, 660.0, "N A"),
    ]]);
    let mei_boxes = extract_pdf_text_boxes(&mei_pdf).expect("extract MEI text boxes");
    let mei_res = run_recipe(mei_recipe, &mei_boxes, "2025-09").expect("run MEI recipe");
    // Verify paired % change observation
    let pct_obs = mei_res
        .observations
        .iter()
        .find(|o| o.indicator == "Net Foreign Assets (% change)" && o.period == "Sep-25")
        .expect("paired percent change observation");
    assert!((pct_obs.value.unwrap() - 5.8).abs() < 1e-6);
    assert_eq!(pct_obs.unit, "%");
    assert_eq!(pct_obs.status, "P");
    // Verify missing tokens ("---", "N A") become None, NEVER 0.0
    let rm_obs: Vec<_> = mei_res
        .observations
        .iter()
        .filter(|o| o.indicator == "Reserve Money")
        .collect();
    assert_eq!(rm_obs.len(), 2);
    assert!(rm_obs.iter().all(|o| o.value.is_none()), "missing tokens must never become 0.0");

    // 2. Monthly Economic Trends Table IA (FY carry-down 2024-25P + Sept -> September)
    let trends_pdf = build_text_pdf(&[vec![
        (40.0, 760.0, "Table IA"),
        (120.0, 760.0, "Selected Economic Indicators"),
        (40.0, 720.0, "2024-25P"),
        (40.0, 700.0, "July"),
        (220.0, 700.0, "3,820.4"),
        (380.0, 700.0, "5,110.2"),
        (40.0, 680.0, "Sept"),
        (220.0, 680.0, "4,015.0"),
        (380.0, 680.0, "5,290.8"),
    ]]);
    let trends_boxes = extract_pdf_text_boxes(&trends_pdf).expect("extract Trends text boxes");
    let trends_res = run_recipe(trends_recipe, &trends_boxes, "2026-02").expect("run Trends recipe");
    let sept_export = trends_res
        .observations
        .iter()
        .find(|o| o.indicator == "Export Receipts" && o.breakdown == "September")
        .expect("Sept normalized to September");
    assert_eq!(sept_export.period, "2024-25 September");
    assert_eq!(sept_export.status, "P");
    assert!((sept_export.value.unwrap() - 4015.0).abs() < 1e-6);

    // 3. Workers' Remittance Inflows (2-page stitch + Barisal -> Barishal + 9-col DataFrame)
    let remit_pdf = build_text_pdf(&[
        vec![
            (40.0, 760.0, "Workers' Remittance"),
            (40.0, 740.0, "District"),
            (40.0, 700.0, "Dhaka"),
            (250.0, 700.0, "610.50"),
            (380.0, 700.0, "640.00"),
            (40.0, 680.0, "Barisal"),
            (250.0, 680.0, "120.25"),
            (380.0, 680.0, "130.00"),
        ],
        vec![
            (40.0, 700.0, "Chattogram"),
            (250.0, 700.0, "410.00"),
            (380.0, 700.0, "430.00"),
            (40.0, 680.0, "Total"),
            (250.0, 680.0, "1,140.75"),
            (380.0, 680.0, "1,250.00"), // intentional 50.00 discrepancy on Aug-26P
        ],
    ]);
    let remit_boxes = extract_pdf_text_boxes(&remit_pdf).expect("extract Remittance text boxes");
    let remit_res = run_recipe(remit_recipe, &remit_boxes, "2026-08").expect("run Remittance recipe");
    assert_eq!(remit_res.matched_pages, vec![1, 2], "stitched page 1 + page 2");
    assert!(
        remit_res.observations.iter().any(|o| o.breakdown == "Barishal"),
        "Barisal normalized to Barishal"
    );
    let df = observations_to_df(&remit_res.observations).expect("convert to canonical DataFrame");
    assert_eq!(
        df.get_column_names(),
        vec![
            "indicator",
            "breakdown",
            "period",
            "value",
            "unit",
            "status",
            "publication",
            "issue",
            "page",
        ]
    );
    assert_eq!(df.height(), 8);

    // Components-vs-Total check catches the Aug-26 discrepancy (1200 vs 1250) with page refs
    let total_diffs = check_components_vs_total(&remit_res.observations, 0.01);
    assert_eq!(total_diffs.len(), 1);
    assert_eq!(total_diffs[0].kind, CheckKind::ComponentsVsTotal);
    assert!((total_diffs[0].diff - (-50.0)).abs() < 1e-6);
    assert_eq!(total_diffs[0].pages, vec![1, 2]);

    // 4. OB2p Gate: Changed-layout PDF MUST be refused loudly (never guessed or imported)
    let changed_pdf = build_text_pdf(&[vec![
        (40.0, 760.0, "Completely Renamed Table Heading"),
        (40.0, 700.0, "Dhaka"),
        (250.0, 700.0, "610.50"),
    ]]);
    let changed_boxes = extract_pdf_text_boxes(&changed_pdf).unwrap();
    let err = run_recipe(remit_recipe, &changed_boxes, "2026-09")
        .expect_err("changed layout must be refused loudly");
    assert!(
        err.to_string().contains("Layout changed"),
        "expected 'Layout changed' error, got: {err}"
    );
}

#[test]
fn ob2p_vintage_store_tracks_revisions_and_cross_table_check_flags_annex_mismatch() {
    let mut store = VintageStore::default();
    store.append_issue(vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Total".into(),
        period: "Aug-26".into(),
        value: Some(2150.00),
        unit: "million USD".into(),
        status: "P".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-08".into(),
        page: 1,
        is_subtotal: true,
    }]);
    store.append_issue(vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Total".into(),
        period: "Aug-26".into(),
        value: Some(2184.50),
        unit: "million USD".into(),
        status: "R".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-09".into(),
        page: 1,
        is_subtotal: true,
    }]);

    let latest = store.latest_series();
    assert_eq!(latest.len(), 1);
    assert!((latest[0].value.unwrap() - 2184.50).abs() < 1e-6);
    assert_eq!(latest[0].status, "R");

    let revs = store.revisions_view();
    assert_eq!(revs.len(), 1);
    assert_eq!(revs[0].old_issue, "2026-08");
    assert_eq!(revs[0].new_issue, "2026-09");
    assert_eq!(revs[0].old_status, "P");
    assert_eq!(revs[0].new_status, "R");
    assert!((revs[0].delta.unwrap() - 34.50).abs() < 1e-6);

    // Real-world BB discrepancy example from docs/pivotry-plan.md:
    // FY 2014-15 is 15,316.91 in Annex-I and 15,553.16 in Annex-II.
    let annex_i = vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Total".into(),
        period: "2014-15".into(),
        value: Some(15_316.91),
        unit: "million USD".into(),
        status: "final".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-08".into(),
        page: 4,
        is_subtotal: true,
    }];
    let annex_ii = vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Total".into(),
        period: "2014-15".into(),
        value: Some(15_553.16),
        unit: "million USD".into(),
        status: "final".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-08".into(),
        page: 7,
        is_subtotal: true,
    }];
    let cross_diffs = check_cross_table(&annex_i, &annex_ii, 0.01);
    assert_eq!(cross_diffs.len(), 1);
    assert_eq!(cross_diffs[0].kind, CheckKind::CrossTable);
    assert!((cross_diffs[0].diff - 236.25).abs() < 1e-6);
    assert_eq!(cross_diffs[0].pages, vec![4, 7]);
}
