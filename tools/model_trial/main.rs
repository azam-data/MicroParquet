//! The local-model trial (session 1 of the plan): 250 made-up requests put to a small model, graded by the app's own
//! reader and engine, and the examples the model is trained on. A tool for the trial only: it is not part of either app. How to run it: tools/model_trial/README.md.

mod chat;
mod forgive;
mod grade;
mod guard;
mod lessons;
mod report;
mod tables;
mod tasks;
mod unseen;
mod world;

use anyhow::{bail, Context};
use chat::{Record, Told};
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use tasks::Task;
use world::{Pages, World};

const USAGE: &str = "model_trial check
model_trial run <folder> <port> <model name> <all|short|values|steady|checked> <every|unseen> [how many requests]
model_trial lessons <folder>
model_trial report <folder>";

/// How the model is asked: what it is told, how much chance is left in its words, and whether a filter value the column does not
/// have is refused.
struct Way {
    told: Told,
    chance: f64,
    values_checked: bool,
}

/// The requests that share one set of tables.
struct Part {
    world: World,
    tasks: Vec<Task>,
}

/// The made-up tables go in this computer's temporary folder: the results folder may be a slow online drive.
fn load() -> anyhow::Result<Vec<Part>> {
    let dir = std::env::temp_dir().join(format!("model-trial-{}", std::process::id()));
    let total = |w: &World, table: &str, column: &str| -> anyhow::Result<String> {
        let sum = w.frame(table)?.column(column)?.f64()?.into_iter().flatten().reduce(|a, b| a + b).with_context(|| format!("{column} has no total."))?;
        Ok(format!("{sum:.2}"))
    };
    let trial = World::new(&dir.join("trial"), tables::trial)?;
    let unseen = World::new(&dir.join("unseen"), tables::unseen)?;
    let (a, b) = (total(&trial, "Accounts", "Balance")?, total(&unseen, "Loans", "Outstanding")?);
    Ok(vec![Part { world: trial, tasks: tasks::trial(&a) }, Part { world: unseen, tasks: tasks::unseen(&b) }])
}

/// Every right answer runs and is graded right; no answer passes for another request on the same table.
fn check() -> anyhow::Result<()> {
    let mut bad = 0;
    for Part { world, tasks } in &load()? {
        let mut done = Vec::new();
        for t in tasks {
            let run = || -> anyhow::Result<_> {
                let start = if t.before.is_empty() { Pages::default() } else { world.submit(t.table, &Pages::default(), t.before)?.pages };
                Ok(if t.answer.is_empty() { None } else { Some(world.submit(t.table, &start, t.answer)?) })
            };
            match run() {
                Ok(Some(o)) => done.push((t, o)),
                Ok(None) => {}
                Err(e) => {
                    bad += 1;
                    println!("{} {}: the right answer does not run: {e:#}", t.id, t.ask);
                }
            }
        }
        for (t, want) in &done {
            for (o, got) in done.iter().filter(|(o, _)| o.table == t.table && o.before == t.before) {
                let d = grade::difference(world, t, got, want)?;
                if (o.id == t.id) != d.is_none() {
                    bad += 1;
                    println!("{} graded as the answer to {}: {}", o.id, t.id, d.unwrap_or_else(|| "right, but it is another request".into()));
                }
            }
        }
        if let Some(t) = tasks.first() {
            println!("{} requests, {} with a right answer, {} where it should ask. The model reads about {} characters first.", tasks.len(), done.len(), tasks.iter().filter(|t| t.answer.is_empty()).count(), chat::prompt_size(world, t, Told::All)?);
        }
    }
    for p in guard::problems().into_iter().chain(forgive::problems()) {
        bad += 1;
        println!("{p}");
    }
    if bad > 0 {
        bail!("{bad} problems in the trial itself.");
    }
    println!("The trial is sound.");
    Ok(())
}

pub fn read_records(path: &Path) -> anyhow::Result<Vec<Record>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("{} could not be read.", path.display()))?;
    // the last line may be cut short when a session ended while it was written: that request is asked again
    Ok(text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
}

/// Asks what is not answered yet, and saves each answer as soon as it is graded.
fn run(folder: &Path, port: u16, name: &str, way: Way, first: usize, most: usize) -> anyhow::Result<()> {
    let mut parts = load()?;
    parts.iter_mut().for_each(|p| p.world.values_checked = way.values_checked);
    let tasks: Vec<(&World, &Task)> = parts.iter().flat_map(|p| p.tasks.iter().map(|t| (&p.world, t))).filter(|(_, t)| t.id >= first).collect();
    let path = folder.join(format!("answers-{name}.jsonl"));
    let old = read_records(&path)?;
    let have: HashSet<usize> = old.iter().map(|r| r.id).collect();
    if !old.is_empty() {
        println!("{} answers are already saved; carrying on after them.", have.len());
    }
    // written again without a line that was cut short
    let mut text = String::new();
    for r in &old {
        text.push_str(&serde_json::to_string(r)?);
        text.push('\n');
    }
    std::fs::write(&path, text).with_context(|| format!("{} could not be written.", path.display()))?;
    let mut file = std::fs::OpenOptions::new().append(true).open(&path)?;
    // spread over the areas, so a short run still says something about each
    let step = 37;
    let order = (0..tasks.len()).map(|i| i * step % tasks.len());
    let left: Vec<&(&World, &Task)> = order.filter_map(|i| tasks.get(i)).take(most).filter(|(_, t)| !have.contains(&t.id)).collect();
    for (i, (world, t)) in left.iter().enumerate() {
        let r = chat::ask(world, port, t, way.told, way.chance)?;
        println!("{}/{}  {:<16} {:>5.1}s  {}", i + 1, left.len(), format!("{:?}", r.end), r.seconds, t.ask.chars().take(70).collect::<String>());
        writeln!(file, "{}", serde_json::to_string(&r)?)?;
        file.flush()?;
    }
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    if arg(0) == Some("check") {
        return check();
    }
    let folder = PathBuf::from(arg(1).with_context(|| USAGE)?);
    match arg(0) {
        Some("run") => {
            let port = arg(2).and_then(|p| p.parse().ok()).with_context(|| USAGE)?;
            let way = |told, chance, values_checked| Way { told, chance, values_checked };
            let way = match arg(4) {
                Some("all") => way(Told::All, chat::TEMPERATURE, false),
                Some("short") => way(Told::Short, chat::TEMPERATURE, false),
                Some("values") => way(Told::Values, chat::TEMPERATURE, false),
                Some("steady") => way(Told::Values, chat::STEADY, false),
                Some("checked") => way(Told::Values, chat::STEADY, true),
                _ => bail!("{USAGE}"),
            };
            let first = match arg(5) {
                Some("every") => 1,
                Some("unseen") => tasks::FIRST_UNSEEN,
                _ => bail!("{USAGE}"),
            };
            let most = match arg(6) {
                Some(n) => n.parse().context("How many requests must be a whole number.")?,
                None => usize::MAX,
            };
            run(&folder, port, arg(3).with_context(|| USAGE)?, way, first, most)
        }
        Some("lessons") => {
            let parts = load()?;
            let trial: Vec<&str> = parts.iter().flat_map(|p| p.tasks.iter().map(|t| t.ask)).collect();
            lessons::write(&folder, &trial)
        }
        Some("report") => report::write(&folder),
        _ => bail!("{USAGE}"),
    }
}
