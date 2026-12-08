//! R11 in the app: a formula measure over a linked table, worked out from the Measures panel ("How is this worked out?") with the
//! project's link, whichever tab is open (the owner's build-69 check: the lookup tab was the open one).

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::shell6::MeasuresAction;
use micro_parquet::measures::{MeasureKind, MeasureMeta};
use micro_parquet::model::{KeyPair, Link, LinkStatus, SavedFormulaMeasure};
use micro_parquet::shell6::Panel6;
use polars::prelude::{DataFrame, NamedFrom, Series};

/// 700 accounts over branch codes 1..7 (numbers, as a CSV reads them); 7 is not in the master.
fn accounts() -> DataFrame {
    let n = 700usize;
    DataFrame::new(vec![
        Series::new("Brancd".into(), (0..n).map(|i| (i % 7 + 1) as i64).collect::<Vec<_>>()).into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 37) % 1000) as f64 + 0.5).collect::<Vec<f64>>()).into(),
    ])
    .expect("accounts")
}

fn master() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Brancd".into(), vec![1i64, 2, 3, 4, 5, 6]).into(),
        Series::new("Region".into(), vec!["Dhaka", "Dhaka", "Khulna", "Sylhet", "Khulna", "Dhaka"]).into(),
    ])
    .expect("master")
}

fn pump(rig: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..600 {
        rig.input.time = Some(rig.input.time.unwrap_or(0.0) + 1.0);
        rig.draw(1);
        if done(rig) && !rig.app.jobs.any_busy() {
            rig.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{}: '{what}' timed out (status: {})", rig.what, rig.app.status_message);
}

fn linked_rig(name: &str) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let root = app.paths.root_dir.clone();
    crate::ui::tests::open_tab(&mut app, crate::ui::tests::parquet_source(&root, "accounts", accounts()), vec![]);
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    let src = crate::ui::tests::parquet_source(&root, "master", master());
    rig.app.create_tab_from_source("Branch master".into(), src, Vec::new(), std::collections::HashMap::new());
    pump(&mut rig, "the master opens", &|r| r.app.tabs.len() == 2);
    rig.app.project.active = true;
    let ids: Vec<u64> = rig.app.tabs.iter().map(|t| t.id).collect();
    for (i, id) in ids.iter().enumerate() {
        rig.app.project.keys.insert(*id, format!("t{}", i + 1));
    }
    rig.app.project.model.links = vec![Link { data_tab: "t1".into(), lookup_tab: "t2".into(), keys: vec![KeyPair { data: "Brancd".into(), lookup: "Brancd".into() }], unmatched_value: None }];
    pump(&mut rig, "the key check", &|r| !matches!(r.app.model_status_of(&r.app.project.model.links[0]), LinkStatus::Checking));
    rig.app.project.model.formula_measures = vec![SavedFormulaMeasure {
        name: "Dhaka balance".into(),
        formula: "CALCULATE(SUM(BALANCE), 'Branch master'[Region] = 'Dhaka')".into(),
        meta: MeasureMeta { kind: MeasureKind::Stock, ..Default::default() },
    }];
    rig.app.activate_panel6(Panel6::Measures);
    rig.draw(2);
    rig
}

fn dhaka() -> f64 {
    let df = accounts();
    let b = df.column("Brancd").unwrap().i64().unwrap().clone();
    let v = df.column("Balance").unwrap().f64().unwrap().clone();
    (0..df.height()).filter(|i| matches!(b.get(*i), Some(1 | 2 | 6))).map(|i| v.get(i).unwrap()).sum()
}

fn explain(rig: &mut Rig) -> Result<micro_parquet::formula_measures::Explanation, String> {
    rig.app.shell6.explain_for = "Dhaka balance".into();
    rig.app.shell6.measure_explain = None;
    rig.app.apply_measures_action(MeasuresAction::Explain("Dhaka balance".into()))?;
    crate::ui::tests::settle(&mut rig.app);
    rig.app.shell6.measure_explain.clone().unwrap_or_else(|| Err("no answer".into()))
}

/// The owner's check 1 of build 69: the measure reads the lookup's Region, typed as BALANCE, while either tab is open.
#[test]
fn r11_a_measure_over_a_linked_table_works_from_either_open_tab() {
    let mut rig = linked_rig("r11_either_tab");
    for active in [0usize, 1] {
        rig.app.active_tab = active;
        rig.draw(2);
        let x = explain(&mut rig).unwrap_or_else(|e| panic!("open tab {active}: {e}"));
        let v = x.value.as_number().expect("a number");
        assert!((v - dhaka()).abs() < 1e-6, "open tab {active}: {v} vs {}", dhaka());
        if active == 1 {
            assert!(x.notes.iter().any(|n| n.starts_with("Worked out on '") && n.contains("the open table 'Branch master' is not linked")), "says which table it used: {:?}", x.notes);
        }
    }
}

/// "Send to ▸ Dashboard KPI card" with the lookup tab open puts the card on the linked data tab, and the card's number is the
/// measure's.
#[test]
fn r11_send_to_kpi_from_the_lookup_tab_uses_the_linked_table() {
    let mut rig = linked_rig("r11_send_kpi");
    rig.app.active_tab = 1;
    rig.draw(2);
    let msg = rig.app.apply_measures_action(MeasuresAction::SendToKpi("Dhaka balance".into())).expect("sent");
    assert!(msg.contains("KPI card"), "{msg}");
    let dash = rig.app.project.dashboard.clone().expect("a dashboard");
    let card = dash.pages[0].items.iter().find_map(|i| if let micro_parquet::dashboard::DashItemKind::Kpi(k) = &i.kind { Some(k.clone()) } else { None }).expect("a card");
    match &card.source {
        micro_parquet::kpi::KpiSource::Value { tab, value } => {
            assert_eq!(tab, "t1", "the data tab, not the lookup");
            assert_eq!(value.agg, micro_parquet::models::PivotAgg::Formula);
        }
        other => panic!("{other:?}"),
    }
}
