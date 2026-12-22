//! v6 G3f: dashboard pictures and the report's logo as written commands, named by the file they are read from. A new or moved
//! file is read (PNG or JPEG, same size rules as the picker); an unchanged location keeps the picture the project has, even if the
//! file is gone; a missing file or one that is not a picture is refused in plain words; a page's pictures go with its page.

use micro_parquet::dashboard::{DashItem, DashItemKind, DashPage, Dashboard, ImageSpec, PageLayout};
use micro_parquet::report_studio::ReportDesign;
use micro_parquet::steps_lang::dashboard_cmds as dc;
use micro_parquet::steps_lang::pages::Names;
use micro_parquet::steps_lang::report_cmds as rc;
use micro_parquet::steps_lang::syntax;

fn names() -> Names {
    Names::new(vec![])
}

/// A fresh folder for one test.
fn folder(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mp_g3f_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    d
}

/// A small PNG written in `dir`; returns the file's location.
fn png(dir: &std::path::Path, file: &str, w: u32, h: u32) -> String {
    let p = dir.join(file);
    image::RgbImage::from_pixel(w, h, image::Rgb([30, 60, 200])).save(&p).expect("png written");
    p.to_string_lossy().to_string()
}

fn build(old: Option<&Dashboard>, text: &str) -> anyhow::Result<Dashboard> {
    let s = dc::read_state(&syntax::read_calls(text)?, &names())?;
    let mut n = 0;
    dc::build(old, &s, &names(), &mut |k| k.to_string(), &mut |p, _| {
        n += 1;
        format!("{p}{n}")
    })
}

fn quoted(path: &str) -> String {
    syntax::write_value(&serde_json::Value::String(path.to_string()))
}

#[test]
fn g3f_a_picture_card_is_read_from_its_file_written_back_by_it_and_kept_while_it_does_not_move() {
    let dir = folder("card");
    let f = png(&dir, "logo.png", 40, 20);
    let text = format!("Dashboard.Settings(\"Board\")\nDashboard.AddPage(\"Page 1\", layout = \"Columns\")\nDashboard.AddCard(\"Logo\", \"Page 1\", kind = \"Picture\", content = {{file = {}}})\n", quoted(&f));
    let d = build(None, &text).expect("built");
    let DashItemKind::Image(p) = &d.pages[0].items[0].kind else { panic!("{d:?}") };
    assert_eq!((p.w, p.h, p.file.as_str()), (40, 20, f.as_str()));
    // written back: the same lines, so the location is what the project keeps
    let s = dc::state_of(Some(&d), &names()).expect("state");
    assert_eq!(dc::write_state(&s, &names()).expect("written"), text);
    // the file is gone, but the line still names it: the picture the project has is kept, and the card's size can change
    std::fs::remove_file(&f).expect("removed");
    let sized = text.replace(&format!("{}}})", quoted(&f)), &format!("{}}}, span = {{cols = 6, height = 200}})", quoted(&f)));
    let d2 = build(Some(&d), &sized).expect("kept");
    assert_eq!(d2.pages[0].items[0].kind, d.pages[0].items[0].kind);
    assert_eq!(d2.pages[0].items[0].id, d.pages[0].items[0].id);
    assert_eq!(d2.pages[0].items[0].span.map(|s| s.cols), Some(6));
    // a new location is read: missing, not a picture
    let moved = text.replace(&quoted(&f), &quoted(&dir.join("gone.png").to_string_lossy()));
    let e = format!("{:#}", build(Some(&d), &moved).expect_err("missing"));
    assert!(e.contains("The card \"Logo\"") && e.contains("could not be read"), "{e}");
    let bad = dir.join("notes.png");
    std::fs::write(&bad, "not a picture").expect("written");
    let e = format!("{:#}", build(Some(&d), &text.replace(&quoted(&f), &quoted(&bad.to_string_lossy()))).expect_err("not a picture"));
    assert!(e.contains("is not a PNG or JPEG picture"), "{e}");
    // a new location that reads replaces the picture
    let g = png(&dir, "new.png", 10, 30);
    let d3 = build(Some(&d), &text.replace(&quoted(&f), &quoted(&g))).expect("read");
    let DashItemKind::Image(p3) = &d3.pages[0].items[0].kind else { panic!() };
    assert_eq!((p3.w, p3.h), (10, 30));
}

#[test]
fn g3f_deleting_a_page_takes_its_pictures_with_it() {
    let pic = DashItem { id: "i1".into(), kind: DashItemKind::Image(ImageSpec { name: "a.png".into(), file: "a.png".into(), ..Default::default() }), ..Default::default() };
    let d = Dashboard {
        id: "d1".into(),
        title: "Board".into(),
        pages: vec![DashPage { id: "p1".into(), title: "Keep".into(), layout: PageLayout::Columns, ..Default::default() }, DashPage { id: "p2".into(), title: "Gone".into(), layout: PageLayout::Columns, items: vec![pic], ..Default::default() }],
        ..Default::default()
    };
    let text = dc::write_state(&dc::state_of(Some(&d), &names()).expect("state"), &names()).expect("written");
    assert!(text.contains(r#"Dashboard.AddCard("Picture 1", "Gone", kind = "Picture", content = {file = "a.png"})"#), "{text}");
    let cut: String = text.lines().filter(|l| !l.contains("\"Gone\"")).map(|l| format!("{l}\n")).collect();
    let built = build(Some(&d), &cut).expect("the page and its picture go");
    assert_eq!(built.pages.len(), 1);
    assert!(built.pages[0].items.is_empty());
}

#[test]
fn g3f_the_report_logo_is_read_from_its_file_kept_while_unchanged_and_taken_off_by_none() {
    let dir = folder("logo");
    let f = png(&dir, "bank.jpg.png", 30, 30);
    let run = |old: Option<&ReportDesign>, line: &str| -> anyhow::Result<ReportDesign> {
        let s = rc::read_state(&syntax::read_calls(line)?, &names())?;
        rc::build(old, &s, &mut |k| k.to_string())
    };
    let line = format!("Report.Settings(\"Pack\", logo = {})", quoted(&f));
    let r = run(None, &line).expect("read");
    assert_eq!(r.logo.as_ref().map(|l| (l.w, l.file.clone())), Some((30, f.clone())));
    assert_eq!(rc::write_state(&rc::state_of(Some(&r)).expect("state"), &names()).expect("written").trim(), line);
    std::fs::remove_file(&f).expect("removed");
    assert_eq!(run(Some(&r), &line).expect("kept").logo, r.logo);
    let e = format!("{:#}", run(Some(&r), &line.replace("bank.jpg.png", "other.png")).expect_err("missing"));
    assert!(e.starts_with("The report's logo:") && e.contains("could not be read"), "{e}");
    assert!(run(Some(&r), "Report.Settings(\"Pack\")").expect("off").logo.is_none());
    // a single backslash (a Windows location typed as is) is refused with how to write it
    let e = format!("{:#}", syntax::read_calls(r#"Report.Settings("Pack", logo = "C:\Reports\logo.png")"#).expect_err("escape"));
    assert!(e.contains("A backslash is written twice"), "{e}");
}
