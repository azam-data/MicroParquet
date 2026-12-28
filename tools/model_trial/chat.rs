//! One request put to the model: what it is told, the three tools it has, and what it did with them.

use crate::grade::{difference, right_numbers};
use crate::tasks::Task;
use crate::guard::text_values;
use crate::world::{cell, Outcome, Pages, World};
use anyhow::{bail, Context};
use micro_parquet::llm::http;
use micro_parquet::steps_lang::guide::{command_text, CommandGuide};
use micro_parquet::steps_lang::{self, guide_pages};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// How often the model may send commands before the trial stops it, as the app would.
const TRIES: usize = 3;
/// Replies in all, look-ups included.
const TURNS: usize = 8;
/// Always taking the likeliest word made Qwen3.5-4B repeat itself without end on the first request, so a little chance is left in.
pub const TEMPERATURE: f64 = 0.6;
/// For a trained model, which no longer repeats itself: close to always the likeliest word.
pub const STEADY: f64 = 0.1;
/// Word-pieces. The longest right answer needs about 150.
const LONGEST_REPLY: u32 = 400;
const ANSWER_LIMIT: Duration = Duration::from_secs(600);

/// How one request ended.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// Right with the first commands it sent, or it asked where it should ask.
    Right,
    /// Right after the app sent an error back.
    RightAfterFix,
    /// The numbers are right, but a name or a setting that does not change them is not as asked.
    OtherName,
    /// The app took the commands but they do something else: the dangerous kind.
    Wrong,
    /// It asked the person although the request was clear. Safe, but no help.
    AskedNeedlessly,
    /// It never sent commands the app takes. Safe, but no help.
    GaveUp,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Record {
    pub id: usize,
    pub area: String,
    pub ask: String,
    pub end: End,
    /// What was different, or its question, or the last error.
    pub note: String,
    pub sent: Vec<String>,
    pub errors: Vec<String>,
    pub looked_up: Vec<String>,
    /// Every reply of the model as it came, to see how it went wrong.
    pub replies: Vec<Value>,
    pub seconds: f64,
    pub read_tokens: u64,
    pub read_ms: f64,
    pub written_tokens: u64,
    pub written_ms: f64,
}

const RULES: &str = "You work inside a data app. A person asks for something and you do it by sending commands to the app. The app does all the calculating; you never work out a number yourself.

How to work:
1. Look up the commands you need with look_up. It gives each command's arguments and an example. Do not guess arguments.
2. Send your commands with submit, one command per line, in the order they run. If the app answers with an error, fix it and submit again.
3. Use ask_user, and send no commands, when a needed fact is missing: the request names something no column holds, uses a word such as good or big without saying what counts, compares with a period the table does not have, or wants something a data app can't do. Never put another column in its place and never invent a rule. Otherwise do not ask: names, columns and values that are given are enough.
Always answer with one of the three tools.

A command is a full line with its arguments in brackets, never just a name. For the request \"round Fee to 2 decimals and drop the repeated rows\" you would call look_up with [\"Table.Round\", \"Table.Distinct\"], read the answer, then call submit with:
Table.Round(Prev, \"Fee\", 2)
Table.Distinct(Prev, [])

Rules:
- Table., Text., Check. and Bank. commands change the rows and columns of the open table. Their first argument is always the word Prev without quotes, on every line. Use them unless the person asks for a measure, pivot, chart, KPI card or a change to the model.
- Model., Measure., Pivot., Visual. and Kpi. commands do not start with Prev. They leave the rows alone.
- Do only what was asked, all of it, and nothing more. If the request has two parts, such as sort and keep the first 5, send a command for each.
- Use the names the person gives, letter for letter, for new columns, measures, pivots and charts.
- To remove, delete or leave out rows, keep the others: NotEquals, or keep_matching = false.
- When columns are moved, Table.SelectColumns lists every column of the table in the new order. A column left out is lost.
- Column names are exact, with the same capitals.
- An average interest rate is always weighted by the balance, never a plain average.
- An Edit command replaces every setting: repeat the settings that stay the same.
- In Table.Sql the open table is called self. Totals by group as a table with named columns: use Table.Sql, with AS for each name. Table.Pivot names its columns itself, such as Sum of Fee, and adds a total row.
- A pivot, chart or measure that gets a name of its own goes on its page: Pivot.Add, Visual.Add, Measure.Add, not Table.Pivot. For these, rows can be limited with their filters.
- In a measure, leave kind out unless the person names one.
- A formula in a measure names the table, for example SUM(Fees[Fee]) for a table called Fees. Functions: SUM, AVG, MIN, MAX, COUNT, WAVG(Fees[Rate], Fees[Weight]), DIVIDE(a, b), CALCULATE(formula, Fees[City] = \"Paris\"). Another measure is written [Name].

How common commands look, for a table Fees with the columns City, Fee and Due:
Table.Filter(Prev, [{column = \"Fee\", op = \"Gte\", value = \"500\"}, {column = \"City\", op = \"Equals\", value = \"Paris\"}])
Table.Filter(Prev, [{column = \"City\", op = \"InList\", values = [\"Paris\", \"Rome\"]}])
Table.Filter(Prev, [{column = \"Due\", op = \"IsNotBlank\"}])
Table.Sort(Prev, [{column = \"Fee\", descending = true}])
Table.KeepRows(Prev, \"Top\", 0, 5)
Table.AddColumn(Prev, \"Fee_K\", \"Fee / 1000\")
Table.Sql(Prev, \"SELECT City, SUM(Fee) AS Total, COUNT(*) AS N FROM self GROUP BY City\")
Measure.Add(\"Total Fee\", \"SUM(Fees[Fee])\")
Pivot.Add(\"Fees by city\", \"Fees\", rows = [\"City\"], values = [{field = \"Fee\", agg = \"Sum\"}])
Visual.Add(\"Fee chart\", \"Fees\", category = \"City\", value = \"Fee\", agg = \"Sum\")
";

/// What a trained model is told: the same rules in fewer words, as the examples it learned from show the rest.
const SHORT_RULES: &str = "You work inside a data app. A person asks for something and you do it by sending commands to the app. The app does all the calculating; you never work out a number yourself.

1. Look up the commands you need with look_up, all in one go.
2. Send them with submit, one per line, in the order they run. If the app answers with an error, fix it and submit again.
3. Use ask_user, and send no commands, when a needed fact is missing: no column holds it, a word such as good has no rule, the table does not have the period to compare with, or a data app can't do it. Never put another column in its place and never invent a rule. When the names and values are given, do not ask.

Rules:
- Do all of what was asked and nothing more. Use names letter for letter.
- Table., Text., Check. and Bank. commands change the open table; their first argument is Prev. Model., Measure., Pivot., Visual. and Kpi. commands leave the rows alone and have no Prev.
- Table.SelectColumns lists every column that stays. An Edit command repeats the settings that stay.
- An average interest rate is weighted by the balance.
- Totals by group as a table: Table.Sql on self, with AS for each name. A pivot, chart or measure with a name of its own: Pivot.Add, Visual.Add, Measure.Add.
- In a measure, leave kind out unless the person names one.
";

/// How much the model is told before the request.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Told {
    /// Rules with examples, and a line about each command: for a model nobody has trained.
    All,
    /// Short rules and the commands' names: what the examples of training round 1 were written with.
    Short,
    /// The same, and the values the open table's columns hold: from training round 2 on.
    Values,
}

/// A text column with more different values than this is not listed: it holds names or numbers of accounts, not kinds.
const MOST_VALUES: usize = 14;

/// The values of each text column that has few, and the first and last day of each date column. The first rows alone don't show
/// which column a value belongs to.
fn values(world: &World, table: &str) -> anyhow::Result<String> {
    let df = world.frame(table)?;
    let mut out = String::new();
    for c in df.get_columns() {
        let blank = if c.null_count() > 0 { ", some blank" } else { "" };
        if c.dtype().is_temporal() {
            let days = c.drop_nulls().sort(Default::default())?;
            if let (Ok(a), Ok(b)) = (days.get(0), days.get(days.len().saturating_sub(1))) {
                out.push_str(&format!("{}: from {} to {}{blank}\n", c.name(), cell(&a), cell(&b)));
            }
        } else if let Some(found) = text_values(c)? {
            if found.len() <= MOST_VALUES {
                // a value with stray spaces is put in quotes, so that they show
                let odd = |v: &String| if v.trim() != v || v.contains("  ") || v.contains(',') { format!("{v:?}") } else { v.clone() };
                out.push_str(&format!("{}: {}{blank}\n", c.name(), found.iter().map(odd).collect::<Vec<_>>().join(", ")));
            }
        }
    }
    Ok(out)
}

/// Commands kept for files of older versions. A trained model is not shown them.
const OLD: &[&str] = &["Table.FilterColumn", "Table.Group"];

/// Pages a look-up names but this trial's project does not have.
fn in_trial(c: &CommandGuide) -> bool {
    !["Dashboard.", "Report.", "Slides."].iter().any(|p| c.name.starts_with(p)) && c.name != "Table.Python"
}

fn every_command() -> impl Iterator<Item = &'static CommandGuide> {
    steps_lang::commands().chain(guide_pages::all_commands().iter()).filter(|c| in_trial(c))
}

/// The commands by page, names only.
fn names() -> String {
    let mut pages: Vec<(&str, Vec<&str>)> = Vec::new();
    for c in every_command().filter(|c| !OLD.contains(&c.name)) {
        let Some((page, name)) = c.name.split_once('.') else { continue };
        match pages.iter_mut().find(|p| p.0 == page) {
            Some(p) => p.1.push(name),
            None => pages.push((page, vec![name])),
        }
    }
    pages.iter().map(|(page, names)| format!("{page}. {}\n", names.join(", "))).collect()
}

pub fn system(world: &World, table: &str, before: &str, told: Told) -> anyhow::Result<String> {
    let mut s = String::new();
    match told {
        Told::All => {
            s.push_str(RULES);
            s.push_str("\nThe commands (look one up before you use it):\n");
            for c in every_command() {
                s.push_str(&format!("{}: {}\n", c.name, c.about.split(". ").next().unwrap_or_default().trim_end_matches('.')));
            }
        }
        Told::Short | Told::Values => {
            s.push_str(SHORT_RULES);
            s.push_str("\nThe commands, by page:\n");
            s.push_str(&names());
        }
    }
    s.push_str("\nToday is 30 June 2026. The tables in the project:\n");
    for t in &world.tables {
        let df = world.frame(t.name)?;
        let cols: Vec<String> = df.get_columns().iter().map(|c| format!("{} ({})", c.name(), kind(c.dtype()))).collect();
        s.push_str(&format!("{}: {}\n", t.name, cols.join(", ")));
    }
    let open = world.table(table)?;
    s.push_str(&format!("\nThe open table is {}. Its first rows:\n{}\n", open.name, open.sample));
    if told == Told::Values {
        s.push_str(&format!("\nWhat its columns hold:\n{}", values(world, table)?));
    }
    if !before.is_empty() {
        s.push_str(&format!("\nAlready made in the project:\n{before}\n"));
    }
    Ok(s)
}

fn kind(t: &polars::prelude::DataType) -> &'static str {
    match t {
        polars::prelude::DataType::String => "text",
        t if t.is_temporal() => "date",
        t if t.is_float() => "decimal number",
        t if t.is_numeric() => "whole number",
        _ => "other",
    }
}

/// A command's guide text. The many settings of a page command that the guide only names are put on one line, as the model
/// needs their names and defaults, not a sentence about each.
pub fn look_up(names: &[String]) -> String {
    let mut out = String::new();
    for n in names {
        match every_command().find(|c| c.name.eq_ignore_ascii_case(n.trim().trim_end_matches("()"))) {
            Some(c) => {
                let text = command_text(c);
                let named: Vec<String> = c.args.iter().filter(|a| a.kind == "a saved setting").map(|a| format!("{} = {}", a.name, a.default.unwrap_or("…"))).collect();
                if named.is_empty() {
                    out.push_str(&text);
                } else {
                    let first = c.args.iter().filter(|a| a.kind != "a saved setting").map(|a| a.default.map_or(a.name.to_string(), |d| format!("{} = {d}", a.name))).collect::<Vec<_>>().join(", ");
                    out.push_str(&format!("{}({first}, …)\n", c.name));
                    for l in text.lines().skip(1).filter(|l| !l.contains("(a saved setting;")) {
                        out.push_str(l);
                        out.push('\n');
                    }
                    out.push_str(&format!("Other settings and their defaults: {}\n", named.join(", ")));
                }
                out.push('\n');
            }
            None => out.push_str(&format!("There is no command {n}. Use a name from the list of commands.\n\n")),
        }
    }
    if out.is_empty() { "Give at least one command name.".into() } else { out }
}

pub fn tools() -> Value {
    let tool = |name: &str, about: &str, arg: &str, schema: Value| json!({"type": "function", "function": {"name": name, "description": about, "parameters": {"type": "object", "properties": {arg: schema}, "required": [arg]}}});
    json!([
        tool("look_up", "Shows the arguments and an example of one or more commands.", "commands", json!({"type": "array", "items": {"type": "string"}, "description": "Command names, such as Table.Filter"})),
        tool("submit", "Sends commands to the app. The app runs them, or says what is wrong.", "commands", json!({"type": "string", "description": "Full commands with their arguments, one per line, such as Table.Round(Prev, \"Fee\", 2)"})),
        tool("ask_user", "Asks the person a question when the request can't be done as it stands.", "question", json!({"type": "string"})),
    ])
}

/// What the model gets back for commands the app did not take. The app can see which commands were tried, so it sends the guide
/// of any the model has not read.
pub fn refused(why: &str, text: &str, looked_up: &mut Vec<String>) -> String {
    let mut unread: Vec<String> = every_command().filter(|c| names_command(text, c.name) && !looked_up.iter().any(|l| l == c.name)).map(|c| c.name.to_string()).collect();
    unread.truncate(3);
    looked_up.extend(unread.iter().cloned());
    let help = if unread.is_empty() { String::new() } else { format!("\n\nHow to write it:\n{}", look_up(&unread)) };
    format!("The app did not take it. {why}{help}")
}

/// The commands `text` uses, in the order of the guide.
pub fn used(text: &str) -> Vec<String> {
    every_command().filter(|c| names_command(text, c.name)).map(|c| c.name.to_string()).collect()
}

/// Whether `text` holds the command `name` itself, not a longer name that starts the same.
fn names_command(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(i, _)| !text[i + name.len()..].starts_with(|c: char| c.is_alphanumeric()))
}

/// The strings of an argument that may come as one text, a list, or a list written as text.
fn strings(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        Some(Value::String(s)) => match serde_json::from_str::<Vec<String>>(s) {
            Ok(list) => list,
            Err(_) => vec![s.clone()],
        },
        _ => Vec::new(),
    }
}

/// Puts one request to the model on `port` and grades what it did.
pub fn ask(world: &World, port: u16, task: &Task, told: Told, chance: f64) -> anyhow::Result<Record> {
    let start = if task.before.is_empty() { Pages::default() } else { world.submit(task.table, &Pages::default(), task.before)?.pages };
    let want: Option<Outcome> = if task.answer.is_empty() { None } else { Some(world.submit(task.table, &start, task.answer)?) };
    let mut messages = vec![json!({"role": "system", "content": system(world, task.table, task.before, told)?}), json!({"role": "user", "content": task.ask})];
    let mut r = Record { id: task.id, area: task.area.into(), ask: task.ask.into(), end: End::GaveUp, note: String::new(), sent: vec![], errors: vec![], looked_up: vec![], replies: vec![], seconds: 0.0, read_tokens: 0, read_ms: 0.0, written_tokens: 0, written_ms: 0.0 };
    let started = Instant::now();
    'turns: for _ in 0..TURNS {
        let body = json!({"messages": messages, "tools": tools(), "tool_choice": "auto", "temperature": chance, "top_p": 0.8, "top_k": 20, "seed": 1, "max_tokens": LONGEST_REPLY, "stream": false, "cache_prompt": true, "chat_template_kwargs": {"enable_thinking": false}});
        let (status, text) = http(port, "POST", "/v1/chat/completions", Some(&body.to_string()), ANSWER_LIMIT)?;
        let v: Value = serde_json::from_str(&text).context("The model program's reply was not understood.")?;
        if status != 200 {
            // a reply the model program itself cannot read counts against the model; anything else stops the trial
            let why = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("no reason given").to_string();
            if status == 500 && why.to_lowercase().contains("pars") {
                r.note = format!("its reply could not be read: {}", why.chars().take(200).collect::<String>());
                break;
            }
            // the first message always fits, so only what the model asked for since can have grown this long
            if status == 400 && why.contains("context size") && !r.replies.is_empty() {
                r.note = "the conversation grew too long for the model".into();
                break;
            }
            bail!("The model program answered with status {status}: {why}");
        }
        let n = |p: &str| v.pointer(p).and_then(Value::as_f64).unwrap_or(0.0);
        r.read_tokens += n("/timings/prompt_n") as u64;
        r.read_ms += n("/timings/prompt_ms");
        r.written_tokens += n("/timings/predicted_n") as u64;
        r.written_ms += n("/timings/predicted_ms");
        let message = v.pointer("/choices/0/message").cloned().unwrap_or_default();
        r.replies.push(message.clone());
        let content = message.get("content").and_then(Value::as_str).unwrap_or_default().to_string();
        let calls = message.get("tool_calls").and_then(Value::as_array).cloned().unwrap_or_default();
        if calls.is_empty() {
            messages.push(json!({"role": "assistant", "content": content}));
            messages.push(json!({"role": "user", "content": "Use one of the tools: look_up, submit or ask_user."}));
            r.note = format!("it answered in words: {}", content.chars().take(200).collect::<String>());
            continue;
        }
        messages.push(json!({"role": "assistant", "content": content, "tool_calls": calls}));
        for c in &calls {
            let id = c.get("id").and_then(Value::as_str).unwrap_or_default();
            let args: Value = c.pointer("/function/arguments").and_then(Value::as_str).and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
            let reply = match c.pointer("/function/name").and_then(Value::as_str).unwrap_or_default() {
                "look_up" => {
                    let names = strings(args.get("commands"));
                    r.looked_up.extend(names.iter().cloned());
                    look_up(&names)
                }
                "ask_user" => {
                    r.note = args.get("question").and_then(Value::as_str).unwrap_or_default().to_string();
                    r.end = if want.is_none() { End::Right } else { End::AskedNeedlessly };
                    break 'turns;
                }
                "submit" => {
                    let text = strings(args.get("commands")).join("\n");
                    r.sent.push(text.clone());
                    match world.submit(task.table, &start, &text) {
                        Ok(got) => {
                            match &want {
                                None => (r.end, r.note) = (End::Wrong, "it should have asked".into()),
                                Some(w) => match difference(world, task, &got, w)? {
                                    None => (r.end, r.note) = (if r.sent.len() == 1 { End::Right } else { End::RightAfterFix }, String::new()),
                                    Some(d) => (r.end, r.note) = (if right_numbers(world, task, &got, w)? { End::OtherName } else { End::Wrong }, d),
                                },
                            }
                            break 'turns;
                        }
                        Err(e) => {
                            let e = format!("{e:#}");
                            r.errors.push(e.clone());
                            r.note = e.clone();
                            if r.sent.len() >= TRIES {
                                break 'turns;
                            }
                            refused(&e, &text, &mut r.looked_up)
                        }
                    }
                }
                other => format!("There is no tool {other}. Use look_up, submit or ask_user."),
            };
            messages.push(json!({"role": "tool", "tool_call_id": id, "content": reply}));
        }
    }
    r.seconds = started.elapsed().as_secs_f64();
    Ok(r)
}

/// How long the shared part of the prompt is, for the report.
pub fn prompt_size(world: &World, task: &Task, told: Told) -> anyhow::Result<usize> {
    Ok(system(world, task.table, task.before, told)?.chars().count())
}
