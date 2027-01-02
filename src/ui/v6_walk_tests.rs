//! The release check: the app is driven as a person drives it, by pressing what is written on the screen, from a plain-text list
//! of actions. `v6_walk_the_whole_path` and `v6_walk_three_dates` run those kept in `tests/walk/`; `WALK=<file>` runs any other (pictures: `WALK_OUT`).

use crate::ui::prelude::*;
use crate::ui::layout_tests::Painted;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{settle, temp_root};
use micro_parquet::jobs::JobQueue;
use micro_parquet::shell6::Panel6;
use std::path::{Path, PathBuf};

/// The app as a new user gets it (its own defaults, not the screen tests').
fn new_app(name: &str) -> MicroParquetApp {
    let root = temp_root(name);
    let paths = PortablePaths {
        macros_dir: root.join("macros"),
        schemas_dir: root.join("schemas"),
        curves_dir: root.join("curves"),
        buckets_file: root.join("buckets.json"),
        temp_dir: root.join("temp_scratch"),
        root_dir: root,
    };
    let mut app = MicroParquetApp::new(paths, egui::Context::default());
    app.jobs = JobQueue::inline();
    app
}

pub(super) struct Walk {
    pub r: Rig,
    vars: Vec<(String, String)>,
    pub out: PathBuf,
    log: bool,
}

const PAGES: [(&str, Panel6); 10] = [
    ("Home", Panel6::Home),
    ("Data", Panel6::Data),
    ("Model", Panel6::Model),
    ("Measures", Panel6::Measures),
    ("Pivots", Panel6::Pivots),
    ("Visuals", Panel6::Visuals),
    ("KPIs", Panel6::Kpis),
    ("Dashboard", Panel6::DashboardStudio),
    ("Report", Panel6::ReportStudio),
    ("Slides", Panel6::Slides),
];

impl Walk {
    pub fn new(name: &str, dark: bool, out: PathBuf) -> Walk {
        let mut app = new_app(name);
        app.dark_mode = dark;
        let root = app.paths.root_dir.clone();
        let _ = std::fs::create_dir_all(&root);
        let (ctx, input) = screen(1.0, 1920.0, 1040.0);
        theme::apply_ui_theme(&ctx, dark, 1.0);
        let mut r = Rig { app, ctx, input, what: name.to_string() };
        r.input.time = Some(1.0);
        r.draw(4);
        let vars = vec![("$T".to_string(), root.display().to_string()), ("$D".to_string(), format!("{}/tests/walk", env!("CARGO_MANIFEST_DIR")))];
        Walk { r, vars, out, log: std::env::var("WALK_LOG").is_ok() }
    }

    fn idle(&mut self) -> Painted {
        for _ in 0..1500 {
            self.r.input.time = Some(self.r.input.time.unwrap_or(0.0) + 0.05);
            self.r.draw(1);
            if !self.r.app.jobs.any_busy() && !self.r.app.project.saving {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        self.r.draw(4)
    }

    /// The texts on the screen, in the order they were painted (what is on top comes last).
    fn boxes(&mut self) -> Vec<(String, egui::Rect)> {
        let win = self.r.input.screen_rect.unwrap_or(egui::Rect::EVERYTHING);
        self.r.draw(1).boxes.into_iter().filter(|(t, b)| !t.trim().is_empty() && win.contains(b.center())).collect()
    }

    fn at(&mut self, what: &str) -> Result<egui::Pos2, String> {
        if let Some(xy) = what.strip_prefix('@') {
            let v: Vec<f32> = xy.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            return match v[..] {
                [x, y] => Ok(egui::pos2(x, y)),
                _ => Err(format!("bad place {what}")),
            };
        }
        let (text, nth) = match what.rsplit_once('#') {
            Some((t, n)) if n.parse::<usize>().is_ok() => (t, n.parse::<usize>().ok()),
            _ => (what, None),
        };
        let all = self.boxes();
        let plain = |s: &str| s.trim_start_matches(|c: char| !c.is_ascii() || c == ' ').trim().to_string();
        for same in [&(|a: &str, b: &str| a == b) as &dyn Fn(&str, &str) -> bool, &|a: &str, b: &str| plain(a) == plain(b) && !plain(b).is_empty(), &|a: &str, b: &str| a.contains(b)] {
            let hits: Vec<_> = all.iter().filter(|(t, _)| same(t, text)).collect();
            if let Some(h) = match nth {
                Some(n) => hits.get(n),
                None => hits.last(),
            } {
                return Ok(h.1.center());
            }
        }
        let mut names: Vec<String> = all.into_iter().map(|(t, _)| t).collect();
        names.dedup();
        Err(format!("'{what}' is not on the screen: {names:?}"))
    }

    fn press(&mut self, at: egui::Pos2, button: egui::PointerButton, times: usize) {
        self.r.input.time = Some(self.r.input.time.unwrap_or(0.0) + 1.0);
        self.r.step(vec![egui::Event::PointerMoved(at)]);
        self.r.draw(2);
        for _ in 0..times {
            for pressed in [true, false] {
                self.r.step(vec![egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE }]);
            }
        }
        self.r.input.time = Some(self.r.input.time.unwrap_or(0.0) + 1.0);
        self.idle();
    }

    /// A click at a place (for a thing with no text of its own to tap).
    pub fn click(&mut self, at: egui::Pos2) {
        self.press(at, egui::PointerButton::Primary, 1);
    }

    /// Everything that can be pressed now: the text written on it (or its place), the first one painted first.
    pub fn pressable(&mut self) -> Vec<(String, egui::Rect)> {
        let texts = self.boxes();
        let win = self.r.input.screen_rect.unwrap_or(egui::Rect::EVERYTHING);
        let mut v: Vec<(String, egui::Rect)> = Vec::new();
        self.r.ctx.viewport(|vp| {
            for (_, ws) in vp.prev_pass.widgets.layers() {
                for w in ws.iter().filter(|w| w.sense.senses_click() && w.visible && w.interact_rect.is_positive() && win.contains(w.interact_rect.center())) {
                    let name: Vec<String> = texts.iter().filter(|(_, b)| w.interact_rect.contains(b.center())).map(|(t, _)| t.clone()).take(4).collect();
                    let at = w.interact_rect;
                    if !v.iter().any(|(_, x)| x.center().distance(at.center()) < 2.0) {
                        v.push((format!("{}{}", name.join(" | "), if w.enabled { "" } else { " [off]" }), at));
                    }
                }
            }
        });
        v
    }

    pub fn run(&mut self, script: &str) -> Result<(), String> {
        for (n, line) in script.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            // "pv:" and "mp:" lines are for one edition only (Pivotry writes plain numbers, MicroParquet Crore)
            let line = match line.split_once(": ") {
                Some(("pv", rest)) if !micro_parquet::edition::HAS_BANKING => rest,
                Some(("mp", rest)) if micro_parquet::edition::HAS_BANKING => rest,
                Some(("pv" | "mp", _)) => continue,
                _ => line,
            };
            let mut line = line.to_string();
            for (k, v) in &self.vars {
                line = line.replace(k.as_str(), v);
            }
            let (cmd, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
            self.act(cmd, arg.trim()).map_err(|e| format!("line {} '{line}': {e} [status: {}]", n + 1, self.r.app.status_message))?;
            if self.log {
                println!("{line}  -> {}", self.r.app.status_message);
            }
        }
        Ok(())
    }

    pub fn act(&mut self, cmd: &str, arg: &str) -> Result<(), String> {
        use egui::PointerButton::{Primary, Secondary};
        match cmd {
            "pick" => self.r.app.test_pick = Some(arg.into()),
            "project" => self.r.app.project.test_pick = Some(arg.into()),
            "tap" | "double" | "right" => {
                let at = self.at(arg)?;
                self.press(at, if cmd == "right" { Secondary } else { Primary }, if cmd == "double" { 2 } else { 1 });
            }
            "hover" => {
                let at = self.at(arg)?;
                self.r.step(vec![egui::Event::PointerMoved(at)]);
                self.idle();
            }
            "drag" => {
                let (a, b) = arg.split_once(" => ").ok_or("drag needs 'from => to'")?;
                let (a, b) = (self.at(a)?, self.at(b)?);
                let btn = |pos, pressed| egui::Event::PointerButton { pos, button: Primary, pressed, modifiers: egui::Modifiers::NONE };
                self.r.step(vec![egui::Event::PointerMoved(a)]);
                self.r.step(vec![btn(a, true)]);
                for k in 1..=8 {
                    self.r.step(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 8.0))]); // pointer travel, not a size
                }
                self.r.step(vec![btn(b, false)]);
                self.idle();
            }
            "type" => {
                self.r.step(vec![egui::Event::Text(arg.to_string())]);
                self.idle();
            }
            "key" => {
                let mut m = egui::Modifiers::NONE;
                let mut key = None;
                for p in arg.split('+') {
                    match p {
                        "ctrl" => m = m | egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
                        "shift" => m |= egui::Modifiers::SHIFT,
                        k => key = egui::Key::from_name(k),
                    }
                }
                let key = key.ok_or_else(|| format!("no key {arg}"))?;
                self.r.step(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: m }]);
                self.r.step(vec![egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: m }]);
                self.idle();
            }
            "scroll" => {
                let (at, by) = arg.rsplit_once(' ').ok_or("scroll needs a place and an amount")?;
                let at = self.at(at)?;
                let y: f32 = by.parse().map_err(|_| "bad amount")?;
                self.r.step(vec![egui::Event::PointerMoved(at)]);
                self.r.step(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, y), phase: egui::TouchPhase::Move, modifiers: egui::Modifiers::NONE, source: egui::MouseWheelSource::Wheel }]);
                self.r.draw(20);
                self.idle();
            }
            "page" => {
                let p = PAGES.iter().find(|(n, _)| *n == arg).ok_or("no such page")?.1;
                self.r.app.activate_panel6(p);
                self.idle();
            }
            // a menu command by its name in the code: opens any window without hunting for its menu
            "cmd" => {
                let c = micro_parquet::commands::COMMANDS.iter().find(|c| format!("{:?}", c.id) == arg).ok_or("no such command")?;
                let ctx = self.r.ctx.clone();
                self.r.app.run_command(&ctx, c.id);
                self.idle();
                // a window fades in
                self.r.input.time = Some(self.r.input.time.unwrap_or(0.0) + 1.0);
                self.idle();
            }
            "wait" => {
                std::thread::sleep(std::time::Duration::from_millis(arg.parse().unwrap_or(200)));
                self.idle();
            }
            "see" => {
                let all = self.boxes();
                if !all.iter().any(|(t, _)| t.contains(arg)) {
                    return Err(format!("not shown: {:?}", all.iter().map(|(t, _)| t).collect::<Vec<_>>()));
                }
            }
            "nosee" => {
                if let Some((t, _)) = self.boxes().into_iter().find(|(t, _)| t.contains(arg)) {
                    return Err(format!("is shown: {t}"));
                }
            }
            "status" => {
                if !self.r.app.status_message.contains(arg) {
                    return Err("another message".into());
                }
            }
            "file" => {
                let len = std::fs::metadata(arg).map_err(|e| e.to_string())?.len();
                if len < 500 {
                    return Err(format!("only {len} bytes"));
                }
            }
            "export" => match self.r.app.dashboard_ui.export.as_mut() {
                Some(open) => open.path = Some(arg.into()),
                None => self.r.app.dashboard_ui.export_tab_path = Some(arg.into()),
            },
            "report" => {
                let m = self.r.app.export_report_design(Path::new(arg)).map_err(|e| format!("{e:#}"))?;
                self.r.app.status_message = m;
            }
            "restart" => {
                settle(&mut self.r.app);
                let paths = self.r.app.paths.clone();
                let dark = self.r.app.dark_mode;
                let mut app = MicroParquetApp::new(paths, egui::Context::default());
                app.jobs = JobQueue::inline();
                app.dark_mode = dark;
                let (ctx, input) = screen(1.0, 1920.0, 1040.0);
                theme::apply_ui_theme(&ctx, dark, 1.0);
                self.r = Rig { app, ctx, input, what: self.r.what.clone() };
                self.r.input.time = Some(1.0);
                self.idle();
            }
            "shot" => {
                let _ = std::fs::create_dir_all(&self.out);
                let f = self.out.join(format!("{arg}.png"));
                super::v6_d6_tests::write_png(&mut self.r, &f);
            }
            "dump" => {
                for (t, b) in self.boxes() {
                    println!("  [{:.0},{:.0}] {t:?}", b.center().x, b.center().y);
                }
            }
            "buttons" => {
                for (t, b) in self.pressable() {
                    println!("  <{:.0},{:.0}> {t}", b.center().x, b.center().y);
                }
            }
            _ => return Err("unknown action".into()),
        }
        Ok(())
    }
}

/// `WALK=<file>` runs that list of actions; `WALK_LOG=1` prints each with the status bar's words; `WALK_DARK=1` in the dark theme.
#[test]
fn v6_walk_a_script() {
    let Ok(f) = std::env::var("WALK") else { return };
    let out = std::env::var("WALK_OUT").unwrap_or_else(|_| "target/walk".into());
    let name = format!("walk_{}", std::process::id());
    let mut w = Walk::new(&name, std::env::var("WALK_DARK").is_ok(), out.into());
    if let Err(e) = w.run(&std::fs::read_to_string(&f).expect("the script")) {
        let _ = w.act("shot", "failed");
        panic!("{e}");
    }
    let _ = std::fs::remove_dir_all(&w.r.app.paths.root_dir);
}

fn walk_kept(name: &str) {
    let mut w = Walk::new(&format!("walk_{name}_{}", std::process::id()), false, "target/walk".into());
    let script = std::fs::read_to_string(format!("{}/tests/walk/{name}.txt", env!("CARGO_MANIFEST_DIR"))).expect("the script");
    if let Err(e) = w.run(&script) {
        panic!("{e}");
    }
    let _ = std::fs::remove_dir_all(&w.r.app.paths.root_dir);
}

#[test]
fn v6_walk_the_whole_path() {
    walk_kept("whole_path");
}

#[test]
fn v6_walk_three_dates() {
    walk_kept("three_dates");
}
