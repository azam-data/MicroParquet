//! v6 P3: Python charts. `pivotry.show(fig)` hands back a picture at twice the figure's size and the numbers behind it; the chart
//! is that picture on screen, in PDF and in PowerPoint; the page's filters leave the rows the script sees; where Python can't run the
//! last saved picture is shown with "Python not available, showing the last result"; the step text never carries the picture.
//!
//! The parts that run Python need a `python3` with Polars and matplotlib on this machine (made into a pack for the test, Unix only);
//! without one they say so and pass, as the rule "the suite passes with Python absent" asks.

use micro_parquet::charts::layout::{layout_chart, ApproxMeasure, LayoutOpts, Prim};
use micro_parquet::charts::spec::{ChartSpec, PythonChart};
use micro_parquet::dashboard::ImageSpec;
use micro_parquet::python::chart::{calls_show, numbers_grid};
use micro_parquet::python::UNAVAILABLE_NOTE;
use polars::prelude::*;
use std::path::PathBuf;

/// The tests share the process's data folder override: one at a time.
static DATA_DIR: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_p3_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn table() -> DataFrame {
    df!("Branch" => ["DHK", "SYL", "CTG", "DHK"], "Balance" => [100.0, 250.5, 75.25, 50.0]).unwrap()
}

/// A 4 x 2 white PNG, as a chart keeps it.
fn small_picture() -> ImageSpec {
    let img = image::RgbaImage::from_pixel(4, 2, image::Rgba([255, 255, 255, 255]));
    let mut png = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    ImageSpec { name: "Python chart".into(), png_b64: micro_parquet::templates::base64_encode(&png), w: 4, h: 2, file: String::new() }
}

fn python_spec(script: &str, last: Option<ImageSpec>) -> ChartSpec {
    ChartSpec { python: Some(PythonChart { script: script.into(), tables: vec![], last }), ..Default::default() }
}

/// A data folder whose Python pack is this machine's `python3`, when it has Polars and matplotlib.
fn real_pack(name: &str) -> Option<PathBuf> {
    if cfg!(windows) {
        return None;
    }
    let out = std::process::Command::new("python3").args(["-c", "import polars, matplotlib, sys; print(sys.executable)"]).output().ok()?;
    if !out.status.success() {
        eprintln!("no python3 with Polars and matplotlib here: the real-Python part of this test is skipped");
        return None;
    }
    let exe = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let d = tmp(name);
    let dir = d.join("python");
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    let libs: Vec<String> = micro_parquet::python::pack::REQUIRED_LIBRARIES.iter().map(|l| format!("\"{l}\": \"1\"")).collect();
    std::fs::write(dir.join("pack.json"), format!("{{\"format\": 1, \"python\": \"3.12.0\", \"platform\": \"test\", \"libraries\": {{{}}}}}", libs.join(", "))).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(exe, dir.join("bin").join("python3")).unwrap();
    Some(d)
}

#[test]
fn p3_the_numbers_behind_a_chart_become_categories_series_and_values() {
    // what show() reads from a figure: Series / Category / Value, spread by series in the order met
    let long = df!("Series" => ["A", "A", "B"], "Category" => ["x", "y", "y"], "Value" => [1.0, 2.0, 3.0]).unwrap();
    let (c, s, v) = numbers_grid(&long).unwrap();
    assert_eq!((c, s), (vec!["x".to_string(), "y".into()], vec!["A".to_string(), "B".into()]));
    assert_eq!(v, vec![vec![Some(1.0), Some(2.0)], vec![None, Some(3.0)]]);
    // any other table: the first text column names the categories, each number column is a series; text is never a number
    let (c, s, v) = numbers_grid(&table()).unwrap();
    assert_eq!(c, ["DHK", "SYL", "CTG", "DHK"]);
    assert_eq!(s, ["Balance"]);
    assert_eq!(v[0][1], Some(250.5));
    // and the chart's table has them under their own names
    let data = micro_parquet::charts::picture::from_numbers(&python_spec("", None), &table(), 4).unwrap();
    let t = micro_parquet::chart::chart_table(&ChartDataWithPicture::of(data)).unwrap();
    assert_eq!(t.get_column_names().iter().map(|n| n.as_str()).collect::<Vec<_>>(), ["Category", "Balance"]);
}

/// A chart data with a picture (as a computed Python chart has).
struct ChartDataWithPicture;
impl ChartDataWithPicture {
    fn of(mut d: micro_parquet::chart::ChartData) -> micro_parquet::chart::ChartData {
        d.picture = Some(small_picture());
        d
    }
}

#[test]
fn p3_a_script_is_a_chart_when_it_calls_show_on_a_line_that_is_not_a_comment() {
    assert!(calls_show("fig, ax = plt.subplots()\npivotry.show(fig)"));
    assert!(calls_show("microparquet.show(fig, data=t)"));
    assert!(!calls_show("# pivotry.show(fig)\ndf = df.head(3)"));
    assert!(!calls_show("df = df.head(3)"));
}

#[test]
fn p3_the_chart_is_its_picture_kept_in_shape_under_a_typed_title_only() {
    let data = ChartDataWithPicture::of(micro_parquet::charts::picture::from_numbers(&python_spec("", None), &table(), 4).unwrap());
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0));
    let l = layout_chart(&data, rect, &LayoutOpts::default(), &ApproxMeasure);
    let pics: Vec<egui::Rect> = l.prims.iter().filter_map(|p| if let Prim::Image { rect, .. } = p { Some(*rect) } else { None }).collect();
    assert_eq!(pics.len(), 1, "one picture: {:?}", l.prims.len());
    assert!((pics[0].width() / pics[0].height() - 2.0).abs() < 0.01, "the 4 x 2 picture keeps its shape: {:?}", pics[0]);
    assert!(rect.contains_rect(pics[0]));
    assert!(l.texts.is_empty(), "no automatic title over a picture that has its own: {:?}", l.texts);
    assert!(l.message.is_none());
    // a typed title is written above it
    let mut titled = data.clone();
    titled.spec.title = "Deposits by branch".into();
    let l = layout_chart(&titled, rect, &LayoutOpts::default(), &ApproxMeasure);
    assert!(l.texts.iter().any(|t| t.text == "Deposits by branch"));
    // the same picture goes into a PDF as a picture (the chart's PDF writer draws the layout)
    let pdf = std::env::temp_dir().join(format!("mp_p3_{}.pdf", std::process::id()));
    micro_parquet::charts::pdf::export_layout_pdf("Python chart", &l, &pdf).unwrap();
    let bytes = std::fs::read(&pdf).unwrap();
    assert!(bytes.windows(9).any(|w| w == b"DCTDecode"), "the picture is in the PDF");
}

#[test]
fn p3_without_python_the_last_picture_is_shown_with_the_note_and_without_one_it_says_what_to_ask_it() {
    let _g = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let d = tmp("nopack");
    micro_parquet::paths::set_data_dir_override(Some(d.clone()));
    let with_last = micro_parquet::charts::calc::compute(table().lazy(), &python_spec("pivotry.show()", Some(small_picture())));
    let without = micro_parquet::charts::calc::compute(table().lazy(), &python_spec("pivotry.show()", None));
    micro_parquet::paths::set_data_dir_override(None);
    let data = with_last.expect("the last picture is shown");
    assert_eq!(data.picture.as_ref().map(|p| (p.w, p.h)), Some((4, 2)));
    assert_eq!(data.notes, vec![UNAVAILABLE_NOTE.to_string()]);
    let l = layout_chart(&data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 500.0)), &LayoutOpts::default(), &ApproxMeasure);
    assert!(l.texts.iter().any(|t| t.text.contains(UNAVAILABLE_NOTE)), "the note is under the picture");
    let e = format!("{:#}", without.err().expect("no picture to show: it says why"));
    assert!(e.contains("Python") && e.contains("Everything else in the app works without it"), "{e}");
}

#[test]
fn p3_the_step_text_carries_the_script_but_not_the_picture() {
    let spec = python_spec("fig, ax = plt.subplots()\npivotry.show(fig)", Some(small_picture()));
    let e = micro_parquet::steps_lang::visual_cmds::entry("Py", "t1", &spec).unwrap();
    let py = e.rec.get("python").expect("written");
    assert!(py.get("script").is_some() && py.get("last").is_none(), "{py}");
    let back = micro_parquet::steps_lang::visual_cmds::spec(&e).unwrap();
    assert_eq!(back.python.as_ref().map(|p| p.script.as_str()), Some("fig, ax = plt.subplots()\npivotry.show(fig)"));
    assert!(back.python.as_ref().is_some_and(|p| p.last.is_none()));
    // the script changes the numbers (worked out again); the picture alone does not
    let mut other = spec.clone();
    other.python.as_mut().unwrap().last = None;
    assert_eq!(spec.calc_key(), other.calc_key());
    other.python.as_mut().unwrap().script.push_str("\n# changed");
    assert_ne!(spec.calc_key(), other.calc_key());
}

#[test]
fn p3_a_real_chart_comes_back_sharp_with_its_numbers_and_runs_again_on_the_filtered_rows() {
    let _g = DATA_DIR.lock().unwrap_or_else(|e| e.into_inner());
    let Some(d) = real_pack("real") else { return };
    micro_parquet::paths::set_data_dir_override(Some(d.clone()));
    let script = "import matplotlib.pyplot as plt\nt = df.group_by('Branch').agg(pl.col('Balance').sum()).sort('Branch')\nfig, ax = plt.subplots(figsize=(4, 3), dpi=100)\nax.bar(t['Branch'].to_list(), t['Balance'].to_list(), label='Balance')\npivotry.show(fig)\n";
    let all = micro_parquet::charts::calc::compute(table().lazy(), &python_spec(script, None));
    // a dashboard's page filter is put on the chart's settings: the script sees only those rows
    let mut filtered = python_spec(script, None);
    filtered.filters.push(micro_parquet::models::FilterCondition { column: "Branch".into(), op: micro_parquet::models::CondOp::Equals, value: "DHK".into(), ..Default::default() });
    let one = micro_parquet::charts::calc::compute(table().lazy(), &filtered);
    let in_step = micro_parquet::python::runner::run_with(&PathBuf::from("python3"), &d.join("runs"), "pivotry.show()", &table(), &[], micro_parquet::python::TIME_LIMIT, &|| false);
    micro_parquet::paths::set_data_dir_override(None);
    let all = all.unwrap();
    let pic = all.picture.as_ref().expect("a picture");
    // figsize 4 x 3 at 100 dpi, drawn at twice that (tight bounding box: about 800 x 600)
    assert!(pic.w > 600 && pic.h > 400, "drawn at 2x: {} x {}", pic.w, pic.h);
    assert_eq!(all.spec.python.as_ref().and_then(|p| p.last.as_ref()).map(|l| l.w), Some(pic.w), "the picture is kept as the last one");
    assert_eq!(all.categories, ["CTG", "DHK", "SYL"]);
    assert_eq!(all.series, ["Balance"]);
    assert_eq!(all.values[0], vec![Some(75.25), Some(150.0), Some(250.5)]);
    let one = one.unwrap();
    assert_eq!((one.categories.clone(), one.values[0].clone()), (vec!["DHK".to_string()], vec![Some(150.0)]));
    // show() in a step says to use it in a chart
    let e = in_step.err().expect("refused in a step");
    assert!(e.message.contains("Python chart"), "{}", e.message);
}
