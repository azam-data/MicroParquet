//! R15: the studio holds the numbers (not the table) and exports a form to Excel only when the dashboard can draw it.

use crate::ui::charts_abc::{ChartsAbcUi, ExtendedChartKind};
use polars::prelude::*;

fn frame() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Region".into(), vec!["Dhaka", "Chattogram", "Sylhet", "Dhaka"]),
        Series::new("Revenue".into(), vec![640.0_f64, 430.0, 210.0, 60.0]),
        Series::new("MarginF32".into(), vec![14.0_f64, 11.0, 9.0, 1.0]),
    ])
    .unwrap()
}

/// The numbers the studio's job works out for `state` over `df`.
pub(super) fn numbers_for(state: &ChartsAbcUi, df: &DataFrame) -> Result<micro_parquet::charts::extended::ExtendedData, String> {
    use micro_parquet::charts::extended::{compute_extended, resolve};
    let cols: Vec<(String, DataType)> = df.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
    let chart = resolve(&state.to_saved_chart("c".into()), &cols, &Default::default(), None)?;
    compute_extended(df.clone().lazy(), &chart).map_err(|e| format!("{e:#}"))
}

#[test]
fn r15_the_studio_exports_the_numbers_on_screen_and_refuses_a_form_it_cannot_draw() {
    let mut s = ChartsAbcUi { selected: ExtendedChartKind::Combo, ..Default::default() };
    let pairs = numbers_for(&s, &frame());
    let e = s.exportable(Some(&pairs)).unwrap();
    // the columns the numbers were read from are named, and Dhaka is added up over its two rows
    assert_eq!((e.chart.cat_col.as_str(), e.chart.val_col.as_str(), e.chart.val2_col.as_str()), ("Region", "Revenue", "MarginF32"));
    assert_eq!(e.pairs.cats.iter().zip(&e.pairs.v1).find(|(c, _)| *c == "Dhaka").map(|(_, v)| *v), Some(700.0));
    assert_eq!(e.rows, 4);
    // nothing yet / a failure is said, not guessed
    assert!(s.exportable(None).unwrap_err().contains("still loading"));
    assert!(s.exportable(Some(&Err("Pick a numeric column for Value".into()))).unwrap_err().contains("numeric"));
    // a gauge asks for its target; the map stays out of Excel
    s.selected = ExtendedChartKind::Gauge;
    assert!(s.exportable(Some(&numbers_for(&s, &frame()))).unwrap_err().contains("needs a target"));
    s.picks.target = Some(1500.0);
    assert!(s.exportable(Some(&numbers_for(&s, &frame()))).is_ok());
    s.selected = ExtendedChartKind::ChoroplethMap;
    assert!(s.exportable(Some(&pairs)).unwrap_err().contains("map pack"));
}
