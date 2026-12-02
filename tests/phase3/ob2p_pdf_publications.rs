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
    assert_eq!(recipes.len(), 5, "expected 5 starter BB publication recipes");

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

#[test]
fn ob2p_flatedecode_and_tounicode_cmap_real_lopdf_extraction() {
    use lopdf::{dictionary, Document, Object, Stream};
    use micro_parquet::pdf_publications::{import_pdf_publication, load_recipe};

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    // Font F1: standard Helvetica
    let font_f1_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });

    // Font F2: Type0/CID-like font with a compressed /ToUnicode CMap mapping 2-byte codes
    // <0001> -> 'F', <0002> -> 'Y', <0003> -> '2', <0004> -> '0', <0005> -> '5', <0006> -> '-', <0007> -> '6'
    let cmap_raw = b"/CIDInit /ProcSet findresource begin\n\
        12 dict begin\n\
        begincmap\n\
        1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n\
        7 beginbfchar\n\
        <0001> <0046>\n\
        <0002> <0059>\n\
        <0003> <0032>\n\
        <0004> <0030>\n\
        <0005> <0035>\n\
        <0006> <002D>\n\
        <0007> <0036>\n\
        endbfchar\n\
        endcmap\n\
        end\nend\n";
    let mut cmap_stream = Stream::new(dictionary! {}, cmap_raw.to_vec());
    cmap_stream.compress().expect("compress cmap");
    let cmap_id = doc.add_object(cmap_stream);
    let font_f2_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => "CIDTest",
        "ToUnicode" => cmap_id,
    });

    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_f1_id,
            "F2" => font_f2_id,
        },
    });

    // Page 1: Real Bangladesh Bank premittances.pdf structure (Bank-wise table, FlateDecode + CTM)
    let page1_ops = b"q 1 0 0 1 10 0 cm\n\
        BT /F1 10 Tf 1 0 0 1 30 760 Tm (BANGLADESH BANK) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 30 745 Tm (Statistics Department \\(BOP Division\\)) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 30 730 Tm (Workers' Remittance during the month of November, 2026) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 30 700 Tm (1 Agrani Bank PLC) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 240 700 Tm (209.27) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 300 700 Tm (95.77) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 360 700 Tm (55.27) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 420 700 Tm (34.78) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 480 700 Tm (19.88) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 540 700 Tm (205.69) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 30 685 Tm (2 Janata Bank PLC) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 240 685 Tm (36.78) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 300 685 Tm (4.82) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 360 685 Tm (5.50) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 420 685 Tm (4.07) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 480 685 Tm (4.61) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 540 685 Tm (18.99) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 30 670 Tm (Sub Total) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 240 670 Tm (246.05) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 300 670 Tm (100.59) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 360 670 Tm (60.77) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 420 670 Tm (38.85) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 480 670 Tm (24.49) Tj ET\n\
        BT /F1 8 Tf 1 0 0 1 540 670 Tm (224.68) Tj ET\n\
        Q\n";
    let mut s1 = Stream::new(dictionary! {}, page1_ops.to_vec());
    s1.compress().expect("compress page1");
    let c1_id = doc.add_object(s1);
    let p1_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => c1_id,
        "Resources" => resources_id,
    });

    // Page 2: Real Bangladesh Bank premittances.pdf Page 2 (FY x Month, using ToUnicode CMap font F2 + TJ)
    let page2_ops = b"BT /F1 10 Tf 1 0 0 1 30 760 Tm (In million USD) Tj ET\n\
        BT /F2 9 Tf 1 0 0 1 30 740 Tm <00010002> Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 110 740 Tm (Jul) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 160 740 Tm (Aug) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 210 740 Tm (Sept) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 260 740 Tm (Oct) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 710 740 Tm (Total) Tj ET\n\
        BT /F2 9 Tf 1 0 0 1 30 720 Tm <0003000400030005000600030007> Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 110 720 Tm [(2,477) -10 (.87)] TJ ET\n\
        BT /F1 9 Tf 1 0 0 1 160 720 Tm (2,421.89) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 210 720 Tm (2,685.56) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 260 720 Tm (2,562.44) Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 710 720 Tm (35,589.39) Tj ET\n";
    let mut s2 = Stream::new(dictionary! {}, page2_ops.to_vec());
    s2.compress().expect("compress page2");
    let c2_id = doc.add_object(s2);
    let p2_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => c2_id,
        "Resources" => resources_id,
    });

    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![p1_id.into(), p2_id.into()],
        "Count" => 2,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut pdf_bytes = Vec::new();
    doc.save_to(&mut pdf_bytes).expect("save compressed pdf");

    // 1. Verify FlateDecode + CTM + ToUnicode CMap extraction
    let boxes = extract_pdf_text_boxes(&pdf_bytes).expect("extract compressed pdf");
    assert!(
        boxes.iter().any(|b| b.page == 1 && b.text == "BANGLADESH BANK" && (b.x - 40.0).abs() < 0.1),
        "CTM +10 X shift should place BANGLADESH BANK at x=40: {:?}",
        boxes.iter().filter(|b| b.page == 1).take(5).collect::<Vec<_>>()
    );
    assert!(
        boxes.iter().any(|b| b.page == 2 && b.text == "2025-26"),
        "ToUnicode CMap should decode <0003000400030005000600030007> -> 2025-26: {:?}",
        boxes.iter().filter(|b| b.page == 2).collect::<Vec<_>>()
    );
    assert!(
        boxes.iter().any(|b| b.page == 2 && b.text == "2,477.87"),
        "TJ array should join 2,477.87"
    );

    // 2. Verify real BB recipes run on the extracted compressed PDF
    let bank_recipe = load_recipe(Path::new(
        "assets/pdf_recipes/bangladesh_bank/bb_provisional_remittances_banks.json",
    ))
    .expect("load bank recipe");
    let bank_res = run_recipe(&bank_recipe, &boxes, "2026-11").expect("run bank recipe");
    assert_eq!(bank_res.matched_pages, vec![1]);
    let agrani_oct = bank_res
        .observations
        .iter()
        .find(|o| o.breakdown.contains("Agrani") && o.period == "Prev_Month")
        .expect("Agrani Prev_Month");
    assert!((agrani_oct.value.unwrap() - 209.27).abs() < 1e-6);
    assert!(check_components_vs_total(&bank_res.observations, 0.02).is_empty());

    let fy_recipe = load_recipe(Path::new(
        "assets/pdf_recipes/bangladesh_bank/bb_provisional_remittances_fy.json",
    ))
    .expect("load fy recipe");
    let fy_res = run_recipe(&fy_recipe, &boxes, "2026-11").expect("run fy recipe");
    assert_eq!(fy_res.matched_pages, vec![2]);
    let fy_total = fy_res
        .observations
        .iter()
        .find(|o| o.breakdown == "2025-26" && o.period == "Total")
        .expect("2025-26 Total");
    assert!((fy_total.value.unwrap() - 35_589.39).abs() < 1e-6);

    // 3. Verify import_pdf_publication end-to-end on disk
    let tmp = std::env::temp_dir().join("pivotry_test_premittances.pdf");
    std::fs::write(&tmp, &pdf_bytes).expect("write temp pdf");
    let (df, summary) = import_pdf_publication(
        &tmp,
        &[Path::new("assets/pdf_recipes/bangladesh_bank").to_path_buf()],
    )
    .expect("import_pdf_publication");
    let _ = std::fs::remove_file(&tmp);
    assert!(summary.contains("PDF recipe"), "unexpected summary: {summary}");
    assert!(df.height() >= 5, "expected tidy rows, got {}", df.height());
}

#[test]
fn ob2p_unmatched_pdf_returns_coordinate_inspection_dataframe() {
    use lopdf::{dictionary, Document, Object, Stream};
    use micro_parquet::pdf_publications::import_pdf_publication;

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut s = Stream::new(
        dictionary! {},
        b"BT 1 0 0 1 72 720 Tm (Custom Uncalibrated Report) Tj ET".to_vec(),
    );
    s.compress().expect("compress");
    let c_id = doc.add_object(s);
    let p_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => c_id,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![p_id.into()],
            "Count" => 1,
        }),
    );
    let cat_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", cat_id);

    let tmp = std::env::temp_dir().join("pivotry_test_unmatched.pdf");
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).expect("save");
    std::fs::write(&tmp, &bytes).expect("write");

    let (df, summary) = import_pdf_publication(
        &tmp,
        &[Path::new("assets/pdf_recipes/bangladesh_bank").to_path_buf()],
    )
    .expect("inspect unmatched pdf");
    let _ = std::fs::remove_file(&tmp);
    assert!(summary.contains("no saved recipe matched"), "{summary}");
    assert_eq!(df.get_column_names(), vec!["page", "x", "y", "text"]);
    assert_eq!(df.height(), 1);
}

