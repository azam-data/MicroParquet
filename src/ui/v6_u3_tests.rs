//! v6 U3: text formatting in reports (the bar above the page, Ctrl+B, the same lines on the page and in the PDF, one undo step a
//! change), the folded note and slash commands, the KPI line that goes on to a next line, and bars that fill their card.
//! `V6U3_WRITE_SHOTS=1` writes pictures and a PDF to `target/v6-u3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::r12_tests::{engine_ready, rig as report_rig};
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::v6::report::RepAct;
use crate::ui::v6::report_format::words;
use crate::ui::v6::report_inspector::words as side;
use crate::ui::v6_b1_tests as b1;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::dash_columns::CardSpan;
use micro_parquet::report_studio::{paginate_report, DesignBlockKind, PlacedElement, ReportDesign};
use micro_parquet::report_text::{layout, FormatEdit, Ink, ListKind, ParaAlign, Rich, TextFont, TextFonts, TextLook};
use micro_parquet::shell6::{AppMode, Panel6};

const NOTE: &str = "Deposits stand at {{Total balance}} at a weighted rate of {{Avg rate}}% over {{row_count}} accounts. Term deposits led the growth in the month, and the cost of funds moved little.";

fn rig(name: &str, dark: bool) -> (Rig, String) {
    let (mut r, data, chart, _pivot) = report_rig(name);
    r.app.dark_mode = dark;
    let mut d = ReportDesign { title: "Monthly Executive Pack".into(), data_tab: data, ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Deposit position".into() }, None);
    d.add(DesignBlockKind::Text { template: NOTE.into() }, None);
    d.add(DesignBlockKind::Text { template: "Term deposits grew\nSavings held steady\nCurrent accounts fell".into() }, None);
    d.add(DesignBlockKind::Callout { text: "The weighted rate is worked out over every row.".into() }, None);
    d.add(DesignBlockKind::Columns { left: "Drivers\nTerm deposits grew.".into(), right: "Risks\nRates may rise.".into() }, None);
    d.add(DesignBlockKind::Chart { tab: chart.clone() }, None);
    r.app.shell6.report = d;
    r.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut r, "the report's numbers", &engine_ready);
    r.draw(3);
    (r, chart)
}

fn find(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.ws.hint_rects.iter().rev().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn press(r: &mut Rig, name: &str) {
    let at = find(r, name).unwrap_or_else(|| panic!("no '{name}' in {:?}", r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>())).center();
    r.click_later(at);
    r.draw(3);
}

fn select(r: &mut Rig, block: usize) {
    let id = r.app.shell6.report.blocks[block].id.clone();
    r.app.report_act_for_test(RepAct::Select(id));
    r.draw(4);
}

fn key(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

/// Selects characters of the box in use with the keyboard, as a person does.
fn mark(r: &mut Rig, from: usize, to: usize) {
    r.step(vec![key(egui::Key::Home, egui::Modifiers::CTRL)]);
    for _ in 0..from {
        r.step(vec![key(egui::Key::ArrowRight, egui::Modifiers::NONE)]);
    }
    for _ in from..to {
        r.step(vec![key(egui::Key::ArrowRight, egui::Modifiers::SHIFT)]);
    }
    r.draw(2);
}

#[test]
fn u3_the_buttons_format_the_selected_words_as_one_undo_step_and_give_the_box_back() {
    let (mut r, _) = rig("u3_bar", false);
    // no text block selected: the bar is there and says what to do; the click changes nothing
    let before = serde_json::to_string(&r.app.shell6.report).expect("json");
    press(&mut r, words::BOLD);
    assert_eq!(serde_json::to_string(&r.app.shell6.report).expect("json"), before);
    select(&mut r, 1);
    mark(&mut r, 0, 8);
    assert_eq!(r.app.shell6.report_text.sel, (0, 8));
    press(&mut r, words::BOLD);
    let f = r.app.shell6.report.blocks[1].format.clone();
    assert_eq!((f.spans.len(), f.spans[0].from, f.spans[0].to, f.spans[0].style.bold), (1, 0, 8, Some(true)));
    // the box has the keyboard and its selection again: the next button works on the same words, and so does the key
    assert_eq!(r.app.shell6.report_text.sel, (0, 8));
    press(&mut r, words::UNDERLINE);
    r.step(vec![key(egui::Key::I, egui::Modifiers::COMMAND)]);
    r.draw(2);
    let s = r.app.shell6.report.blocks[1].format.spans[0].style;
    assert!(s.bold == Some(true) && s.underline && s.italic, "{s:?}");
    // words typed over the selection keep its look, and the words stay the block's own text
    r.step(vec![egui::Event::Text("Balances".into())]);
    r.draw(2);
    let b = &r.app.shell6.report.blocks[1];
    assert!(matches!(&b.kind, DesignBlockKind::Text { template } if template.starts_with("Balances stand at {{Total")), "{:?}", b.kind);
    assert_eq!((b.format.spans[0].from, b.format.spans[0].to), (0, 8));
    // one undo takes back one change of the bar
    r.app.report_act_for_test(RepAct::Format(FormatEdit::Align(ParaAlign::Centre)));
    r.draw(2);
    assert_eq!(r.app.shell6.report.blocks[1].format.para(0).align, ParaAlign::Centre);
    r.app.undo_across_panels();
    let b = &r.app.shell6.report.blocks[1];
    assert_eq!((b.format.para(0).align, b.format.spans.len()), (ParaAlign::Left, 1), "only the alignment went back");
}

#[test]
fn u3_ctrl_b_sets_the_next_words_and_enter_twice_ends_a_list() {
    let (mut r, _) = rig("u3_keys", false);
    select(&mut r, 2);
    r.step(vec![key(egui::Key::End, egui::Modifiers::CTRL)]);
    r.draw(1);
    r.app.report_act_for_test(RepAct::Format(FormatEdit::List(ListKind::Bullets)));
    r.draw(3);
    r.step(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    r.draw(1);
    let line = |r: &Rig, i: usize| r.app.shell6.report.blocks[2].format.para(i).list;
    assert_eq!((line(&r, 2), line(&r, 3)), (ListKind::Bullets, ListKind::Bullets), "Enter makes the next item");
    r.step(vec![key(egui::Key::Enter, egui::Modifiers::NONE)]);
    r.draw(1);
    assert_eq!((line(&r, 2), line(&r, 3)), (ListKind::Bullets, ListKind::None), "Enter on an empty item ends the list");
    r.step(vec![key(egui::Key::B, egui::Modifiers::COMMAND)]);
    r.step(vec![egui::Event::Text("Net: up".into())]);
    r.draw(2);
    let b = &r.app.shell6.report.blocks[2];
    let DesignBlockKind::Text { template } = &b.kind else { panic!("{:?}", b.kind) };
    assert!(template.ends_with("fell\nNet: up"), "{template}");
    let s = b.format.spans.last().expect("the bold words");
    assert_eq!((s.to - s.from, s.style.bold), (7, Some(true)));
}

#[test]
fn u3_the_page_and_the_pdf_break_the_same_lines() {
    let (mut r, _) = rig("u3_same", false);
    select(&mut r, 1);
    for e in [FormatEdit::Font(Some(TextFont::Caladea)), FormatEdit::Size(Some(14)), FormatEdit::Align(ParaAlign::Justify)] {
        r.app.report_act_for_test(RepAct::Format(e));
    }
    r.draw(3);
    let (doc, live, _) = r.app.report_document().expect("the document");
    let p = paginate_report(&doc, &live).expect("paginated");
    let part = p.pages.iter().flat_map(|pg| &pg.elements).find_map(|e| match e {
        PlacedElement::Paragraph { text, part } if text.contains("accounts") => Some(part.clone()),
        _ => None,
    });
    let part = part.expect("the note is in the PDF");
    let printed: Vec<String> = part.lay.rows[part.rows.clone()].iter().map(|x| x.words.clone()).collect();
    assert!(printed.len() >= 2, "{printed:?}");
    // the page, in Author mode (typing), in Viewer mode, and at this screen's own zoom
    let b = r.app.shell6.report.blocks[1].clone();
    let w = |r: &Rig| find(r, &format!("Block {}", b.id)).map(|x| x.width()).expect("the block");
    let pads = crate::ui::theme::REP_BLOCK_PAD_L + crate::ui::theme::REP_BLOCK_PAD_R;
    let DesignBlockKind::Text { template } = &b.kind else { panic!() };
    let rich = Rich::shown(template, &b.format, &live);
    let rows = |r: &Rig, width: f32| -> Vec<String> {
        let ppp = r.ctx.pixels_per_point();
        r.ctx.fonts_mut(|f| layout(f, ppp, &rich, &TextLook::BODY, width)).galley.rows.iter().map(|x| x.glyphs.iter().map(|g| g.chr).collect()).collect()
    };
    let author = w(&r) - pads;
    assert_eq!(rows(&r, author), printed, "Author mode, {author} px");
    r.app.set_shell_mode(AppMode::Viewer);
    r.draw(3);
    assert!((w(&r) - pads - author).abs() < 0.1, "Viewer mode keeps the width of the words");
}

#[test]
fn u3_the_colour_list_and_the_size_list_change_the_words() {
    let (mut r, _) = rig("u3_lists", false);
    select(&mut r, 0);
    press(&mut r, words::COLOUR);
    let at = find(&r, words::COLOUR).expect("the button");
    // the first swatch stands under the "Automatic" line
    let mut hit = None;
    for dy in 1..12 {
        for dx in 0..6 {
            let p = at.left_bottom() + egui::vec2(8.0 + 20.0 * dx as f32, 8.0 * dy as f32); // pointer positions, not sizes
            r.click_later(p);
            r.draw(2);
            hit = r.app.shell6.report.blocks[0].format.spans.first().and_then(|s| s.style.colour);
            if hit.is_some() {
                break;
            }
            if !egui::Popup::is_any_open(&r.ctx) {
                press(&mut r, words::COLOUR);
            }
        }
        if hit.is_some() {
            break;
        }
    }
    assert!(hit.is_some_and(|c| crate::ui::theme::REP_FMT_INKS.contains(&c)), "a swatch colours the heading: {hit:?}");
}

#[test]
fn u3_the_note_and_the_slash_commands_start_folded_and_open_by_a_click() {
    let (mut r, _) = rig("u3_fold", false);
    let top = |r: &Rig| find(r, "Header words").expect("the header box").top();
    let folded = top(&r);
    press(&mut r, side::SLASH);
    let one = top(&r);
    press(&mut r, side::NOTE_TITLE);
    let both = top(&r);
    assert!(folded + 60.0 < one && one + 40.0 < both, "{folded} {one} {both}");
    press(&mut r, side::NOTE_TITLE);
    press(&mut r, side::SLASH);
    assert_eq!(top(&r), folded);
}

/// A dashboard with a narrow KPI card whose line is long, and a card of lying bars.
fn dashboard(name: &str, dark: bool) -> (Rig, String) {
    let mut r = b1::rig(name, dark);
    let mut d = r.app.project.dashboard.clone().expect("d");
    let item = &mut d.pages[0].items[0];
    item.span = Some(CardSpan { cols: 2, height: 140 });
    let id = item.id.clone();
    assert!(matches!(item.kind, DashItemKind::Kpi(_)));
    r.app.project.dashboard = Some(d);
    r.app.dashboard_ui.last_tick_fp = None;
    pump_until(&mut r, "the cards", &|r| r.app.dashboard_ui.items.values().all(|v| v.pending.is_none()));
    if let Some(micro_parquet::dashboard::ItemData::Kpi(v)) = r.app.dashboard_ui.items.get_mut(&id).and_then(|v| v.data.as_mut()) {
        v.period = "Closing balance on 31 May 2026, over every branch and product of the bank".into();
        v.earlier = None;
    }
    r.draw(3);
    (r, id)
}

#[test]
fn u3_a_long_kpi_line_goes_on_to_the_next_line_inside_its_card() {
    let (r, id) = dashboard("u3_kpi", false);
    let (card, line) = (b1::rect(&r, &format!("Item {id}")), b1::rect(&r, &format!("KPI line {id}")));
    assert!(line.height() > 2.0 * crate::ui::theme::DASH_KPI_LINE, "more than one line: {line:?}");
    assert!(card.contains_rect(line), "{line:?} is inside {card:?}");
    // a card of the usual size shows two lines, nothing cut (the owner's picture)
    let id = r.app.project.dashboard.as_ref().expect("d").pages[0].items[1].id.clone();
    let (card, line) = (b1::rect(&r, &format!("Item {id}")), b1::rect(&r, &format!("KPI line {id}")));
    assert_eq!(card.height().round(), 108.0);
    assert!(line.height() > 1.5 * crate::ui::theme::DASH_KPI_LINE && card.contains_rect(line), "{line:?} in {card:?}");
}

#[test]
fn u3_bars_fill_a_narrow_tall_card_and_a_wide_flat_one() {
    use micro_parquet::charts::layout::{layout_chart as chart_layout, LayoutOpts};
    use micro_parquet::charts::tokens::proto as p;
    let data = bars(7);
    let opts = LayoutOpts { dark: false, divisor: 1.0, decimals: 1, unit: String::new(), bare: true, colours: None };
    let m = micro_parquet::charts::pdf::PdfMeasure::new();
    for (w, h) in [(300.0, 420.0), (520.0, 260.0), (1200.0, 260.0)] {
        let l = chart_layout(&data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), &opts, &m);
        let all = l.marks.iter().fold(egui::Rect::NOTHING, |a, k| a.union(k.rect));
        assert_eq!(l.marks.len(), 7);
        assert!(all.height() > 0.6 * h, "{w} x {h}: the bars take {all:?}");
        assert!(all.right() > 0.6 * w && all.right() <= w, "{w} x {h}: {all:?}");
    }
    assert!(p::VIEW_MIN < 1.0);
    // a report's chart with many lying bars is taller, on the page and in the PDF alike
    assert_eq!(micro_parquet::report_studio::chart_tall(&data), 1.0);
    assert!(micro_parquet::report_studio::chart_tall(&bars(24)) > 1.5);
}

fn bars(n: usize) -> micro_parquet::charts::data::ChartData {
    use micro_parquet::charts::spec::{ChartSpec, StylePreset};
    use micro_parquet::charts::visual as vis;
    use polars::prelude::{IntoLazy, NamedFrom, Series};
    let df = DataFrame::new(vec![Series::new("Branch".into(), (0..n).map(|i| format!("Branch {i}")).collect::<Vec<_>>()), Series::new("Balance".into(), (0..n).map(|i| 100.0 + i as f64).collect::<Vec<_>>())]).expect("df");
    let mut spec = ChartSpec { category: "Branch".into(), value: Some("Balance".into()), top_n: 50, style: Some(StylePreset::default()), ..Default::default() };
    vis::set_type(&mut spec, vis::VisualType::Bar, None).expect("bars");
    micro_parquet::charts::calc::compute(df.lazy(), &spec).expect("the chart is calculated")
}

/// Adds a narrow, tall card of lying bars to the page.
fn bar_card(r: &mut Rig) {
    use micro_parquet::dashboard::DashItem;
    r.app.active_tab = 0;
    r.app.activate_panel6(Panel6::Data);
    r.app.set_side_tab_visible(crate::ui::steps::RightTab::Chart, true);
    r.draw(6);
    r.app.chart_open_as_chart_tab();
    crate::ui::tests::settle(&mut r.app);
    r.app.activate_panel6(Panel6::DashboardStudio);
    r.app.ws.view = micro_parquet::workspace::View::Dashboard;
    r.draw(3);
    let chart = r.app.tabs.iter().find(|t| r.app.chart_tabs.contains_key(&t.id)).map(|t| t.id).expect("a chart tab");
    let mut spec = r.app.visual_spec(chart).expect("its spec");
    micro_parquet::charts::visual::set_type(&mut spec, micro_parquet::charts::visual::VisualType::Bar, None).expect("bars");
    r.app.visual_put_spec(chart, spec);
    let key = r.app.model_ensure_key(chart);
    let mut d = r.app.project.dashboard.clone().expect("d");
    d.pages[0].items.push(DashItem { id: "c1".into(), kind: DashItemKind::Chart(key), span: Some(CardSpan { cols: 4, height: 400 }), ..Default::default() });
    r.app.project.dashboard = Some(d);
    r.app.dashboard_ui.last_tick_fp = None;
    for _ in 0..200 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
        r.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
        if r.app.dashboard_ui.items.get("c1").is_some_and(|v| v.data.is_some() && v.pending.is_none()) {
            break;
        }
    }
}

#[test]
fn u3_write_the_pictures() {
    if std::env::var("V6U3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V6U3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-u3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("u3_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let (mut r, _) = rig("u3_shots", dark);
        let teal = Ink::parse("#0F766E");
        let format = |r: &mut Rig, block: usize, sel: (usize, usize), edits: &[FormatEdit]| {
            select(r, block);
            for e in edits {
                r.app.shell6.report_text.sel = sel;
                r.app.report_act_for_test(RepAct::Format(*e));
            }
            r.draw(3);
        };
        format(&mut r, 0, (0, 0), &[FormatEdit::Font(Some(TextFont::Caladea)), FormatEdit::Colour(teal), FormatEdit::Align(ParaAlign::Centre)]);
        format(&mut r, 1, (0, 35), &[FormatEdit::Bold]);
        let at = |w: &str| NOTE.find(w).map_or((0, 0), |i| (i, i + w.len()));
        format(&mut r, 1, at("Term deposits"), &[FormatEdit::Underline, FormatEdit::Italic]);
        format(&mut r, 1, at("cost of funds"), &[FormatEdit::Highlight(Ink::parse("#FEF08A")), FormatEdit::Size(Some(14))]);
        format(&mut r, 2, (0, 59), &[FormatEdit::List(ListKind::Numbers), FormatEdit::Font(Some(TextFont::LiberationSerif))]);
        format(&mut r, 4, (0, 7), &[FormatEdit::Bold]);
        select(&mut r, 1);
        shot(&mut r, "report-format");
        press(&mut r, words::COLOUR);
        shot(&mut r, "report-colours");
        press(&mut r, words::COLOUR);
        // a smaller window: the bar takes a row of its own
        let wide = r.input.screen_rect;
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1024.0, 640.0)));
        shot(&mut r, "report-narrow");
        r.input.screen_rect = wide;
        if !dark {
            let (doc, live, _) = r.app.report_document().expect("the document");
            micro_parquet::report_studio::export_report_pdf(&doc, &live, &out_dir.join("report.pdf")).expect("the pdf");
        }
        let (mut r, _) = dashboard("u3_dash", dark);
        bar_card(&mut r);
        shot(&mut r, "dashboard-kpi");
    }
    let _ = TextFonts::new();
}
