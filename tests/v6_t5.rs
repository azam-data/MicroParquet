//! v6 T5: the dashboard's JSON blueprint (export, read, match, apply) and the "Copy rich table" text.

use micro_parquet::blueprint::{self as bp, Match, SlotKind, TabName, Targets};
use micro_parquet::dashboard::*;
use micro_parquet::kpi::{KpiSource, KpiSpec};
use micro_parquet::models::{NumberDisplayFormat, PivotValue};
use micro_parquet::rich_table;
use polars::prelude::*;

fn value_card(id: &str, tab: &str, column: &str) -> DashItem {
    let value = PivotValue { field: column.into(), agg: Default::default(), weight_col: None, time: None, look: Default::default() };
    DashItem { id: id.into(), kind: DashItemKind::Kpi(KpiSpec { source: KpiSource::Value { tab: tab.into(), value }, ..Default::default() }), ..Default::default() }
}

fn dash() -> Dashboard {
    let mut page = DashPage { id: "p1".into(), title: "Liquidity".into(), layout: PageLayout::Columns, ..Default::default() };
    page.items.push(value_card("i1", "t1", "Balance"));
    page.items.push(value_card("i2", "t1", "Rate_Pct"));
    page.items.push(DashItem { id: "i3".into(), kind: DashItemKind::Pivot("t2".into()), ..Default::default() });
    Dashboard { id: "d1".into(), title: "ALCO".into(), pages: vec![page], templates: vec![TemplateData::default()], ..Default::default() }
}

fn tabs() -> Vec<TabName> {
    [("t1", "Deposits"), ("t2", "By branch"), ("t9", "Unused")].map(|(k, t)| TabName { key: k.into(), title: t.into() }).to_vec()
}

fn targets() -> Targets {
    Targets { tables: vec![("t4".into(), "deposits".into(), vec!["Balance".into(), "rate pct".into(), "Branch".into()])], tabs: vec![], measures: vec![] }
}

#[test]
fn t5_a_blueprint_holds_no_pictures_and_names_only_the_tabs_it_uses() {
    let text = bp::to_json(&dash(), &tabs()).expect("json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(v["kind"], bp::KIND);
    assert!(v["dashboard"].get("templates").is_none());
    assert_eq!(v["tables"].as_array().map(Vec::len), Some(2));
    assert!(bp::export(&Dashboard::default(), &tabs(), &std::env::temp_dir().join("t5.json")).is_err());
}

#[test]
fn t5_slots_match_by_name_and_a_card_without_a_match_is_left_out() {
    let b = bp::parse(&bp::to_json(&dash(), &tabs()).expect("json")).expect("parse");
    let t = targets();
    let m = bp::auto_match(&b, &t);
    let slot = |kind, name: &str| b.slots().into_iter().find(|s| s.kind == kind && s.name == name).expect("slot");
    assert_eq!(bp::match_of(&b, &slot(SlotKind::Table, "t1"), &t, &m), Some(("t4".into(), Match::Close)));
    assert_eq!(bp::match_of(&b, &slot(SlotKind::Field, "Balance"), &t, &m), Some(("Balance".into(), Match::Same)));
    assert_eq!(bp::match_of(&b, &slot(SlotKind::Field, "Rate_Pct"), &t, &m), Some(("rate pct".into(), Match::Close)));
    assert_eq!(m.get(&slot(SlotKind::Tab, "t2")), None, "there is no pivot here");
    let mut n = 0;
    let a = bp::apply(&b, &m, &mut |p| {
        n += 1;
        format!("{p}{n}")
    })
    .expect("apply");
    assert_eq!((a.cards, a.left_out), (2, 1));
    let DashItemKind::Kpi(k) = &a.pages[0].items[1].kind else { panic!("a KPI card") };
    assert!(matches!(&k.source, KpiSource::Value { tab, value } if tab == "t4" && value.field == "rate pct"));
    // nothing matched: nothing is added
    assert!(bp::apply(&b, &Default::default(), &mut |p| p.to_string()).is_err());
}

#[test]
fn t5_anything_else_is_refused_in_plain_words() {
    for (text, say) in [("PK\u{3}\u{4}", "Power BI"), ("hello", "not JSON"), ("{}", "not a dashboard blueprint"), ("{\"kind\":\"pivotry-dashboard-blueprint\",\"version\":1}", "another version")] {
        let e = format!("{:#}", bp::parse(text).expect_err(text));
        assert!(e.contains(say), "{text}: {e}");
    }
}

#[test]
fn t5_the_rich_table_escapes_text_and_keeps_the_grids_formats() {
    let df = df!("Branch" => ["A <1> & \"b\"", "Grand total"], "Rows" => [1200i64, 2400]).expect("df");
    let t = rich_table::of_flat(&df, 1, &Default::default(), NumberDisplayFormat::BdtMillion, 2).expect("table");
    assert_eq!(t.rows[0].cells, vec!["A <1> & \"b\"".to_string(), "1,200".into()]);
    assert!(t.rows[1].bold);
    assert!(t.html().contains("A &lt;1&gt; &amp; &quot;b&quot;"));
    assert_eq!(t.tsv(), "Branch\tRows\nA <1> & \"b\"\t1,200\nGrand total\t2,400\n");
}
