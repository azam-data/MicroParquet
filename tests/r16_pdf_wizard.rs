//! R16: the PDF import wizard's scan on the real Bangladesh Bank publications. Every expected number was read by hand
//! from `pdftotext -layout` on the same page of the same file.

use std::path::{Path, PathBuf};

use micro_parquet::pdf_publications::{extract_pdf_text_boxes, load_recipe, run_recipe, scan_pdf_publication, RecipeOutcome, TidyObservation};

fn pack() -> Vec<PathBuf> {
    vec![PathBuf::from("assets/pdf_recipes/bangladesh_bank")]
}

/// Developer aid for writing a recipe: `R16_DUMP="<pdf>" R16_PAGE=3 cargo test --test r16_pdf_wizard dump -- --nocapture`.
#[test]
fn dump_boxes_when_asked() {
    let (Ok(f), Ok(p)) = (std::env::var("R16_DUMP"), std::env::var("R16_PAGE")) else { return };
    let page: usize = p.parse().unwrap_or(1);
    let boxes = extract_pdf_text_boxes(&std::fs::read(Path::new(&f)).unwrap()).unwrap();
    for b in boxes.iter().filter(|b| b.page == page) {
        println!("y={:7.1} x={:7.1} | {}", b.y, b.x, b.text);
    }
}

/// Developer aid: prints what every recipe made of a file. `R16_SCAN="<pdf>" cargo test --test r16_pdf_wizard scan -- --nocapture`.
#[test]
fn scan_when_asked() {
    let Ok(f) = std::env::var("R16_SCAN") else { return };
    let scan = scan_pdf_publication(Path::new(&f), &pack()).unwrap();
    for t in &scan.trials {
        match &t.outcome {
            RecipeOutcome::Matched(r) => {
                println!("MATCHED {} pages {:?} regions {:?}", t.recipe.id, r.matched_pages, r.regions);
                for o in &r.observations {
                    println!("  {} | {} | {} | {:?} | {} | {} | sub={}", o.indicator, o.breakdown, o.period, o.value, o.unit, o.status, o.is_subtotal);
                }
            }
            other => println!("{} -> {:?}", t.recipe.id, other),
        }
    }
}

fn value(obs: &[TidyObservation], breakdown: &str, period: &str) -> f64 {
    let periods: Vec<&str> = obs.iter().filter(|o| o.breakdown == breakdown).map(|o| o.period.as_str()).collect();
    obs.iter()
        .find(|o| o.breakdown == breakdown && o.period == period)
        .unwrap_or_else(|| panic!("({breakdown}, {period}) not found; periods: {periods:?}"))
        .value
        .expect("a number")
}

fn matched(f: &str) -> Vec<(String, Vec<TidyObservation>, Vec<usize>)> {
    let scan = scan_pdf_publication(Path::new(f), &pack()).expect("scan");
    scan.matched().into_iter().map(|(r, res)| (r.id.clone(), res.observations.clone(), res.matched_pages.clone())).collect()
}

#[test]
fn r16_government_borrowing_table_1_matches_pdftotext_with_headings_read_from_the_pdf() {
    // pdftotext -layout -f 4 -l 4 tests/fixtures/pdf/7.Jul26.pdf -
    let m = matched("tests/fixtures/pdf/7.Jul26.pdf");
    assert_eq!(m.len(), 1, "only the borrowing recipe reads this file");
    let (id, obs, pages) = &m[0];
    assert_eq!((id.as_str(), pages.as_slice()), ("bb_govt_domestic_borrowing_sources", &[4][..]));
    assert_eq!(obs.len(), 18);
    let out26 = "FY27 Outstanding at the end of July 2026";
    let out25 = "FY26 Outstanding at the end of July 2025";
    for (b, o26, f27, o25, f26, c1, c2) in [
        ("Banks", 695_597.6, 15_574.9, 548_597.5, 2_567.8, 2.3, 0.5),
        ("Non-banking sources", 479_985.0, 4_092.4, 481_659.6, 5_958.8, 0.9, 1.3),
        ("Total", 1_175_582.6, 19_667.3, 1_030_257.1, 8_526.6, 1.7, 0.8),
    ] {
        assert_eq!(value(obs, b, out26), o26);
        assert_eq!(value(obs, b, "July'FY27"), f27);
        assert_eq!(value(obs, b, out25), o25);
        assert_eq!(value(obs, b, "July'FY26"), f26);
        assert_eq!(value(obs, b, "% Changes (July'26 Over June'26)"), c1);
        assert_eq!(value(obs, b, "% Changes (July'25 over June'25)"), c2);
    }
    // the % columns carry their own unit; the Total row is tagged
    assert!(obs.iter().filter(|o| o.period.starts_with("% Changes")).all(|o| o.unit == "%"));
    assert!(obs.iter().filter(|o| !o.period.starts_with("% Changes")).all(|o| o.unit == "Crore Taka"));
    assert!(obs.iter().all(|o| o.is_subtotal == (o.breakdown == "Total")));
}

#[test]
fn r16_a_later_issue_is_labelled_from_its_own_headings_never_from_the_recipe() {
    let pdf = std::fs::read("tests/fixtures/pdf/7.Jul26.pdf").expect("read");
    let boxes: Vec<_> = extract_pdf_text_boxes(&pdf)
        .expect("boxes")
        .into_iter()
        .map(|mut b| {
            b.text = b.text.replace("2026", "2027").replace("2025", "2026").replace("FY2 7", "FY2 8").replace("FY27", "FY28").replace("FY2 6", "FY2 7").replace("FY26", "FY27");
            b
        })
        .collect();
    let recipe = load_recipe(Path::new("assets/pdf_recipes/bangladesh_bank/bb_govt_domestic_borrowing.json")).expect("recipe");
    let res = run_recipe(&recipe, &boxes, "7.Jul27").expect("run");
    assert_eq!(value(&res.observations, "Banks", "FY28 Outstanding at the end of July 2027"), 695_597.6);
    assert_eq!(value(&res.observations, "Banks", "July'FY28"), 15_574.9);
    assert!(!res.observations.iter().any(|o| o.period.contains("2025")));
}

#[test]
fn r16_weekly_indicators_inflation_matches_pdftotext_and_the_other_blocks_are_not_imported() {
    // pdftotext -layout -f 2 -l 2 "tests/fixtures/pdf/22 november 2026.pdf" -
    let m = matched("tests/fixtures/pdf/22 november 2026.pdf");
    let ids: Vec<&str> = m.iter().map(|(id, _, _)| id.as_str()).collect();
    assert_eq!(ids, ["bb_weekly_inflation", "bb_weekly_inflation_year_ago"]);
    let now = &m[0].1;
    let ago = &m[1].1;
    assert_eq!((now.len(), ago.len()), (20, 20));
    assert_eq!(value(now, "Twelve month average basis", "January 2026"), 8.66);
    assert_eq!(value(now, "Twelve month average basis", "June 2026"), 8.68);
    assert_eq!(value(now, "Point to point basis", "May 2026"), 9.42);
    assert_eq!(value(now, "Point to point basis", "October 2026"), 8.27);
    assert_eq!(value(ago, "Twelve month average basis", "January 2025"), 10.34);
    assert_eq!(value(ago, "Point to point basis", "October 2025"), 8.17);
    assert!(now.iter().chain(ago).all(|o| o.unit == "%" && o.page == 2 && o.indicator == "Inflation rate, national"));
    // L/C, reserves, money and loan blocks are out of scope: nothing of them is imported
    assert!(!now.iter().chain(ago).any(|o| o.breakdown.contains("L/C") || o.breakdown.contains("Classified") || o.breakdown.contains("Corresponding")));
}

#[test]
fn r16_the_older_recipes_still_read_their_publications_through_the_scan() {
    let rem = matched("tests/fixtures/pdf/21Nov2026.pdf");
    assert_eq!(rem.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(), ["bb_provisional_remittances_banks"]);
    assert_eq!(value(&rem[0].1, "Agrani Bank PLC", "October 2026"), 209.27);
    let mei = matched("tests/fixtures/pdf/10.Oct2026.pdf");
    assert_eq!(mei.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(), ["bb_mei_money_credit"]);
    assert_eq!(mei[0].2, vec![5]);
}

#[test]
fn r16_the_interest_rate_report_is_refused_naming_every_recipe() {
    let scan = scan_pdf_publication(Path::new("tests/fixtures/pdf/08.wair_Aug2026.pdf"), &pack()).expect("scan");
    assert!(scan.matched().is_empty());
    assert_eq!(scan.pages, 14);
    let lines = scan.refusal_lines();
    assert_eq!(lines.len(), scan.trials.len());
    for t in &scan.trials {
        assert!(lines.iter().any(|l| l.contains(&t.recipe.id) && l.contains("not this publication")), "{} is named", t.recipe.id);
    }
    assert!(scan.tidy_df(&[]).is_err(), "nothing to import");
}

#[test]
fn r16_a_table_whose_heading_changed_is_reported_not_imported_and_a_broken_recipe_file_is_named() {
    let dir = std::env::temp_dir().join(format!("r16_recipes_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let mut r: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("assets/pdf_recipes/bangladesh_bank/bb_govt_domestic_borrowing.json").unwrap()).unwrap();
    r["required_header_tokens"] = serde_json::json!(["Sources", "Outstanding at month end"]);
    std::fs::write(dir.join("changed.json"), serde_json::to_string(&r).unwrap()).unwrap();
    let scan = scan_pdf_publication(Path::new("tests/fixtures/pdf/7.Jul26.pdf"), &[dir.clone()]).expect("scan");
    assert!(scan.matched().is_empty());
    match &scan.trials[0].outcome {
        RecipeOutcome::LayoutChanged(m) => assert!(m.contains("Layout changed") && m.contains("Outstanding at month end"), "{m}"),
        o => panic!("expected a layout change, got {o:?}"),
    }
    // the table is found but its start line is not: refused, not read from the top of the page
    r["required_header_tokens"] = serde_json::json!(["Sources"]);
    r["start_keywords"] = serde_json::json!(["Table 9:"]);
    std::fs::write(dir.join("changed.json"), serde_json::to_string(&r).unwrap()).unwrap();
    let scan = scan_pdf_publication(Path::new("tests/fixtures/pdf/7.Jul26.pdf"), &[dir.clone()]).expect("scan");
    assert!(matches!(&scan.trials[0].outcome, RecipeOutcome::LayoutChanged(m) if m.contains("\"Table 9:\"")));

    std::fs::write(dir.join("zz_broken.json"), "{ not json").unwrap();
    let err = scan_pdf_publication(Path::new("tests/fixtures/pdf/7.Jul26.pdf"), &[dir.clone()]).expect_err("a broken recipe stops the scan");
    assert!(format!("{err:#}").contains("zz_broken.json"), "{err:#}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn r16_the_page_preview_knows_the_page_size_and_where_the_table_sits() {
    let scan = scan_pdf_publication(Path::new("tests/fixtures/pdf/7.Jul26.pdf"), &pack()).expect("scan");
    let (w, h) = scan.page_size(4);
    assert!((w - 595.0).abs() < 2.0 && (h - 842.0).abs() < 2.0, "A4 portrait, got {w} x {h}");
    let (_, res) = scan.matched()[0];
    let reg = res.regions.iter().find(|r| r.page == 4).expect("a region on page 4");
    // the Banks row (y 543.9) to the Total row (y 493.4)
    assert!((reg.y_top - 543.9).abs() < 0.5 && (reg.y_bottom - 493.4).abs() < 0.5, "{reg:?}");
    let weekly = scan_pdf_publication(Path::new("tests/fixtures/pdf/22 november 2026.pdf"), &pack()).expect("scan");
    let (w, h) = weekly.page_size(2);
    assert!(w > h, "the weekly indicators are landscape: {w} x {h}");
}

/// Every bank row of a remittance issue: components add up to each Sub Total (to rounding), the
/// Sub Totals to the Grand Total, and no bank is lost (60 banks, the wrapped names joined).
fn check_remittance_issue(f: &str, periods: &[&str]) {
    let m = matched(f);
    assert_eq!(m.iter().map(|(id, _, _)| id.as_str()).collect::<Vec<_>>(), ["bb_provisional_remittances_banks"], "{f}");
    let obs = &m[0].1;
    let got: Vec<&str> = obs.iter().map(|o| o.period.as_str()).fold(Vec::new(), |mut v, p| {
        if !v.contains(&p) {
            v.push(p);
        }
        v
    });
    assert_eq!(got, periods, "{f}: the periods are the PDF's own headings");
    let banks: std::collections::BTreeSet<&str> = obs.iter().filter(|o| !o.is_subtotal).map(|o| o.breakdown.as_str()).collect();
    assert_eq!(banks.len(), 60, "{f}: {banks:?}");
    for name in ["Bangladesh Development Bank PLC", "Bangladesh Commerce Bank Ltd.", "Community Bank Bangladesh PLC", "First Security Islami Bank PLC", "Commercial Bank of Ceylon"] {
        assert!(banks.contains(name), "{f}: {name} (a name on two lines) is read whole");
    }
    for p in periods {
        let (mut acc, mut n, mut subs) = (0.0_f64, 0usize, Vec::new());
        let mut grand = None;
        for o in obs.iter().filter(|o| o.period == *p) {
            let v = o.value.expect("a number");
            if !o.is_subtotal {
                acc += v;
                n += 1;
            } else if o.breakdown == "Sub Total" {
                assert!((acc - v).abs() <= 0.005 * n as f64 + 1e-9, "{f} {p}: banks {acc:.2} vs Sub Total {v}");
                subs.push(v);
                acc = 0.0;
                n = 0;
            } else if o.breakdown == "Grand Total" {
                grand = Some(v);
            }
        }
        assert_eq!(subs.len(), 4, "{f} {p}");
        let g = grand.expect("Grand Total");
        assert!((subs.iter().sum::<f64>() - g).abs() <= 0.02, "{f} {p}: Sub Totals vs Grand Total {g}");
    }
}

#[test]
fn r16_the_remittance_report_reads_its_columns_from_the_headings_and_keeps_every_bank() {
    // 21st-of-the-month issue: 5 columns. Before R16's fix, Bangladesh Development Bank PLC (its name on two lines
    // around its numbers) was dropped without a word.
    check_remittance_issue(
        "tests/fixtures/pdf/21Nov2026.pdf",
        &["October 2026", "01-07 November 2026", "08-14 November 2026", "15-21 November 2026", "01-21 November 2026"],
    );
    // A month-end issue has 7 columns with other day ranges. The owner's file is not in the repository:
    // `R16_JUL_PDF=<path to 31Jul2026.pdf> cargo test --test r16_pdf_wizard remittance`.
    if let Ok(jul) = std::env::var("R16_JUL_PDF") {
        check_remittance_issue(
            &jul,
            &["June 2026", "01-04 July 2026", "05-11 July 2026", "12-18 July 2026", "19-25 July 2026", "26-31 July 2026", "01-31 July 2026"],
        );
        let m = matched(&jul);
        assert_eq!(value(&m[0].1, "Agrani Bank PLC", "01-04 July 2026"), 25.63);
        assert_eq!(value(&m[0].1, "Grand Total", "01-31 July 2026"), 2_858.68);
    }
}
