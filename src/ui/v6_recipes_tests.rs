//! Chart recipes on the screen: the list, a recipe of the app, a pasted one, and the way to the dashboard.
//! `RECIPES_WRITE_SHOTS=1` writes pictures to `target/recipes-shots/<edition>/`.

use super::v6_t4_tests::{rig, shot};
use super::v6_v1_tests::pump;
use crate::app::ActiveToolModal;
use crate::ui::charts_abc::{ChartsAbcAction, ExtendedChartKind};
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::chart_recipes::words;
use micro_parquet::recipes::library;
use micro_parquet::shell6::Panel6;
use polars::prelude::*;

const LOANS: [&str; 3] = ["SME", "Corporate", "Retail"];

fn table() -> DataFrame {
    let (mut branch, mut product, mut loan, mut deposits, mut rate) = (vec![], vec![], vec![], vec![], vec![]);
    for (i, b) in ["Motijheel", "Gulshan", "Agrabad", "Sylhet", "Khulna", "Uttara"].into_iter().enumerate() {
        for (j, p) in ["Savings", "Term", "Current", "Special notice"].into_iter().enumerate() {
            for (k, l) in LOANS.into_iter().enumerate() {
                branch.push(b);
                product.push(p);
                loan.push(l);
                deposits.push((((8 - i) * (4 - j) * 4 + (i * 5 + j * 3 + k * 7) % 11 * 3) as f64) * 1e7);
                rate.push(4.0 + j as f64 * 1.1 + i as f64 * 0.35 + ((i * 3 + j + k * 5) % 7) as f64 * 0.2);
            }
        }
    }
    df!("Product" => product, "Loan type" => loan, "Branch" => branch, "Deposits" => deposits, "Interest Rate" => rate).expect("table")
}

fn open(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, Panel6::Visuals, dark);
    r.app.open_in_memory_df("Branch deposits", table()).expect("open");
    pump(&mut r, "the table", &|r| r.app.status_message == "Opened 72 rows.");
    r.app.activate_panel6(Panel6::Visuals);
    let dir = std::env::temp_dir().join(format!("pivotry-ui-recipes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    r.app.shell6.chart_recipes.folder = Some(dir);
    r.app.active_tool = ActiveToolModal::ChartRecipes;
    pump(&mut r, "the list", &|r| r.app.shell6.chart_recipes.rects.controls.len() > library::bundled().len());
    r
}

fn click(r: &mut Rig, name: &str) {
    let find = |r: &Rig| r.app.shell6.chart_recipes.rects.controls.iter().chain(&r.app.shell6.chart_recipes.rects.buttons).find(|(n, _)| n == name).map(|x| x.1);
    if name == words::USE {
        let at = find(r).expect("the main button").center();
        r.click(at);
    } else {
        r.click_in(words::TITLE, name, &find);
    }
    r.draw(2);
}

fn drawn(r: &mut Rig) {
    pump(r, "the chart", &|r| !r.app.shell6.charts_abc.loading && r.app.shell6.charts_abc.data.as_ref().is_some_and(|d| d.as_ref().is_ok_and(|d| d.chart.recipe.is_some())));
    let before = std::time::Instant::now();
    while r.draw(1).boxes.iter().any(|(t, _)| t.starts_with("Drawing the recipe")) {
        assert!(before.elapsed().as_secs() < 30, "the drawing never came");
        std::thread::sleep(std::time::Duration::from_millis(30));
        r.draw(1);
    }
    r.draw(2);
}

#[test]
fn a_recipe_of_the_app_goes_from_the_list_to_a_chart_and_the_dashboard() {
    let mut r = open("recipes_list", false);
    for e in library::bundled() {
        assert!(r.app.shell6.chart_recipes.rects.controls.iter().any(|(n, _)| *n == e.info.name), "{} is not listed", e.info.name);
    }
    click(&mut r, "Violin plot");
    assert!(r.window_texts(words::TITLE).iter().any(|t| t.contains("How the values of each group are spread")), "its own details");
    click(&mut r, "Sankey flow");
    click(&mut r, words::USE);
    assert_eq!(r.app.active_tool, ActiveToolModal::None);
    assert_eq!(r.app.shell6.charts_abc.selected, ExtendedChartKind::Recipe);
    drawn(&mut r);
    let data = r.app.shell6.charts_abc.data.clone().expect("data").expect("worked out");
    let used = data.chart.recipe.as_ref().expect("the recipe");
    assert_eq!(used.columns(), ["Product", "Loan type", "Deposits"], "the first columns that fit");
    let saved = r.app.shell6.charts_abc.to_saved_chart("x".into());
    assert_eq!(saved.recipe.as_ref().map(|c| c.name.as_str()), Some("Sankey flow"));
    // another form does not carry the recipe along
    r.app.shell6.charts_abc.selected = ExtendedChartKind::Funnel;
    assert!(r.app.shell6.charts_abc.to_saved_chart("y".into()).recipe.is_none());
    assert!(ChartsAbcAction::PickRecipe != ChartsAbcAction::AddToDashboard(saved));
}

#[test]
fn a_pasted_recipe_is_kept_and_one_that_needs_the_internet_is_refused() {
    let mut r = open("recipes_paste", false);
    let s = &mut r.app.shell6.chart_recipes;
    let dir = s.folder.clone().expect("folder");
    let bad = r#"{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","data":{"name":"dataset"},"mark":{"type":"image","url":"https://example.com/a.png"},"encoding":{"x":{"field":"a"}}}"#;
    s.bring_in(micro_parquet::recipes::read(bad, "Pasted recipe"));
    r.draw(2);
    assert!(r.window_texts(words::TITLE).iter().any(|t| t.contains("picture")), "{:?}", r.window_texts(words::TITLE));
    assert!(library::own(&dir).is_empty(), "a refused recipe is not kept");
    let good = r#"{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","title":"My bars","data":{"name":"dataset"},"mark":"bar","encoding":{"x":{"field":"Place","type":"nominal"},"y":{"field":"Money","type":"quantitative"}}}"#;
    r.app.shell6.chart_recipes.bring_in(micro_parquet::recipes::read(good, "Pasted recipe"));
    r.draw(2);
    assert_eq!(library::own(&dir).len(), 1);
    click(&mut r, words::DELETE);
    assert!(library::own(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recipes_write_the_pictures() {
    if std::env::var("RECIPES_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("RECIPES_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/recipes-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut r = open(&format!("recipes_shots_{mode}"), dark);
        click(&mut r, "Violin plot");
        shot(&mut r, py, &out.join(format!("list-{mode}.png")), dark);
        click(&mut r, "Sankey flow");
        click(&mut r, words::USE);
        drawn(&mut r);
        shot(&mut r, py, &out.join(format!("sankey-{mode}.png")), dark);
    }
}
