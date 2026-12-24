//! v6 Q3: the Visuals page's charts against the prototype (`renderChartSvg`): every type drawn in the prototype's look, the
//! Format tab (Style Preset, a colour per bar), the select lists that never wrap, renames, and the audit's bugs.
//! `Q3_WRITE_SHOTS=1` writes the pictures to `target/v6-q3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::v6::visuals_inspector::{InsAct, InspectorTab};
use crate::ui::v6_v1_tests::{act, ins, pump, ready, rig};
use micro_parquet::charts::visual::{self as vis, VisualType};

fn shot(r: &mut crate::ui::render_tests_p4::Rig, dir: &std::path::Path, name: &str, dark: bool) {
    let Some(py) = crate::ui::ds0_harness::python_bin() else { return };
    r.draw(3);
    crate::ui::tests::settle(&mut r.app);
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("q3_{}_{name}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
    let png = dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

#[test]
fn q3_write_the_pictures() {
    if std::env::var("Q3_WRITE_SHOTS").is_err() {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-q3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("dir");
    for dark in [false, true] {
        let (mut r, id) = rig("q3_shot", (1.0, 1536.0, 864.0), dark);
        for t in VisualType::ALL {
            ins(&mut r, id, InsAct::Type(t));
            pump(&mut r, "the numbers", &ready);
            shot(&mut r, &dir, t.label(), dark);
        }
        ins(&mut r, id, InsAct::Type(VisualType::Combo));
        pump(&mut r, "the numbers", &ready);
        ins(&mut r, id, InsAct::Tab(InspectorTab::Format));
        shot(&mut r, &dir, "Combo-format", dark);
        r.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("vis_more_open", id)), true));
        shot(&mut r, &dir, "Combo-format-more", dark);
        r.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(("vis_more_open", id)), false));
        ins(&mut r, id, InsAct::RefLine(true));
        ins(&mut r, id, InsAct::CalloutText("Dhaka leads book volume".to_string()));
        pump(&mut r, "the numbers", &ready);
        ins(&mut r, id, InsAct::Tab(InspectorTab::Analytics));
        shot(&mut r, &dir, "Combo-analytics", dark);
        let _ = act;
    }
}

#[test]
fn q3_combo_and_donut_are_drawn_as_the_prototype_draws_them() {
    let (mut r, id) = rig("q3_types", (1.0, 1536.0, 864.0), false);
    assert!(r.app.visual_spec(id).expect("spec").style.is_some(), "a new visual has a Style Preset");
    ins(&mut r, id, InsAct::Type(VisualType::Donut));
    pump(&mut r, "the numbers", &ready);
    r.draw(2);
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn");
    let texts: Vec<String> = shown.layout.texts.iter().map(|t| t.text.clone()).collect();
    assert!(texts.iter().any(|t| t == "Total"), "{texts:?}");
    let cats = r.app.chart_tabs.get(&id).expect("chart").data.categories.len();
    assert_eq!(shown.layout.legend.len(), cats, "every slice is in the legend");
    assert!(texts.iter().any(|t| t.ends_with('M') && !t.contains('(')), "the total carries its unit: {texts:?}");
    let _ = vis::is_combo;
}

fn hint(r: &crate::ui::render_tests_p4::Rig, name: &str) -> egui::Rect {
    let rs = &r.app.ws.hint_rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("no '{name}' in {:?}", rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

#[test]
fn q3_the_highlight_list_opens_wide_enough_and_picks_a_category() {
    let (mut r, id) = rig("q3_highlight", (1.0, 1536.0, 864.0), false);
    ins(&mut r, id, InsAct::Tab(InspectorTab::Format));
    r.draw(3);
    let box_ = hint(&r, crate::ui::v6::visuals_inspector::words::HIGHLIGHT);
    r.click_later(box_.center());
    assert!(egui::Popup::is_any_open(&r.ctx), "the list opened");
    let p = r.draw(2);
    // every category is a row of the list under the box, on one line (no letter-by-letter wrap)
    // (the colour list under the box names Sylhet too, further left: the list's row is the one most to the right)
    let row = p.boxes.iter().filter(|(t, b)| t == "Sylhet" && b.top() > box_.bottom()).map(|(_, b)| *b).max_by(|a, b| a.left().total_cmp(&b.left())).expect("Sylhet is listed");
    assert!(row.height() < 2.0 * theme::MODEL_FIELD_TEXT, "one line: {row:?}");
    r.click_later(row.center());
    assert_eq!(r.app.visual_spec(id).expect("spec").highlight.as_deref(), Some("Sylhet"), "{}", r.app.status_message);
}

#[test]
fn q3_the_left_y_sum_list_never_wraps() {
    let (mut r, _id) = rig("q3_sum", (1.0, 1536.0, 864.0), false);
    let before = r.draw(2);
    let well = hint(&r, "Left Y-Axis (Primary Values)");
    let agg = before.boxes.iter().find(|(t, b)| t == "Closing" && well.contains(b.center())).map(|(_, b)| *b).expect("the Closing box (a balance on a table with a report date) in the Left Y well");
    r.click_later(agg.center());
    let p = r.draw(2);
    for word in ["Closing", "WAVG", "Avg", "Count"] {
        let b = p.boxes.iter().filter(|(t, b)| t == word && b.top() > agg.bottom() - 1.0).map(|(_, b)| *b).next().unwrap_or_else(|| panic!("{word} listed"));
        assert!(b.height() < 2.0 * theme::MODEL_FIELD_TEXT, "{word} on one line: {b:?}");
    }
}

fn type_name(r: &mut crate::ui::render_tests_p4::Rig, name: &str) {
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text(name.into())]);
    r.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
}

#[test]
fn q3_a_visual_is_renamed_on_its_tab_or_its_title_and_its_dashboard_card_keeps_it() {
    let (mut r, id) = rig("q3_rename", (1.0, 1536.0, 864.0), false);
    crate::ui::v6_v1_tests::act(&mut r, id, crate::ui::v6::visuals::VisAct::ToDashboard);
    r.draw(3);
    let key = r.app.project.keys.get(&id).cloned().expect("a key");
    let card = |r: &crate::ui::render_tests_p4::Rig| r.app.project.dashboard.as_ref().map(|d| d.pages.iter().flat_map(|p| p.items.iter()).count()).unwrap_or(0);
    assert_eq!(card(&r), 1, "{}", r.app.status_message);
    r.app.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
    r.draw(3);
    // double-click the tab
    let tab = hint(&r, "Visual Visual 1");
    r.step(vec![egui::Event::PointerMoved(tab.center())]);
    r.click(tab.center());
    r.click(tab.center());
    assert!(r.app.renaming_tab(id), "a double-click starts the rename");
    type_name(&mut r, "Deposit mix");
    assert_eq!(r.app.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).as_deref(), Some("Deposit mix"));
    // a click on the chart's title
    let title = hint(&r, "Visual title");
    r.click_later(title.center());
    assert!(r.app.renaming_tab(id), "a click on the title starts the rename");
    type_name(&mut r, "Deposits by region");
    assert_eq!(r.app.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).as_deref(), Some("Deposits by region"));
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Rename tab from 'Deposit mix'")), "the step log has it");
    assert_eq!(r.app.project.keys.get(&id), Some(&key), "the dashboard card names the visual by its key, which a rename keeps");
    assert_eq!(card(&r), 1);
}

/// egui 0.38 check: a Combo and a Donut visual sent to the Dashboard, drawn as cards (written with `Q3_WRITE_SHOTS=1`).
#[test]
fn q3_write_the_dashboard_cards_picture() {
    if std::env::var("Q3_WRITE_SHOTS").is_err() {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-q3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("dir");
    for dark in [false, true] {
        let (mut r, id) = rig("q3_dash", (1.0, 1536.0, 864.0), dark);
        ins(&mut r, id, InsAct::Type(VisualType::Combo));
        pump(&mut r, "the numbers", &ready);
        act(&mut r, id, crate::ui::v6::visuals::VisAct::ToDashboard);
        r.app.activate_panel6(micro_parquet::shell6::Panel6::Visuals);
        r.draw(3);
        act(&mut r, id, crate::ui::v6::visuals::VisAct::NewVisual);
        r.draw(3);
        let donut = r.app.visual_entries().last().map(|e| e.id).expect("a second visual");
        assert_ne!(donut, id, "a new visual");
        super::v6_u2_tests::fill_visual(&mut r.app, donut, "Region", "Balance");
        ins(&mut r, donut, InsAct::Type(VisualType::Donut));
        pump(&mut r, "the numbers", &ready);
        act(&mut r, donut, crate::ui::v6::visuals::VisAct::ToDashboard);
        r.app.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        r.app.ws.view = micro_parquet::workspace::View::Dashboard;
        r.app.dashboard_ui.open = true;
        for _ in 0..300 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
            r.draw(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
            if !r.app.dashboard_ui.items.is_empty() && r.app.dashboard_ui.items.values().all(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some())) {
                break;
            }
        }
        shot(&mut r, &dir, "Dashboard-cards", dark);
    }
}

#[test]
fn q3_a_white_value_inside_a_bar_never_runs_past_the_bar() {
    // a small window: narrow bars, as on a dashboard card
    let (mut r, id) = rig("q3_narrow", (1.0, 760.0, 600.0), false);
    ins(&mut r, id, InsAct::Type(VisualType::Combo));
    pump(&mut r, "the numbers", &ready);
    r.draw(2);
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn");
    let bars: Vec<egui::Rect> = shown.layout.marks.iter().filter(|m| m.kind == micro_parquet::charts::layout::MarkKind::Bar).map(|m| m.rect).collect();
    assert!(!bars.is_empty());
    for t in shown.layout.texts.iter().filter(|t| t.colour == egui::Color32::WHITE) {
        assert!(bars.iter().any(|b| b.min.x <= t.rect.min.x && t.rect.max.x <= b.max.x), "'{}' at {:?} runs past its bar", t.text, t.rect);
    }
}
