//! OB2p + Group D — Real Bangladesh Bank PDF Publication Importer Tests.

use std::path::Path;

use micro_parquet::pdf_publications::{
    check_components_vs_total, check_cross_table, default_recipe_dirs_from, extract_pdf_text_boxes,
    import_pdf_publication, inspect_pdf_layout, load_recipe, load_recipe_pack, observations_to_df,
    run_recipe, CheckKind, TidyObservation, VintageStore,
};

#[test]
fn group_d_real_bb_remittance_pdf_21nov2026_imports_and_reconciles() {
    let pdf_path = Path::new("tests/fixtures/pdf/21Nov2026.pdf");
    let recipe_dir = Path::new("assets/pdf_recipes/bangladesh_bank");

    // 1. import_pdf_publication matches bb_provisional_remittances_banks on the real PDF
    let (df, summary) = match import_pdf_publication(pdf_path, &[recipe_dir.to_path_buf()]) {
        Ok(v) => v,
        Err(e) => {
            let bytes = std::fs::read(pdf_path).unwrap();
            let boxes = extract_pdf_text_boxes(&bytes).unwrap();
            for b in boxes.iter().filter(|b| b.page == 1).take(15) {
                eprintln!("HDR x={:.1} y={:.1} | {:?}", b.x, b.y, b.text);
            }
            panic!("import real 21Nov2026.pdf: {e}");
        }
    };
    assert!(
        summary.contains("bb_provisional_remittances_banks"),
        "unexpected summary: {summary}"
    );
    assert!(df.height() >= 250, "expected >=250 tidy observations, got {}", df.height());

    // 2. Verify Agrani Bank PLC, October 2026 == 209.27 million USD and 01-21 November 2026 total
    let bytes = std::fs::read(pdf_path).expect("read 21Nov2026.pdf");
    let boxes = extract_pdf_text_boxes(&bytes).expect("extract text boxes");
    let recipe = load_recipe(&recipe_dir.join("bb_provisional_remittances_banks.json"))
        .expect("load remittance recipe");
    let res = run_recipe(&recipe, &boxes, "2026-11-21").expect("run remittance recipe");
    assert_eq!(res.matched_pages, vec![1]);

    let got_p: Vec<&str> = res
        .observations
        .iter()
        .filter(|o| o.breakdown == "Agrani Bank PLC")
        .map(|o| o.period.as_str())
        .collect();
    let agrani_oct = res
        .observations
        .iter()
        .find(|o| o.breakdown == "Agrani Bank PLC" && o.period == "October 2026")
        .unwrap_or_else(|| panic!("Agrani Bank PLC / October 2026, got periods: {got_p:?}"));
    assert_eq!(agrani_oct.unit, "million USD");
    assert!(
        (agrani_oct.value.unwrap() - 209.27).abs() < 1e-6,
        "Agrani Oct 2026 = {:?}",
        agrani_oct.value
    );

    let agrani_nov = res
        .observations
        .iter()
        .find(|o| o.breakdown == "Agrani Bank PLC" && o.period == "01-21 November 2026")
        .expect("Agrani Bank PLC / 01-21 November 2026");
    assert!((agrani_nov.value.unwrap() - 185.81).abs() < 1e-6);

    // Sum of all individual non-subtotal bank rows for 01-21 November 2026 vs Grand Total (2237.15)
    let grand_total = res
        .observations
        .iter()
        .find(|o| o.breakdown == "Grand Total" && o.period == "01-21 November 2026")
        .expect("Grand Total / 01-21 November 2026")
        .value
        .unwrap();
    assert!((grand_total - 2237.15).abs() < 1e-6, "Grand Total = {grand_total}");

    let bank_sum: f64 = res
        .observations
        .iter()
        .filter(|o| !o.is_subtotal && o.period == "01-21 November 2026")
        .filter_map(|o| o.value)
        .sum();
    // 60 bank rows rounded to 2 decimal places sum to within 0.15 of the unrounded Grand Total
    assert!(
        (bank_sum - grand_total).abs() <= 0.15,
        "01-21 Nov bank sum ({bank_sum:.2}) vs PDF Grand Total ({grand_total:.2})"
    );

    // 3. Changing the year in the PDF headings (2026 -> 2027) must label periods from the PDF's
    // own headings ("October 2027", "01-21 November 2027"), never hardcoded "October 2026".
    let mut boxes_2027 = boxes.clone();
    for b in &mut boxes_2027 {
        if b.text.contains("2026") {
            b.text = b.text.replace("2026", "2027");
        }
    }
    let res_2027 = run_recipe(&recipe, &boxes_2027, "2027-11-21").expect("run remittance recipe on 2027");
    let got_periods: Vec<&str> = res_2027
        .observations
        .iter()
        .filter(|o| o.breakdown == "Agrani Bank PLC")
        .map(|o| o.period.as_str())
        .collect();
    assert!(
        res_2027
            .observations
            .iter()
            .any(|o| o.breakdown == "Agrani Bank PLC" && o.period == "October 2027" && (o.value.unwrap() - 209.27).abs() < 1e-6),
        "expected Agrani Bank PLC / October 2027 from PDF heading, got periods: {got_periods:?}"
    );
    assert!(
        res_2027
            .observations
            .iter()
            .any(|o| o.breakdown == "Agrani Bank PLC" && o.period == "01-21 November 2027" && (o.value.unwrap() - 185.81).abs() < 1e-6),
        "expected Agrani Bank PLC / 01-21 November 2027 from PDF heading"
    );
    assert!(
        !res_2027.observations.iter().any(|o| o.period.contains("2026")),
        "must not leak hardcoded 2026 period when PDF headings say 2027"
    );

    // 4. A copy with one column heading changed is refused with "Layout changed", not imported
    let mut mutated = boxes.clone();
    let mut changed_any = false;
    for b in &mut mutated {
        if b.text.contains("01-21") {
            b.text = b.text.replace("01-21", "99-99");
            changed_any = true;
        }
    }
    assert!(changed_any, "must find and mutate 01-21 heading");
    let err = run_recipe(&recipe, &mutated, "2026-11-21")
        .expect_err("changed column heading must be refused");
    assert!(
        err.to_string().contains("Layout changed"),
        "expected 'Layout changed' error, got: {err}"
    );
}

#[test]
fn group_d_real_bb_mei_oct2026_broad_money_matches_pdftotext_exactly() {
    let pdf_path = Path::new("tests/fixtures/pdf/10.Oct2026.pdf");
    let recipe_dir = Path::new("assets/pdf_recipes/bangladesh_bank");

    let (df, summary) = import_pdf_publication(pdf_path, &[recipe_dir.to_path_buf()])
        .expect("import real 10.Oct2026.pdf");
    assert!(summary.contains("bb_mei_money_credit"), "unexpected summary: {summary}");
    assert!(df.height() >= 60, "expected >=60 observations, got {}", df.height());

    let bytes = std::fs::read(pdf_path).expect("read 10.Oct2026.pdf");
    let boxes = extract_pdf_text_boxes(&bytes).expect("extract 10.Oct2026 boxes");
    let recipe = load_recipe(&recipe_dir.join("bb_major_economic_indicators.json"))
        .expect("load MEI recipe");
    let res = run_recipe(&recipe, &boxes, "2026-10").expect("run MEI recipe");
    assert_eq!(res.matched_pages, vec![5], "must match Page 5 (1. Money and Credit), not cover/TOC");

    // Exact figures verified by hand against `pdftotext -layout -f 5 -l 5 tests/fixtures/pdf/10.Oct2026.pdf -`
    let lookup = |label: &str, period: &str| -> f64 {
        let got: Vec<&str> = res
            .observations
            .iter()
            .filter(|o| o.breakdown.contains(label) && o.unit == "Crore Taka")
            .map(|o| o.period.as_str())
            .collect();
        res.observations
            .iter()
            .find(|o| o.breakdown.contains(label) && o.period == period && o.unit == "Crore Taka")
            .unwrap_or_else(|| panic!("missing ({label:?}, {period:?}), got periods: {got:?}"))
            .value
            .unwrap()
    };

    assert!((lookup("Net Foreign Assets", "June 2025") - 315_894.0).abs() < 1e-6);
    assert!((lookup("Net Foreign Assets", "September 2026") - 384_073.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "June 2025") - 2_174_622.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "September 2025") - 2_189_987.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "June 2026") - 2_416_278.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "September 2026") - 2_474_136.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "July-September FY26") - 15_365.0).abs() < 1e-6);
    assert!((lookup("Broad money (A+B)", "July-September FY27") - 57_859.0).abs() < 1e-6);
    assert!((lookup("Private Sector", "September 2026") - 1_827_942.0).abs() < 1e-6);
}

#[test]
fn group_d_unmatched_pdf_is_refused_loudly_and_exe_folder_finds_recipes() {
    let recipe_dir = Path::new("assets/pdf_recipes/bangladesh_bank");

    // 1. Out-of-scope / unmatched real PDF is refused loudly naming tried recipes (R16: the weekly
    // indicators now have a recipe, so the interest-rate report is the file no recipe reads)
    let weekly_pdf = Path::new("tests/fixtures/pdf/08.wair_Aug2026.pdf");
    let err = import_pdf_publication(weekly_pdf, &[recipe_dir.to_path_buf()])
        .expect_err("unmatched PDF must be refused loudly, not silently opened as raw coords");
    let msg = err.to_string();
    assert!(msg.contains("No PDF recipe matched"), "{msg}");
    assert!(msg.contains("bb_provisional_remittances_banks"), "{msg}");
    assert!(msg.contains("bb_mei_money_credit"), "{msg}");

    // 2. Explicit inspect_pdf_layout returns (page, x, y, text) for recipe authoring
    let (layout_df, summary) = inspect_pdf_layout(weekly_pdf).expect("explicit inspect_pdf_layout");
    assert!(summary.contains("PDF layout inspected"), "{summary}");
    assert_eq!(layout_df.get_column_names(), vec!["page", "x", "y", "text"]);
    assert!(layout_df.height() > 20);

    // 3. Simulated installed exe folder layout finds packaged recipes
    let sim_root = std::env::temp_dir().join("pivotry_group_d_exe_layout_test");
    let _ = std::fs::remove_dir_all(&sim_root);
    let sim_recipes = sim_root.join("pivotry_data/pdf_recipes/bangladesh_bank");
    std::fs::create_dir_all(&sim_recipes).unwrap();
    std::fs::copy(
        recipe_dir.join("bb_provisional_remittances_banks.json"),
        sim_recipes.join("bb_provisional_remittances_banks.json"),
    )
    .unwrap();
    let sim_exe = sim_root.join("pivotry.exe");
    let found_dirs = default_recipe_dirs_from(Some(&sim_exe), Some(&sim_root.join("pivotry_data")));
    assert!(
        found_dirs.iter().any(|d| d == &sim_recipes),
        "expected {sim_recipes:?} in {found_dirs:?}"
    );
    let pack = load_recipe_pack(&sim_recipes).expect("load pack from simulated installed folder");
    assert_eq!(pack.len(), 1);
    let _ = std::fs::remove_dir_all(&sim_root);
}

#[test]
fn ob2p_vintage_store_tracks_revisions_and_cross_table_check_flags_annex_mismatch() {
    let mut store = VintageStore::default();
    let aug_issue = vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Dhaka".into(),
        period: "Jul-26".into(),
        value: Some(1_120.50),
        unit: "million USD".into(),
        status: "P".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-08".into(),
        page: 1,
        is_subtotal: false,
    }];
    let sep_issue = vec![TidyObservation {
        indicator: "Workers' Remittance".into(),
        breakdown: "Dhaka".into(),
        period: "Jul-26".into(),
        value: Some(1_155.00),
        unit: "million USD".into(),
        status: "R".into(),
        publication: "Monthly Report on Workers' Remittance Inflows".into(),
        issue: "2026-09".into(),
        page: 1,
        is_subtotal: false,
    }];

    store.append_issue(aug_issue);
    store.append_issue(sep_issue);

    let latest = store.latest_series();
    assert_eq!(latest.len(), 1);
    assert_eq!(latest[0].issue, "2026-09");
    assert_eq!(latest[0].status, "R");
    assert!((latest[0].value.unwrap() - 1_155.00).abs() < 1e-6);

    let revs = store.revisions_view();
    assert_eq!(revs.len(), 1);
    assert_eq!(revs[0].old_issue, "2026-08");
    assert_eq!(revs[0].new_issue, "2026-09");
    assert_eq!(revs[0].old_status, "P");
    assert_eq!(revs[0].new_status, "R");
    assert!((revs[0].delta.unwrap() - 34.50).abs() < 1e-6);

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

    let df = observations_to_df(&latest).expect("observations_to_df");
    assert_eq!(df.height(), 1);
    assert!(check_components_vs_total(&latest, 0.01).is_empty());
}

#[test]
fn ob2p_flatedecode_and_tounicode_cmap_real_lopdf_extraction() {
    use lopdf::{dictionary, Document, Object, Stream};

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_f1_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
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
        "Font" => dictionary! { "F1" => font_f1_id, "F2" => font_f2_id },
    });
    let ops = b"q 1 0 0 1 10 0 cm\n\
        BT /F2 9 Tf 1 0 0 1 30 720 Tm <0003000400030005000600030007> Tj ET\n\
        BT /F1 9 Tf 1 0 0 1 110 720 Tm [(2,477) -10 (.87)] TJ ET\n\
        Q\n";
    let mut s = Stream::new(dictionary! {}, ops.to_vec());
    s.compress().expect("compress");
    let c_id = doc.add_object(s);
    let p_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => c_id,
        "Resources" => resources_id,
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

    let mut pdf_bytes = Vec::new();
    doc.save_to(&mut pdf_bytes).expect("save");
    let boxes = extract_pdf_text_boxes(&pdf_bytes).expect("extract");
    assert!(boxes.iter().any(|b| b.text == "2025-26" && (b.x - 40.0).abs() < 0.1));
    assert!(boxes.iter().any(|b| b.text == "2,477.87"));
}

#[test]
fn r5_unreadable_period_heading_is_refused_naming_the_column() {
    let bytes = std::fs::read("tests/fixtures/pdf/21Nov2026.pdf").expect("read fixture");
    let boxes = extract_pdf_text_boxes(&bytes).expect("extract boxes");
    let recipes = load_recipe_pack(Path::new("assets/pdf_recipes/bangladesh_bank"))
        .expect("load recipes");
    let recipe = recipes
        .iter()
        .find(|r| r.id == "bb_provisional_remittances_banks")
        .expect("remittance recipe");
    // Remove every heading box that sits over the first value column (October). R16: the recipe
    // finds its columns from the headings, so the October numbers are left with no column: refused.
    let mut mutated = boxes.clone();
    let before = mutated.len();
    mutated.retain(|b| !(b.x < 260.0 && b.y > 890.0 && (b.text.contains("October") || b.text.trim() == "2026")));
    assert!(mutated.len() < before, "must remove at least one heading box");
    let err = run_recipe(recipe, &mutated, "2026-11-21").expect_err("must refuse");
    let msg = err.to_string();
    assert!(msg.contains("Layout changed"), "got: {msg}");
    assert!(msg.contains("209.27") && msg.contains("left of the first dated column"), "must name the stray number, got: {msg}");
}
