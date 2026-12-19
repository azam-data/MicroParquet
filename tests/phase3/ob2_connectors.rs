//! OB2 integration tests:
//! - Real `.xlsx` multi-sheet reading (sheet picker, header detection, merged-cell & text-number warnings)
//! - JSON & NDJSON nested object flattening
//! - HTML `<table>` extraction
//! - Clipboard TSV/CSV parsing
//! - Folder append with `_source_file` provenance
//! - Locale-neutral date format detection (refuses ambiguous dates)
//! - Built-in general-BI sample datasets + Auto-explore integration
//! - Pivotry edition wording check (zero banking jargon when `--no-default-features`)

use micro_parquet::connectors::{
    append_folder_tables, detect_date_format, list_xlsx_sheets, parse_clipboard_table,
    read_html_tables, read_json_file, read_ndjson_file, read_xlsx_sheet, DateFormatGuess,
    ImportWarning,
};
use micro_parquet::explore::{explore_table, ExploreTileKind};
use micro_parquet::samples::SampleDataset;
use rust_xlsxwriter::Workbook;

#[test]
fn ob2_xlsx_reads_sheets_detects_header_and_flags_merged_and_text_numbers() {
    let dir = std::env::temp_dir().join("mp_ob2_xlsx_test");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("sample.xlsx");

    let mut wb = Workbook::new();
    let ws1 = wb.add_worksheet();
    ws1.set_name("Summary").unwrap();
    // Banner row 1 (merged) above the actual header row 2
    ws1.merge_range(0, 0, 0, 2, "Quarterly Sales Report", &rust_xlsxwriter::Format::new()).unwrap();
    ws1.write_string(1, 0, "Region").unwrap();
    ws1.write_string(1, 1, "Revenue").unwrap();
    ws1.write_string(1, 2, "Code").unwrap();
    ws1.write_string(2, 0, "North").unwrap();
    ws1.write_number(2, 1, 1250.5).unwrap();
    ws1.write_string(2, 2, "1001").unwrap(); // number stored as text!
    ws1.write_string(3, 0, "South").unwrap();
    ws1.write_number(3, 1, 980.0).unwrap();
    ws1.write_string(3, 2, "1002").unwrap();

    let ws2 = wb.add_worksheet();
    ws2.set_name("Targets").unwrap();
    ws2.write_string(0, 0, "Region").unwrap();
    ws2.write_string(0, 1, "Target").unwrap();
    ws2.write_string(1, 0, "North").unwrap();
    ws2.write_number(1, 1, 1200.0).unwrap();
    wb.save(&path).unwrap();

    let sheets = list_xlsx_sheets(&path).expect("list sheets");
    assert_eq!(sheets.len(), 2);
    assert_eq!(sheets[0].name, "Summary");
    assert_eq!(sheets[1].name, "Targets");

    let tbl = read_xlsx_sheet(&path, Some("Summary")).expect("read Summary");
    assert_eq!(tbl.header_row_1based, 2, "should skip merged title banner and detect row 2 as header");
    assert_eq!(tbl.df.height(), 2);
    assert_eq!(tbl.df.width(), 3);
    assert!(
        tbl.warnings.iter().any(|w| matches!(w, ImportWarning::MergedCells { count: 1, .. })),
        "must warn about merged cells: {:?}",
        tbl.warnings
    );
    assert!(
        tbl.warnings.iter().any(|w| matches!(w, ImportWarning::NumbersStoredAsText { column, count: 2 } if column == "Code")),
        "must warn about numbers stored as text in Code: {:?}",
        tbl.warnings
    );

    let tbl2 = read_xlsx_sheet(&path, Some("Targets")).expect("read Targets");
    assert_eq!(tbl2.df.height(), 1);
}

#[test]
fn ob2_json_and_ndjson_flatten_nested_objects() {
    let dir = std::env::temp_dir().join("mp_ob2_json_test");
    let _ = std::fs::create_dir_all(&dir);

    let jp = dir.join("orders.json");
    std::fs::write(
        &jp,
        r#"[
            {"id": 1, "customer": {"region": "North", "tier": "Gold"}, "amount": 500.0},
            {"id": 2, "customer": {"region": "South", "tier": "Silver"}, "amount": 320.5}
        ]"#,
    )
    .unwrap();
    let jt = read_json_file(&jp).expect("read json");
    assert_eq!(jt.df.height(), 2);
    assert!(jt.df.column("customer_region").is_ok(), "nested key must flatten to customer_region");
    assert!(jt.df.column("customer_tier").is_ok());

    let np = dir.join("events.ndjson");
    std::fs::write(
        &np,
        "{\"event\":\"signup\",\"meta\":{\"plan\":\"Pro\"}}\n{\"event\":\"upgrade\",\"meta\":{\"plan\":\"Enterprise\"}}\n",
    )
    .unwrap();
    let nt = read_ndjson_file(&np).expect("read ndjson");
    assert_eq!(nt.df.height(), 2);
    assert!(nt.df.column("meta_plan").is_ok());
}

#[test]
fn ob2_html_tables_and_clipboard_paste_parse_cleanly() {
    let html = r#"
        <html><body>
        <table>
            <thead><tr><th>Quarter</th><th>Sales &amp; Services</th></tr></thead>
            <tbody>
                <tr><td>Q1</td><td>1,200</td></tr>
                <tr><td>Q2</td><td>1,450.5</td></tr>
            </tbody>
        </table>
        </body></html>
    "#;
    let tables = read_html_tables(html).expect("parse html");
    assert_eq!(tables.len(), 1);
    assert_eq!(tables[0].df.height(), 2);
    assert!(tables[0].df.column("Sales & Services").is_ok());

    let tsv = "Region\tUnits\tRevenue\nNorth\t10\t2500.5\nSouth\t8\t1900\n";
    let clip = parse_clipboard_table(tsv).expect("parse tsv clipboard");
    assert_eq!(clip.df.height(), 2);
    assert_eq!(clip.df.width(), 3);
}

#[test]
fn ob2_folder_append_combines_mixed_formats_with_source_provenance() {
    let dir = std::env::temp_dir().join("mp_ob2_folder_append");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    std::fs::write(dir.join("jan.csv"), "region,amount\nNorth,100.0\nSouth,200.0\n").unwrap();
    std::fs::write(
        dir.join("feb.json"),
        r#"[{"region":"East","amount":300.0},{"region":"West","amount":400.0}]"#,
    )
    .unwrap();

    let rep = append_folder_tables(&dir).expect("append folder");
    assert_eq!(rep.files_loaded.len(), 2);
    assert_eq!(rep.df.height(), 4);
    assert!(rep.df.column("_source_file").is_ok());
}

#[test]
fn ob2_locale_neutral_date_detection_refuses_ambiguous_dates() {
    assert_eq!(detect_date_format(&["2026-01-31", "2026-02-28"]), DateFormatGuess::IsoYmd);
    assert_eq!(detect_date_format(&["31/01/2026", "15/02/2026"]), DateFormatGuess::DmySlash);
    assert_eq!(detect_date_format(&["01/31/2026", "02/15/2026"]), DateFormatGuess::MdySlash);
    assert_eq!(detect_date_format(&["31-Oct-2026", "15-Nov-2026"]), DateFormatGuess::DmyDashMonth);
    assert_eq!(
        detect_date_format(&["01/02/2026", "03/04/2026", "05/06/2026"]),
        DateFormatGuess::Ambiguous,
        "dates where both components <= 12 must be reported as Ambiguous, never guessed"
    );
}

#[test]
fn ob2_sample_datasets_build_and_explore_cleanly() {
    assert_eq!(SampleDataset::ALL.len(), 3);
    for ds in SampleDataset::ALL {
        let df = ds.build();
        assert!(df.height() >= 8, "{} should have >= 8 rows", ds.label());
        let plan = explore_table(&df, ds.label());
        assert!((6..=12).contains(&plan.tiles.len()), "{} explore tiles: {}", ds.label(), plan.tiles.len());
        assert!(
            plan.tiles.iter().all(|t| !matches!(t.kind, ExploreTileKind::Notice { .. })),
            "{} should have zero Notice tiles",
            ds.label()
        );
    }
}

#[cfg(not(feature = "banking"))]
#[test]
fn ob2_pivotry_has_no_banking_wording_in_hints_or_palette() {
    use micro_parquet::workspace::{empty_hint, HintState, View};
    for c in micro_parquet::commands::COMMANDS {
        let (phrase, desc) = (c.title, "");
        let lower = format!("{phrase} {desc}").to_ascii_lowercase();
        for forbidden in ["nim", "liquidity", "core banking"] {
            assert!(!lower.contains(forbidden), "Pivotry search entry leaked '{forbidden}': {phrase} -> {desc}");
        }
    }
    let hint = empty_hint(View::Data, HintState { data_tabs: 0, report_tabs: 0, project: false, dashboard: false, links: 0 }).unwrap();
    for c in &hint.cards {
        assert!(!c.body.to_ascii_lowercase().contains("core banking"), "Pivotry start card leaked core banking");
    }
}

#[test]
fn ob2_xlsx_converts_excel_date_serials_and_refuses_error_cells_loudly() {
    use micro_parquet::connectors::{excel_serial_to_iso_date, read_xlsx_sheet};
    use std::io::Write;

    assert_eq!(excel_serial_to_iso_date(46000.0).as_deref(), Some("2025-12-09"));

    let dir = std::env::temp_dir().join("ob2_excel_dates_errors");
    let _ = std::fs::create_dir_all(&dir);

    // 1. Workbook with styled date serial cell (s="1" -> numFmtId="14")
    let date_xlsx = dir.join("dates.xlsx");
    {
        let f = std::fs::File::create(&date_xlsx).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("xl/workbook.xml", opts).unwrap();
        z.write_all(br#"<workbook><sheets><sheet name="Dates" sheetId="1" r:id="rId1"/></sheets></workbook>"#).unwrap();
        z.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        z.write_all(br#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#).unwrap();
        z.start_file("xl/styles.xml", opts).unwrap();
        z.write_all(br#"<styleSheet><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#).unwrap();
        z.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        z.write_all(br#"<worksheet><sheetData>
            <row r="1"><c r="A1" t="inlineStr"><is><t>Date</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c></row>
            <row r="2"><c r="A2" s="1"><v>46000</v></c><c r="B2"><v>125.5</v></c></row>
        </sheetData></worksheet>"#).unwrap();
        z.finish().unwrap();
    }
    let tbl = read_xlsx_sheet(&date_xlsx, Some("Dates")).expect("read date xlsx");
    let dval = tbl.df.column("Date").unwrap().get(0).unwrap().to_string();
    assert!(dval.contains("2025-12-09"), "expected ISO date 2025-12-09, got {dval}");

    // 2. Workbook with an Excel #DIV/0! error cell must fail loudly
    let err_xlsx = dir.join("error_cell.xlsx");
    {
        let f = std::fs::File::create(&err_xlsx).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("xl/workbook.xml", opts).unwrap();
        z.write_all(br#"<workbook><sheets><sheet name="Bad" sheetId="1" r:id="rId1"/></sheets></workbook>"#).unwrap();
        z.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        z.write_all(br#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#).unwrap();
        z.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        z.write_all(br#"<worksheet><sheetData>
            <row r="1"><c r="A1" t="inlineStr"><is><t>Ratio</t></is></c></row>
            <row r="2"><c r="A2" t="e"><v>#DIV/0!</v></c></row>
        </sheetData></worksheet>"#).unwrap();
        z.finish().unwrap();
    }
    let err = read_xlsx_sheet(&err_xlsx, Some("Bad"))
        .expect_err("Excel error cell must be refused loudly");
    let msg = err.to_string();
    assert!(msg.contains("A2") && msg.contains("#DIV/0!"), "unexpected error: {msg}");
}

#[test]
fn group_e_excel_red_currency_datetime_time_and_1904_system() {
    use micro_parquet::connectors::{excel_serial_to_iso_date_1904, read_xlsx_sheet};
    use std::io::Write;

    let dir = std::env::temp_dir().join("group_e_excel_styles_test");
    let _ = std::fs::create_dir_all(&dir);

    // 1. Workbook with:
    //    - s="1": custom currency `#,##0.00;[Red]-#,##0.00` (contains 'd' in [Red]!) -> MUST stay numeric
    //    - s="2": custom accounting `#,##0_);[Red](#,##0)` (contains 'd' in [Red]!) -> MUST stay numeric
    //    - s="3": built-in date (numFmtId="14") -> YYYY-MM-DD
    //    - s="4": built-in datetime (numFmtId="22") -> YYYY-MM-DD HH:MM:SS
    //    - s="5": built-in time (numFmtId="19") -> HH:MM:SS
    //    - s="6": custom datetime `yyyy-mm-dd hh:mm:ss` -> YYYY-MM-DD HH:MM:SS
    let wb1 = dir.join("red_currency_and_temporal.xlsx");
    {
        let f = std::fs::File::create(&wb1).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("xl/workbook.xml", opts).unwrap();
        z.write_all(br#"<workbook><sheets><sheet name="Ledger" sheetId="1" r:id="rId1"/></sheets></workbook>"#).unwrap();
        z.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        z.write_all(br#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#).unwrap();
        z.start_file("xl/styles.xml", opts).unwrap();
        z.write_all(br##"<styleSheet>
            <numFmts count="3">
                <numFmt numFmtId="164" formatCode="#,##0.00;[Red]-#,##0.00"/>
                <numFmt numFmtId="165" formatCode="#,##0_);[Red](#,##0)"/>
                <numFmt numFmtId="166" formatCode="yyyy-mm-dd hh:mm:ss"/>
            </numFmts>
            <cellXfs count="7">
                <xf numFmtId="0"/>
                <xf numFmtId="164"/>
                <xf numFmtId="165"/>
                <xf numFmtId="14"/>
                <xf numFmtId="22"/>
                <xf numFmtId="19"/>
                <xf numFmtId="166"/>
            </cellXfs>
        </styleSheet>"##).unwrap();
        z.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        z.write_all(br#"<worksheet><sheetData>
            <row r="1">
                <c r="A1" t="inlineStr"><is><t>Amount</t></is></c>
                <c r="B1" t="inlineStr"><is><t>AcctAmt</t></is></c>
                <c r="C1" t="inlineStr"><is><t>DateOnly</t></is></c>
                <c r="D1" t="inlineStr"><is><t>DateTimeBuiltin</t></is></c>
                <c r="E1" t="inlineStr"><is><t>TimeOnly</t></is></c>
                <c r="F1" t="inlineStr"><is><t>DateTimeCustom</t></is></c>
            </row>
            <row r="2">
                <c r="A2" s="1"><v>45123.75</v></c>
                <c r="B2" s="2"><v>-42000</v></c>
                <c r="C2" s="3"><v>46000</v></c>
                <c r="D2" s="4"><v>46000.625</v></c>
                <c r="E2" s="5"><v>0.375</v></c>
                <c r="F2" s="6"><v>46000.5</v></c>
            </row>
        </sheetData></worksheet>"#).unwrap();
        z.finish().unwrap();
    }

    let tbl = read_xlsx_sheet(&wb1, Some("Ledger")).expect("read wb1");
    let amt_col = tbl.df.column("Amount").unwrap();
    assert!(amt_col.dtype().is_numeric(), "[Red] currency column must be numeric, got {:?}", amt_col.dtype());
    assert!((amt_col.f64().unwrap().get(0).unwrap() - 45123.75).abs() < 1e-6);

    let acct_col = tbl.df.column("AcctAmt").unwrap();
    assert!(acct_col.dtype().is_numeric(), "[Red] accounting column must be numeric, got {:?}", acct_col.dtype());
    assert!((acct_col.f64().unwrap().get(0).unwrap() + 42000.0).abs() < 1e-6);

    assert_eq!(tbl.df.column("DateOnly").unwrap().str().unwrap().get(0), Some("2025-12-09"));
    assert_eq!(tbl.df.column("DateTimeBuiltin").unwrap().str().unwrap().get(0), Some("2025-12-09 15:00:00"));
    assert_eq!(tbl.df.column("TimeOnly").unwrap().str().unwrap().get(0), Some("09:00:00"));
    assert_eq!(tbl.df.column("DateTimeCustom").unwrap().str().unwrap().get(0), Some("2025-12-09 12:00:00"));

    // 2. 1904 date system workbook (<workbookPr date1904="1"/>): serial 0 = 1904-01-01, serial 44538 = 2025-12-09
    assert_eq!(excel_serial_to_iso_date_1904(0.0).as_deref(), Some("1904-01-01"));
    let wb_1904 = dir.join("mac_1904.xlsx");
    {
        let f = std::fs::File::create(&wb_1904).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("xl/workbook.xml", opts).unwrap();
        z.write_all(br#"<workbook><workbookPr date1904="1"/><sheets><sheet name="MacDates" sheetId="1" r:id="rId1"/></sheets></workbook>"#).unwrap();
        z.start_file("xl/_rels/workbook.xml.rels", opts).unwrap();
        z.write_all(br#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#).unwrap();
        z.start_file("xl/styles.xml", opts).unwrap();
        z.write_all(br#"<styleSheet><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#).unwrap();
        z.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
        z.write_all(br#"<worksheet><sheetData>
            <row r="1"><c r="A1" t="inlineStr"><is><t>Dt</t></is></c></row>
            <row r="2"><c r="A2" s="1"><v>44538</v></c></row>
        </sheetData></worksheet>"#).unwrap();
        z.finish().unwrap();
    }
    let tbl1904 = read_xlsx_sheet(&wb_1904, Some("MacDates")).expect("read 1904 workbook");
    assert_eq!(
        tbl1904.df.column("Dt").unwrap().str().unwrap().get(0),
        Some("2025-12-09"),
        "1904 date system serial 44538 must resolve to 2025-12-09"
    );
}

