//! "Split into master tables" on the screen: the window opens from its button with the masters it recognised, "Split table" opens the
//! main table, the masters and the check and links them, a pivot by a master's name gives the full table's numbers, and "Sources and
//! next month" builds all of it again from December's file. `SPLIT_WRITE_SHOTS=1` writes the pictures to `target/v6-split-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::v6::split_tables::words as w;
use crate::ui::v6_walk_tests::Walk;
use micro_parquet::commands::CommandId;
use micro_parquet::project::load_project;

const HEAD: &str = "Branch ID,Branch Name,Branch Address,GL ID,GL Name,Customer ID,Customer Name,Balance\n";
/// B01 is written two ways: 'Motijheel' on two rows, 'Motijhil' on one.
const NOV: &str = "B01,Motijheel,Dhaka,1001,Term loan,C1,Rahim Traders,100.00
B01,Motijheel,Dhaka,1002,Demand loan,C2,Karim Mills,200.00
B01,Motijhil,Dhaka,1001,Term loan,C2,Karim Mills,300.00
B02,Agrabad,Chattogram,1002,Demand loan,C3,Padma Agro,400.00
";
const DEC: &str = "B01,Motijheel,Dhaka,1001,Term loan,C1,Rahim Traders,150.00
B02,Agrabad,Chattogram,1002,Demand loan,C3,Padma Agro,450.00
B03,Gulshan,Dhaka,1002,Demand loan,C4,Meghna Foods,1000.00
";

fn opened(name: &str, dark: bool) -> Walk {
    let mut k = Walk::new(&format!("split_{name}_{}", std::process::id()), dark, "target/v6-split-shots".into());
    let root = k.r.app.paths.root_dir.clone();
    std::fs::write(root.join("deposits_Nov-2026.csv"), format!("{HEAD}{NOV}")).expect("november");
    std::fs::write(root.join("deposits_Dec-2026.csv"), format!("{HEAD}{DEC}")).expect("december");
    go(&mut k, "pick $T/deposits_Nov-2026.csv\ntap CSV / Parquet\ntap Lock schema & open\npage Data");
    k
}

fn go(k: &mut Walk, script: &str) {
    k.run(script).unwrap_or_else(|e| panic!("{e}"));
}

fn titles(k: &Walk) -> Vec<String> {
    k.r.app.tabs.iter().map(|t| t.title.clone()).collect()
}

#[test]
fn split_opens_the_tables_links_them_and_next_month_builds_them_again() {
    let mut k = opened("whole", false);
    let root = k.r.app.paths.root_dir.clone();
    go(&mut k, "tap Split into masters…\nwait 300\nsee 4 rows become 2 with one row per ID\nsee Motijheel\nsee The links are kept in a project\nproject $T/Book.mpproj\ntap Save project as…\nwait 300\nnosee The links are kept in a project\ntap Split table\nwait 300");
    let full = k.r.app.tabs[0].title.clone();
    assert_eq!(titles(&k), [full.clone(), format!("{full} main"), "Branch master".into(), "GL master".into(), "Customer master".into(), "Split check".into()], "{}", k.r.app.status_message);
    assert_eq!(k.r.app.tabs.iter().map(|t| t.total_rows).collect::<Vec<_>>(), [4, 4, 2, 2, 3, 1]);
    assert_eq!(k.r.app.tabs[k.r.app.active_tab].title, format!("{full} main"), "the main table is in front");
    assert!(k.r.app.status_message.contains("3 linked master tables") && k.r.app.status_message.contains("1 line to look at"), "{}", k.r.app.status_message);
    let links = &k.r.app.project.model.links;
    assert_eq!(links.iter().map(|l| l.keys[0].data.as_str()).collect::<Vec<_>>(), ["Branch ID", "GL ID", "Customer ID"]);

    // a pivot of the main table by the linked name
    go(&mut k, "page Pivots\ntap + New Pivot\ntap Search fields…\ntype Branch Name\ndrag Branch Name => Drop field or click R…\ntap @1768,118\nkey A+ctrl\ntype Balance\ndrag Balance => Drop field or click V…\nwait 300");
    go(&mut k, "see Motijheel\nsee Agrabad\nnosee Motijhil");
    if std::env::var("SPLIT_LOOK").is_ok() {
        go(&mut k, "shot pivot\ndump");
    }

    // the project file keeps the split, and December's file builds all of it again
    let ctx = k.r.ctx.clone();
    k.r.app.run_command(&ctx, CommandId::ProjectSave);
    go(&mut k, "wait 300");
    let file = root.join("Book.mpproj");
    let saved = load_project(&file).expect("the project reads");
    let next = micro_parquet::next_month::rows(&saved, &root);
    assert_eq!(next.len(), 1, "one file, however many tables: {:?}", next.iter().map(|x| &x.now).collect::<Vec<_>>());
    k.r.app.run_command(&ctx, CommandId::ProjectNextMonth);
    go(&mut k, "wait 100");
    k.r.app.shell6.next_month.as_mut().expect("the page").rows[0].next = root.join("deposits_Dec-2026.csv").display().to_string();
    go(&mut k, &format!("wait 100\ntap {}\nwait 500", crate::ui::v6::sources::words::UPDATE));
    let of = |k: &Walk, t: &str| k.r.app.tabs.iter().find(|x| x.title == t).map(|x| x.total_rows);
    assert_eq!((of(&k, &format!("{full} main")), of(&k, "Branch master"), of(&k, "GL master"), of(&k, "Customer master"), of(&k, "Split check")), (Some(3), Some(3), Some(2), Some(3), Some(0)), "{}", k.r.app.status_message);
    assert_eq!(k.r.app.project.model.links.len(), 3, "still linked");
    go(&mut k, "page Pivots\nwait 300\nsee Gulshan");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn split_needs_a_project_and_a_file_that_can_be_read_again() {
    let mut k = opened("refused", false);
    go(&mut k, &format!("tap Split into masters…\nwait 200\nsee {}\ntap Split table", w::NEED_PROJECT));
    assert_eq!(k.r.app.tabs.len(), 1, "nothing opened");
    assert_eq!(k.r.app.active_tool, ActiveToolModal::SplitTables, "the window stays");
    let _ = std::fs::remove_dir_all(&k.r.app.paths.root_dir);
}

#[test]
fn split_write_shots() {
    if std::env::var("SPLIT_WRITE_SHOTS").is_err() {
        return;
    }
    for dark in [false, true] {
        let mut k = opened(if dark { "shot_d" } else { "shot" }, dark);
        let tail = format!("{}{}", micro_parquet::edition::EDITION_ID, if dark { "-dark" } else { "" });
        go(&mut k, &format!("shot data-{tail}\ntap Split into masters…\nproject $T/Book.mpproj\ntap Save project as…\nwait 300\nshot window-{tail}\ntap Split table\nwait 300\nshot split-{tail}\npage Model\nwait 300\nshot model-{tail}"));
        let _ = std::fs::remove_dir_all(&k.r.app.paths.root_dir);
    }
}
