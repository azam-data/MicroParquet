//! v6 P3: a Python chart as a chart. The script's picture is the chart (screen, dashboard, report, PDF, PowerPoint); the numbers
//! behind it are the chart's categories, series and values, so the table, Excel and copy show them. Python is run only through
//! `crate::python`; where it can't run the last saved picture is shown with `python::UNAVAILABLE_NOTE`.

use super::data::ChartData;
use super::layout::{ChartLayout, Prim};
use super::spec::ChartSpec;
use crate::dashboard::ImageSpec;
use crate::python::{run_chart, ChartError, UNAVAILABLE_NOTE};
use anyhow::{bail, Context, Result};
use egui::{pos2, Rect};
use polars::prelude::*;

/// The name a Python chart's picture is kept under.
pub const PICTURE_NAME: &str = "Python chart";

/// Runs the chart's script on the rows `lf` reads (after the page's and the chart's filters) and makes its chart data.
pub fn compute(lf: LazyFrame, spec: &ChartSpec) -> Result<ChartData> {
    let Some(py) = &spec.python else { bail!("This chart has no Python script.") };
    // the chart's own filters and a dashboard's page filters (they are put on the chart's settings) leave the rows the script sees
    spec.check_filters()?;
    let conditions = spec.row_conditions();
    let lf = if conditions.is_empty() { lf } else { crate::engine::filter_by_conditions(lf, &conditions).context("The filters could not be applied to the Python chart's rows")? };
    let df = lf.collect().context("The rows of the Python chart could not be made")?;
    match run_chart(&df, &py.script, &py.tables, &|| false) {
        Ok(run) => {
            let picture = image_of(&run.picture);
            let mut data = from_numbers(spec, &run.numbers, df.height() as u64)?;
            if let Some(p) = data.spec.python.as_mut() {
                p.last = Some(picture.clone());
            }
            data.picture = Some(picture);
            Ok(data)
        }
        Err(ChartError::Unavailable(m)) => match &py.last {
            Some(last) => Ok(ChartData { spec: spec.clone(), picture: Some(last.clone()), notes: vec![UNAVAILABLE_NOTE.to_string()], ..ChartData::default() }),
            None => bail!("{m}"),
        },
        Err(ChartError::Stopped(e)) => bail!("{}", e.message),
    }
}

/// A picture the script drew, as a chart keeps it (inside the project, as PNG text).
pub fn image_of(p: &crate::python::Picture) -> ImageSpec {
    ImageSpec { name: PICTURE_NAME.to_string(), png_b64: crate::templates::base64_encode(&p.png), w: p.w, h: p.h, file: String::new() }
}

/// The chart data of a picture's numbers (`python::chart::numbers_grid`).
pub fn from_numbers(spec: &ChartSpec, numbers: &DataFrame, total_rows: u64) -> Result<ChartData> {
    let (categories, series, values) = crate::python::chart::numbers_grid(numbers).context("The chart's numbers could not be read")?;
    let rows = values.iter().map(|r| r.iter().map(|v| v.is_some() as u64).collect()).collect();
    Ok(ChartData {
        spec: spec.clone(),
        kept_categories: categories.clone(),
        kept_series: series.clone(),
        distinct_categories: categories.len(),
        categories,
        series,
        values,
        rows,
        total_rows,
        measure_names: vec!["Value".to_string()],
        ..ChartData::default()
    })
}

/// The numbers behind a Python chart as a table: Category, then one column per series (what the chart tab shows and exports).
pub fn numbers_table(data: &ChartData) -> Result<DataFrame> {
    let mut cols: Vec<Series> = vec![Series::new("Category".into(), data.categories.clone())];
    for (i, name) in data.series.iter().enumerate() {
        let shown = if name.is_empty() || name == "Category" { format!("Series {}", i + 1) } else { name.clone() };
        let vals: Vec<Option<f64>> = data.values.get(i).cloned().unwrap_or_default();
        cols.push(Series::new(shown.into(), vals));
    }
    DataFrame::new(cols).context("The Python chart's numbers could not be made into a table")
}

/// Puts the picture in `body` (the room under the title), as large as fits without changing its shape, centred.
pub fn place(mut out: ChartLayout, pic: &ImageSpec, body: Rect) -> ChartLayout {
    if pic.w == 0 || pic.h == 0 || body.width() <= 1.0 || body.height() <= 1.0 {
        out.message = Some("The Python chart's picture is empty. Run the script again.".to_string());
        return out;
    }
    let s = (body.width() / pic.w as f32).min(body.height() / pic.h as f32);
    let size = egui::vec2(pic.w as f32 * s, pic.h as f32 * s);
    let rect = Rect::from_center_size(pos2(body.center().x, body.center().y), size);
    out.prims.push(Prim::Image { rect, pic: Box::new(pic.clone()) });
    out
}
