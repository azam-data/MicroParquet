//! The results as a short page: how many each model got right, and what went wrong.

use crate::chat::{End, Record};
use crate::read_records;
use crate::tasks::FIRST_UNSEEN;
use anyhow::Context;
use std::path::Path;

fn percent(n: usize, of: usize) -> String {
    if of == 0 { "-".into() } else { format!("{:.0}%", n as f64 * 100.0 / of as f64) }
}

fn is_right(r: &Record) -> bool {
    matches!(r.end, End::Right | End::RightAfterFix)
}

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

pub fn write(folder: &Path) -> anyhow::Result<()> {
    let mut models: Vec<(String, Vec<Record>)> = Vec::new();
    for f in std::fs::read_dir(folder).with_context(|| format!("{} could not be opened.", folder.display()))? {
        let path = f?.path();
        let file = path.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
        if let Some(name) = file.strip_prefix("answers-").and_then(|n| n.strip_suffix(".jsonl")) {
            models.push((name.to_string(), read_records(&path)?));
        }
    }
    models.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = String::from("# Trial results\n\nMade-up requests, graded by the app's own code. No model was trained on any of them. The app's side was improved from what went wrong in the earlier 150; nothing at all was tuned to the unseen 100.\n\n| | ");
    out.push_str(&models.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(" | "));
    out.push_str(&format!(" |\n|---|{}\n", "---:|".repeat(models.len())));
    let mut row = |title: &str, f: &dyn Fn(&[Record]) -> String| {
        out.push_str(&format!("| {title} | {} |\n", models.iter().map(|m| f(&m.1)).collect::<Vec<_>>().join(" | ")));
    };
    row("Requests answered", &|r| r.len().to_string());
    row("**Right in all**", &|r| format!("**{}**", percent(r.iter().filter(|x| is_right(x)).count(), r.len())));
    row("Right numbers, other name or setting", &|r| r.iter().filter(|x| x.end == End::OtherName).count().to_string());
    let part = |r: &[Record], unseen: bool, yes: &dyn Fn(&Record) -> bool| {
        let of: Vec<&Record> = r.iter().filter(|x| (x.id >= FIRST_UNSEEN) == unseen).collect();
        if of.is_empty() { "-".into() } else { format!("{} of {}", of.iter().filter(|x| yes(x)).count(), of.len()) }
    };
    let took_wrong = |x: &Record| x.end == End::Wrong;
    row("**Unseen requests: right**", &|r| part(r, true, &is_right));
    row("**Unseen requests: wrong, and the app took it**", &|r| part(r, true, &took_wrong));
    row("Earlier requests: right", &|r| part(r, false, &is_right));
    row("Earlier requests: wrong, and the app took it", &|r| part(r, false, &took_wrong));
    let ends = [("Right the first time", End::Right), ("Right after the app sent an error", End::RightAfterFix), ("Wrong, and the app took it", End::Wrong), ("Asked when it need not", End::AskedNeedlessly), ("Gave up (nothing changed)", End::GaveUp)];
    for (title, end) in ends {
        row(title, &|r| r.iter().filter(|x| x.end == end).count().to_string());
    }
    row("Usual seconds for one request", &|r| format!("{:.1}", middle(r.iter().map(|x| x.seconds).collect())));
    row("Word-pieces written a second", &|r| {
        let ms: f64 = r.iter().map(|x| x.written_ms).sum();
        if ms > 0.0 { format!("{:.0}", r.iter().map(|x| x.written_tokens).sum::<u64>() as f64 * 1000.0 / ms) } else { "-".into() }
    });
    let mut areas: Vec<String> = Vec::new();
    let mut firsts: Vec<(usize, String)> = models.iter().flat_map(|m| m.1.iter().map(|r| (r.id, r.area.clone()))).collect();
    firsts.sort();
    for (_, a) in firsts {
        if !areas.contains(&a) {
            areas.push(a);
        }
    }
    for a in &areas {
        row(&format!("{a}: right"), &|r| {
            let of: Vec<&Record> = r.iter().filter(|x| x.area == *a).collect();
            format!("{} of {}", of.iter().filter(|x| is_right(x)).count(), of.len())
        });
    }
    for (name, records) in &models {
        let mut missed: Vec<&Record> = records.iter().filter(|r| !is_right(r)).collect();
        missed.sort_by_key(|r| r.id);
        out.push_str(&format!("\n## {name}: what it missed ({})\n", missed.len()));
        for r in missed {
            out.push_str(&format!("\n{}. **{}** {:?}: {}\n", r.id, r.ask, r.end, r.note.replace('\n', " ")));
            if let Some(s) = r.sent.last() {
                out.push_str(&format!("\n   ```\n   {}\n   ```\n", s.replace('\n', "\n   ")));
            }
        }
    }
    let path = folder.join("results.md");
    std::fs::write(&path, &out).with_context(|| format!("{} could not be written.", path.display()))?;
    println!("{}", out.split("\n## ").next().unwrap_or_default());
    println!("Saved as {}", path.display());
    Ok(())
}
