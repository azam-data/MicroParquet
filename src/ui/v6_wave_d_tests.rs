//! The 11 charts of Wave D in "More charts and maps": each fills its own columns, says its numbers on hover, and its pickers hold what
//! the form needs. `WAVE_D_WRITE_SHOTS=1` writes pictures to `target/wave-d-shots/<edition>/`.

use super::v6_t4_tests::{rig, shot};
use super::v6_v1_tests::pump;
use crate::ui::charts_abc::ExtendedChartKind;
use crate::ui::render_tests_p4::Rig;
use micro_parquet::charts::extended::{Drawing, ExtendedData};
use micro_parquet::charts::wave_d::FormD;
use micro_parquet::shell6::Panel6;
use polars::prelude::*;

const FROM: [&str; 8] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur", "Mymensingh"];

/// Deposits of eight districts in two wings at 18 month-ends.
fn table() -> DataFrame {
    let first = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("date");
    let (mut from, mut to, mut wing, mut product, mut date) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut balance, mut rate, mut net) = (vec![], vec![], vec![]);
    for k in 0..18_i32 {
        let next = chrono::NaiveDate::from_ymd_opt(2025 + (k + 1) / 12, (k + 1) as u32 % 12 + 1, 1).expect("date");
        for (i, place) in FROM.into_iter().enumerate() {
            for (j, p) in ["Savings", "Term", "Current"].into_iter().enumerate() {
                let wave = ((k as usize * (i + 3) + j * 4) % 11) as f64;
                from.push(place);
                to.push(if i == 0 { FROM[1 + j * 2] } else { FROM[(i * j) % 3 * i % 8] });
                wing.push(if (i + j) % 2 == 0 { "Conventional" } else { "Islamic" });
                product.push(p);
                date.push((next - first).num_days() as i32 - 1);
                balance.push((90.0 / (i as f64 + 1.5) + 8.0 * j as f64 + wave + k as f64 * 0.6) * 1e7);
                rate.push(3.5 + 0.55 * i as f64 + 1.5 * j as f64 + wave / 9.0);
                net.push(((k as f64 * 0.7 + i as f64 * 0.2).sin() * 8.0 + 1.0) * 1e7);
            }
        }
    }
    let date = Series::new("Report Date".into(), date).cast(&DataType::Date).expect("dates");
    df!("District" => from, "Paid To" => to, "Wing" => wing, "Product" => product, "Report Date" => date, "Balance" => balance, "Interest Rate" => rate, "Net Flow" => net).expect("table")
}

pub(super) fn open(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, Panel6::Visuals, dark);
    r.app.open_in_memory_df("District deposits", table()).expect("open");
    pump(&mut r, "the table", &|r| r.app.status_message == "Opened 432 rows.");
    r.app.activate_panel6(Panel6::Visuals);
    r.app.shell6.charts_abc.open = true;
    r
}

pub(super) fn show(r: &mut Rig, kind: ExtendedChartKind) -> Result<ExtendedData, String> {
    r.app.shell6.charts_abc.selected = kind;
    let picks = &mut r.app.shell6.charts_abc.picks;
    *picks = Default::default();
    let set = |c: &mut String, v: &str| *c = v.to_string();
    match kind {
        ExtendedChartKind::Spine => set(&mut picks.level2_col, "Wing"),
        ExtendedChartKind::Marimekko => set(&mut picks.level2_col, "Product"),
        ExtendedChartKind::FlowMap => set(&mut picks.level2_col, "Paid To"),
        ExtendedChartKind::SurplusDeficit => set(&mut picks.val_col, "Net Flow"),
        ExtendedChartKind::DotStrip | ExtendedChartKind::Beeswarm => set(&mut picks.val_col, "Interest Rate"),
        _ => {}
    }
    r.draw(2);
    pump(r, "the form", &|r| !r.app.shell6.charts_abc.loading && r.app.shell6.charts_abc.data.as_ref().is_some_and(|d| d.as_ref().map_or(true, |d| d.chart.kind == kind.label())));
    r.draw(2);
    r.app.shell6.charts_abc.data.clone().expect("worked out")
}

#[test]
fn wave_d_every_form_opens_in_the_studio_and_the_dashboard_can_hold_it() {
    let mut r = open("wave_d_forms", false);
    for kind in ExtendedChartKind::WAVE_D {
        let e = show(&mut r, kind).unwrap_or_else(|m| panic!("{}: {m}", kind.label()));
        assert!(matches!(&e.own, Some(Drawing::D(_))), "{}", kind.label());
        assert!(micro_parquet::charts::extended::DASHBOARD_FORMS.contains(&kind.label()), "{}", kind.label());
    }
    // the fan follows its "Months ahead"
    show(&mut r, ExtendedChartKind::FanChart).expect("a fan");
    r.app.shell6.charts_abc.picks.months_ahead = Some(12);
    r.draw(2);
    pump(&mut r, "twelve months", &|r| matches!(&r.app.shell6.charts_abc.data, Some(Ok(e)) if matches!(&e.own, Some(Drawing::D(d)) if matches!(&d.form, FormD::Fan { point, .. } if point.len() == 12))));
}

#[test]
fn wave_d_write_the_pictures() {
    if std::env::var("WAVE_D_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("WAVE_D_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/wave-d-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut r = open("wave_d_shots", dark);
        for kind in ExtendedChartKind::WAVE_D {
            show(&mut r, kind).unwrap_or_else(|m| panic!("{}: {m}", kind.label()));
            shot(&mut r, py, &out.join(format!("{}-{mode}.png", kind.label().to_lowercase().replace(' ', "-"))), dark);
        }
    }
}
