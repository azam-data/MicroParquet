//! Turns the made-up requests of `training/make.py` into the conversations a model is trained on. Every answer is run by the app
//! first: one that does not run, does nothing, or disagrees with its second way of doing the same is dropped. A request of the
//! trial never becomes an example.

use crate::chat::{look_up, refused, system, tools, used, Told};
use crate::grade::difference;
use crate::tables;
use crate::tasks::{Rows, Task};
use crate::world::{cell, Outcome, Pages, World};
use anyhow::{bail, Context};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::io::Write;
use std::path::Path;

#[derive(Deserialize)]
struct Request {
    world: String,
    table: String,
    area: String,
    ask: String,
    before: String,
    answer: String,
    /// The same result by a query, "" when there is none.
    same: String,
    /// Commands with one mistake, "" for none.
    wrong: String,
    /// What to ask the person when there is no answer.
    question: String,
    how: String,
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// A request with only its words left, for comparing.
fn words(ask: &str) -> String {
    ask.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && *w != "please").collect::<Vec<_>>().join(" ")
}

fn open_world(folder: &Path, name: &str, temp: &Path) -> anyhow::Result<World> {
    let dir = folder.join("worlds").join(name);
    let text: Vec<String> = serde_json::from_str(&std::fs::read_to_string(dir.join("text_columns.json"))?)?;
    let mut list: Vec<(&'static str, String)> = Vec::new();
    for f in std::fs::read_dir(&dir).with_context(|| format!("{} could not be opened.", dir.display()))? {
        let path = f?.path();
        if path.extension().is_some_and(|e| e == "csv") {
            list.push((leak(&path.file_stem().unwrap_or_default().to_string_lossy()), std::fs::read_to_string(&path)?));
        }
    }
    list.sort();
    let as_text: Vec<&str> = text.iter().map(String::as_str).collect();
    let mut world = World::new(&temp.join(name), |d| tables::make(d, &list, &as_text))?;
    world.values_checked = true;
    Ok(world)
}

fn call(id: usize, name: &str, args: Value) -> Value {
    json!({"role": "assistant", "content": "", "learn": true, "tool_calls": [{"type": "function", "id": format!("call{id}"), "function": {"name": name, "arguments": args}}]})
}

/// Whether the commands did something: other rows, another order, or another page.
fn does_something(world: &World, table: &str, start: &Pages, got: &Outcome) -> anyhow::Result<bool> {
    if got.pages != *start || !got.checks.is_empty() {
        return Ok(true);
    }
    if got.frame.height() == 0 {
        return Ok(false);
    }
    let old = world.frame(table)?;
    if old.shape() != got.frame.shape() || old.get_column_names() != got.frame.get_column_names() || old.dtypes() != got.frame.dtypes() {
        return Ok(true);
    }
    for (a, b) in old.get_columns().iter().zip(got.frame.get_columns()) {
        for i in 0..a.len() {
            if cell(&a.get(i)?) != cell(&b.get(i)?) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The conversation of one request, or why it can't be used.
fn conversation(world: &World, x: &Request) -> anyhow::Result<Vec<Value>> {
    let mut m = vec![json!({"role": "system", "content": system(world, &x.table, &x.before, Told::Values)?}), json!({"role": "user", "content": x.ask})];
    if x.answer.is_empty() {
        m.push(call(1, "ask_user", json!({"question": x.question})));
        return Ok(m);
    }
    let start = if x.before.is_empty() { Pages::default() } else { world.submit(&x.table, &Pages::default(), &x.before)?.pages };
    let got = world.submit(&x.table, &start, &x.answer)?;
    if !does_something(world, &x.table, &start, &got)? {
        bail!("it does nothing");
    }
    if !x.same.is_empty() {
        let task = Task { id: 0, area: "", table: leak(&x.table), ask: "", before: "", answer: "", rows: match x.how.as_str() { "rows" => Rows::InOrder, "cols" => Rows::ColumnsInOrder, _ => Rows::Any } };
        if let Some(d) = difference(world, &task, &world.submit(&x.table, &start, &x.same)?, &got)? {
            bail!("the query gives another result: {d}");
        }
    }
    let mut read = used(&x.answer);
    m.push(call(1, "look_up", json!({"commands": read})));
    m.push(json!({"role": "tool", "tool_call_id": "call1", "content": look_up(&read)}));
    if !x.wrong.is_empty() {
        if let Err(e) = world.submit(&x.table, &start, &x.wrong) {
            let mut c = call(2, "submit", json!({"commands": x.wrong}));
            // the mistake is shown, not taught
            c["learn"] = json!(false);
            m.push(c);
            m.push(json!({"role": "tool", "tool_call_id": "call2", "content": refused(&format!("{e:#}"), &x.wrong, &mut read)}));
        }
    }
    m.push(call(3, "submit", json!({"commands": x.answer})));
    Ok(m)
}

/// Reads `requests.jsonl` in `folder` and writes `lessons.jsonl` and `tools.json` next to it. `trial` holds the requests of the trial.
pub fn write(folder: &Path, trial: &[&str]) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(folder.join("requests.jsonl")).context("requests.jsonl could not be read. Run training/make.py first.")?;
    let kept_away: HashSet<String> = trial.iter().map(|a| words(a)).collect();
    let temp = std::env::temp_dir().join(format!("model-lessons-{}", std::process::id()));
    let mut requests = Vec::new();
    for (i, l) in text.lines().enumerate() {
        requests.push(serde_json::from_str::<Request>(l).with_context(|| format!("Line {} of requests.jsonl", i + 1))?);
    }
    let mut worlds: BTreeMap<&str, World> = BTreeMap::new();
    for x in &requests {
        if !worlds.contains_key(x.world.as_str()) {
            worlds.insert(&x.world, open_world(folder, &x.world, &temp)?);
        }
    }
    let mut out = std::io::BufWriter::new(std::fs::File::create(folder.join("lessons.jsonl"))?);
    let mut dropped = std::io::BufWriter::new(std::fs::File::create(folder.join("dropped.txt"))?);
    let (mut areas, mut lost): (BTreeMap<&str, usize>, usize) = (BTreeMap::new(), 0);
    for x in &requests {
        let Some(world) = worlds.get(x.world.as_str()) else { continue };
        let made = if kept_away.contains(&words(&x.ask)) { Err(anyhow::anyhow!("it is a request of the trial")) } else { conversation(world, x) };
        match made {
            Ok(messages) => {
                *areas.entry(&x.area).or_default() += 1;
                writeln!(out, "{}", json!({"area": x.area, "messages": messages}))?;
            }
            Err(e) => {
                lost += 1;
                writeln!(dropped, "{} | {} | {}\n    {}\n    {}", x.area, x.world, x.ask, x.answer.replace('\n', "\n    "), format!("{e:#}").replace('\n', " "))?;
            }
        }
    }
    std::fs::write(folder.join("tools.json"), tools().to_string())?;
    let _ = std::fs::remove_dir_all(&temp);
    println!("{} examples, {lost} dropped (see dropped.txt).", areas.values().sum::<usize>());
    for (a, n) in &areas {
        println!("  {a}: {n}");
    }
    Ok(())
}
