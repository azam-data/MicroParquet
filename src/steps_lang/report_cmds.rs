//! v6 G3c: the Report page's commands. The report is written as:
//!  - `Report.Settings(title, paper, orientation, data_tab, footer, hide_as_of, hide_page_numbers, watermark, frozen)`: the page setup,
//!    the watermark and the frozen values (a line only when the report is not blank);
//!  - `Report.AddBlock/EditBlock/DeleteBlock`: its blocks, by their place (1 = first). A block is a `kind` and its `content` (the
//!    saved settings of that kind), with its width, `beside`, height, `same_height`, unit and text formatting.
//! The logo (v6 G3f) is the Settings line's `logo`, the location of its file; Apply reads the file only when the location is new or
//! changed, so an unchanged logo keeps its picture. Block ids are the app's own and are kept for a block that keeps its
//! place and kind. Same shape as the other pages: `write_state`, `diff`, `apply`, and `build` to make the saved design match.

use super::guide::{ArgGuide, CommandGuide};
use super::pages::{self, Names};
use super::record_page::walk_path;
use super::syntax::{self, Call};
use crate::report_studio::{DesignBlock, DesignBlockKind, ReportDesign};
use serde_json::{json, Map, Value};

pub const SETTINGS: &str = "Report.Settings";
pub const ADD: &str = "Report.AddBlock";
pub const EDIT: &str = "Report.EditBlock";
pub const DELETE: &str = "Report.DeleteBlock";

/// The report as the commands read and write it. `settings` is `None` when the report is blank (nothing saved).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ReportState {
    pub settings: Option<Map<String, Value>>,
    /// Each block's settings: kind, content, width, beside, height_mm, same_height, unit, format, format_right.
    pub blocks: Vec<Map<String, Value>>,
}

const KINDS: &str = "\"Heading\", \"Text\", \"KpiStrip\", \"Table\", \"Chart\", \"Extended\", \"PageBreak\", \"Callout\", \"Columns\" or \"SignOff\"";
/// Where a block's content holds a table's project key (written as its tab name).
const KEY_PATHS: &[&[&str]] = &[&["content", "tab"]];

fn settings_defaults() -> Map<String, Value> {
    let mut m = match serde_json::to_value(ReportDesign::default()) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for k in ["blocks", "next_id"] {
        m.remove(k);
    }
    m.entry("frozen").or_insert(Value::Null);
    m.insert("logo".into(), Value::Null);
    m
}

fn block_defaults() -> Map<String, Value> {
    let mut m = match serde_json::to_value(DesignBlock::default()) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for k in ["id", "kind"] {
        m.remove(k);
    }
    m.entry("unit").or_insert(Value::Null);
    m.insert("format".into(), Value::Null);
    m.insert("format_right".into(), Value::Null);
    m.insert("kind".into(), json!("Text"));
    m.insert("content".into(), Value::Null);
    m
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The block's `(kind, content)` as the project saves a `DesignBlockKind` (`{"Heading": {…}}`, or `"PageBreak"`).
fn split_kind(k: &DesignBlockKind) -> anyhow::Result<(String, Value)> {
    Ok(match serde_json::to_value(k)? {
        Value::String(s) => (s, Value::Null),
        Value::Object(m) => match m.into_iter().next() {
            Some((k, v)) => (k, v),
            None => anyhow::bail!("A block was saved with no kind."),
        },
        other => anyhow::bail!("A block was saved as {other}."),
    })
}

fn join_kind(kind: &str, content: &Value) -> anyhow::Result<DesignBlockKind> {
    let v = if content.is_null() { Value::String(kind.to_string()) } else { json!({ kind: content }) };
    serde_json::from_value(v).map_err(|e| anyhow::anyhow!("A {kind} block's content is not what the app reads ({e}). The guide lists what each kind takes."))
}

fn block_rec(b: &DesignBlock) -> anyhow::Result<Map<String, Value>> {
    let (kind, content) = split_kind(&b.kind)?;
    let mut m = block_defaults();
    m.insert("kind".into(), json!(kind));
    m.insert("content".into(), content);
    m.insert("width".into(), json!(b.width));
    m.insert("beside".into(), json!(b.beside));
    m.insert("height_mm".into(), json!(b.height_mm));
    m.insert("same_height".into(), json!(b.same_height));
    m.insert("unit".into(), serde_json::to_value(b.unit)?);
    for (k, f) in [("format", &b.format), ("format_right", &b.format_right)] {
        m.insert(k.into(), if f.is_plain() { Value::Null } else { serde_json::to_value(f)? });
    }
    Ok(m)
}

/// The report as a state (a blank report is none).
pub fn state_of(r: Option<&ReportDesign>) -> anyhow::Result<ReportState> {
    let Some(r) = r.filter(|r| !r.is_blank()) else { return Ok(ReportState::default()) };
    let Value::Object(mut m) = serde_json::to_value(r)? else { anyhow::bail!("The report was saved as something other than a record.") };
    let mut s = settings_defaults();
    for (k, v) in s.iter_mut() {
        if let Some(x) = m.remove(k) {
            *v = x;
        }
    }
    s.insert("logo".into(), r.logo.as_ref().map_or(Value::Null, |l| Value::String(l.file.clone())));
    Ok(ReportState { settings: Some(s), blocks: r.blocks.iter().map(block_rec).collect::<anyhow::Result<_>>()? })
}

/// The guide entries: Settings, AddBlock, EditBlock and DeleteBlock, built from the saved defaults.
pub fn guides() -> Vec<CommandGuide> {
    let d = settings_defaults();
    let kinds: [(&str, &str, &str); 10] = [
        ("title", "text", "The report's title; empty: the app's own."),
        ("paper", "\"A4\" or \"Letter\"", "The paper size."),
        ("orientation", "\"Portrait\" or \"Landscape\"", "The page's direction."),
        ("data_tab", "table name or empty", "The table the report's measures are worked out on; empty: the table that is open."),
        ("footer", "text", "The words at the left of the footer; empty: none."),
        ("hide_as_of", "true or false", "Leave the as-of date out of the running header."),
        ("hide_page_numbers", "true or false", "Leave \"Page n of N\" out of the footer."),
        ("watermark", "\"None\", \"Draft\" or \"Confidential\"", "The word written faint across every page."),
        ("frozen", "record {at, values} or none", "The token values fixed when the report was frozen (values: a record of token to text); none: live."),
        ("logo", "file location or none", "The picture (PNG or JPEG) in the report's header, read from this file; a backslash is written twice. None: no logo."),
    ];
    let settings_args: Vec<ArgGuide> = kinds.iter().map(|(n, k, a)| ArgGuide { name: n, kind: k, default: Some(leak(syntax::write_value(&d[*n]))), about: a }).collect();
    let b = block_defaults();
    let block_arg = |n: &'static str, k: &'static str, a: &'static str| ArgGuide { name: n, kind: k, default: Some(leak(syntax::write_value(&b[n]))), about: a };
    let kind_arg = ArgGuide { name: "kind", kind: KINDS, default: None, about: "What the block is." };
    let at_edit = ArgGuide { name: "at", kind: "whole number", default: None, about: "The block's place in the report (1 = first)." };
    let at_add = ArgGuide { name: "at", kind: "whole number or none", default: Some("none"), about: "Its place in the report (1 = first); none: last." };
    let rest = || {
        vec![
            block_arg("content", "record, or none", "The block's settings: Heading {text}, Text {template}, KpiStrip {measures}, Table or Chart {tab} (tab name), Extended {the saved chart}, Callout {text}, Columns {left, right}, SignOff {prepared_by, approved_by, date}; PageBreak: none."),
            block_arg("width", "whole number", "Percent of the page's width (20 to 100); 0: the full width."),
            block_arg("beside", "true or false", "The block sits to the right of the block before it, on the same line."),
            block_arg("height_mm", "whole number", "Height in mm; 0: as tall as its content."),
            block_arg("same_height", "true or false", "The block takes the height of the tallest block on its line."),
            block_arg("unit", "\"Crore\", \"Lakh\", \"Million\", \"Billion\", \"Thousand\", \"Absolute\" or none", "The unit a table block shows its amounts in; none: the app's unit."),
            block_arg("format", "record {spans, paras} or none", "How the text looks. spans: records {from, to, style}, the characters from..to (0 = first) with a style {bold, italic, underline, font, size, colour, highlight}; size in points, colours as \"#0F766E\". paras: a record {align, list} per line; align \"Left\", \"Centre\", \"Right\" or \"Justify\", list \"None\", \"Bullets\" or \"Numbers\". None: plain."),
            block_arg("format_right", "record {spans, paras} or none", "The same for the right box of Columns."),
        ]
    };
    let settings = CommandGuide {
        name: SETTINGS,
        kind: "Report",
        fixed: &[],
        by_place: 1,
        args: Box::leak(settings_args.into_boxed_slice()),
        about: "Sets the report's page setup, footer, watermark and frozen values. The line stands for \"the report is not blank\".",
        example: r#"Report.Settings("Board pack", orientation = "Landscape", watermark = "Draft")"#,
        errors: &["The table is not open.", "A paper, orientation or watermark that the app does not know.", "The logo's file is missing, too big, or not a PNG or JPEG."],
    };
    let mut add_args = vec![kind_arg.clone_arg()];
    add_args.extend(rest());
    add_args.push(at_add);
    let mut edit_args = vec![at_edit.clone_arg(), kind_arg.clone_arg()];
    edit_args.extend(rest());
    let add = CommandGuide {
        name: ADD,
        kind: "Report",
        fixed: &[],
        by_place: 1,
        args: Box::leak(add_args.into_boxed_slice()),
        about: "Adds a block to the report.",
        example: r#"Report.AddBlock("Heading", content = {text = "Deposits"})"#,
        errors: &["The block's content is not what its kind reads.", "A table or chart block's tab is not open.", "The place is past the end of the report."],
    };
    let edit = CommandGuide {
        name: EDIT,
        kind: "Report",
        fixed: &[],
        by_place: 2,
        args: Box::leak(edit_args.into_boxed_slice()),
        about: "Replaces the block at a place: its kind and every setting; a setting left out goes back to its default.",
        example: r#"Report.EditBlock(1, "Heading", content = {text = "Deposits by branch"})"#,
        errors: &["The report has no block at that place."],
    };
    let delete = CommandGuide {
        name: DELETE,
        kind: "Report",
        fixed: &[],
        by_place: 1,
        args: Box::leak(vec![at_edit.clone_arg()].into_boxed_slice()),
        about: "Deletes the block at a place.",
        example: "Report.DeleteBlock(1)",
        errors: &["The report has no block at that place."],
    };
    vec![settings, add, edit, delete]
}

trait CloneArg {
    fn clone_arg(&self) -> ArgGuide;
}
impl CloneArg for ArgGuide {
    fn clone_arg(&self) -> ArgGuide {
        ArgGuide { name: self.name, kind: self.kind, default: self.default, about: self.about }
    }
}

fn find(name: &str) -> anyhow::Result<&'static CommandGuide> {
    super::guide_pages::page_command(name).ok_or_else(|| anyhow::anyhow!("The guide has no command {name}."))
}

fn map_keys(rec: &mut Map<String, Value>, paths: &[&[&str]], f: &mut dyn FnMut(&str) -> anyhow::Result<String>) -> anyhow::Result<()> {
    let mut v = Value::Object(std::mem::take(rec));
    for p in paths {
        walk_path(&mut v, p, f)?;
    }
    if let Value::Object(m) = v {
        *rec = m;
    }
    Ok(())
}

fn write_block(cmd: &str, b: &Map<String, Value>, names: &Names, at: Option<usize>) -> anyhow::Result<String> {
    let mut m = b.clone();
    map_keys(&mut m, KEY_PATHS, &mut |k| names.name(k))?;
    match cmd {
        ADD => {
            m.insert("at".into(), at.map_or(Value::Null, |i| json!(i + 1)));
        }
        _ => {
            m.insert("at".into(), json!(at.map_or(1, |i| i + 1)));
        }
    }
    Ok(pages::write_call(find(cmd)?, &m))
}

fn write_settings(m: &Map<String, Value>, names: &Names) -> anyhow::Result<String> {
    let mut m = m.clone();
    map_keys(&mut m, &[&["data_tab"]], &mut |k| names.name(k))?;
    Ok(pages::write_call(find(SETTINGS)?, &m))
}

/// The whole state as commands, one per line.
pub fn write_state(s: &ReportState, names: &Names) -> anyhow::Result<String> {
    let mut out = String::new();
    if let Some(m) = &s.settings {
        out.push_str(&write_settings(m, names)?);
        out.push('\n');
    }
    for b in &s.blocks {
        out.push_str(&write_block(ADD, b, names, None)?);
        out.push('\n');
    }
    Ok(out)
}

/// The commands that turn `before` into `after`: the blocks they share at the start and the end stay; of the ones between, those
/// in both are edited in place, the rest deleted (from the last) or added.
pub fn diff(before: &ReportState, after: &ReportState, names: &Names) -> anyhow::Result<Vec<String>> {
    let mut out = Vec::new();
    if before.settings != after.settings {
        if let Some(m) = &after.settings {
            out.push(write_settings(m, names)?);
        }
    }
    let (b, a) = (&before.blocks, &after.blocks);
    let head = b.iter().zip(a).take_while(|(x, y)| x == y).count();
    let tail = b[head..].iter().rev().zip(a[head..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (bm, am) = (&b[head..b.len() - tail], &a[head..a.len() - tail]);
    for (i, blk) in am.iter().enumerate().take(bm.len()) {
        if *blk != bm[i] {
            out.push(write_block(EDIT, blk, names, Some(head + i))?);
        }
    }
    for i in (am.len()..bm.len()).rev() {
        let mut m = Map::new();
        m.insert("at".into(), json!(head + i + 1));
        out.push(pages::write_call(find(DELETE)?, &m));
    }
    for (i, blk) in am.iter().enumerate().skip(bm.len()) {
        out.push(write_block(ADD, blk, names, Some(head + i).filter(|p| *p < a.len() - tail))?);
    }
    Ok(out)
}

fn block_from_call(call: &Call, f: &mut Map<String, Value>, names: &Names) -> anyhow::Result<Map<String, Value>> {
    let line = call.line;
    f.remove("at");
    let kind = pages::text(call, f, "kind")?;
    let mut m = block_defaults();
    for (k, v) in std::mem::take(f) {
        m.insert(k, v);
    }
    map_keys(&mut m, KEY_PATHS, &mut |t| names.key(t, line))?;
    join_kind(&kind, &m["content"]).map_err(|e| anyhow::anyhow!("Line {line}: {}: {e:#}", call.command))?;
    Ok(m)
}

/// Runs one Report command on `s`.
pub fn apply(s: &mut ReportState, call: &Call, names: &Names) -> anyhow::Result<()> {
    let line = call.line;
    let g = find(&call.command).map_err(|_| anyhow::anyhow!("Line {line}: there is no command {}. The guide lists every command.", call.command))?;
    let mut f = pages::read_args(call, g)?;
    match call.command.as_str() {
        SETTINGS => {
            map_keys(&mut f, &[&["data_tab"]], &mut |t| names.key(t, line))?;
            s.settings = Some(f);
        }
        ADD => {
            let at = pages::at_index(call, &f, s.blocks.len())?;
            let m = block_from_call(call, &mut f, names)?;
            s.blocks.insert(at, m);
        }
        EDIT | DELETE => {
            let n = f.get("at").and_then(Value::as_u64).unwrap_or(0) as usize;
            if n < 1 || n > s.blocks.len() {
                anyhow::bail!("Line {line}: {}: the report has {} block(s), so there is no block {}.", call.command, s.blocks.len(), f.get("at").map_or("?".to_string(), syntax::write_value));
            }
            if call.command == DELETE {
                s.blocks.remove(n - 1);
            } else {
                s.blocks[n - 1] = block_from_call(call, &mut f, names)?;
            }
        }
        other => anyhow::bail!("Line {line}: {other} is not a Report command."),
    }
    Ok(())
}

/// Reads the page's state from its commands, starting from none.
pub fn read_state(calls: &[Call], names: &Names) -> anyhow::Result<ReportState> {
    let mut s = ReportState::default();
    for c in calls {
        apply(&mut s, c, names)?;
    }
    Ok(s)
}

/// A block's text formatting (`none`: plain).
fn format_of(v: Value, i: usize) -> anyhow::Result<crate::report_text::TextFormat> {
    if v.is_null() {
        return Ok(Default::default());
    }
    serde_json::from_value(v).map_err(|e| anyhow::anyhow!("Block {}: its text formatting is not what the app reads ({e}). The guide lists the settings of format.", i + 1))
}

/// The logo a Settings line's `logo` stands for: none, the logo the report has while its file's location is unchanged, or the
/// picture read from the file.
fn logo_of(v: Value, old: Option<&crate::dashboard::ImageSpec>) -> anyhow::Result<Option<crate::dashboard::ImageSpec>> {
    let file = match v {
        Value::Null => return Ok(None),
        Value::String(f) => f,
        other => anyhow::bail!("The report's logo is the location of a PNG or JPEG file, in double quotes, or none (not {other})."),
    };
    if let Some(l) = old.filter(|l| l.file == file) {
        return Ok(Some(l.clone()));
    }
    if file.trim().is_empty() {
        anyhow::bail!("The report's logo needs the location of a PNG or JPEG file; none takes the logo off.");
    }
    crate::dashboard::ImageSpec::from_file(std::path::Path::new(&file)).map(Some).map_err(|e| anyhow::anyhow!("The report's logo: {e:#}"))
}

/// Makes the saved design match `want`. `old` is the design now (`None`: none yet); `key` turns a table stand-in into its project
/// key. A block's id (while it keeps its place and kind) and the id counter are the design's own.
pub fn build(old: Option<&ReportDesign>, want: &ReportState, key: &mut dyn FnMut(&str) -> String) -> anyhow::Result<ReportDesign> {
    let mut d = old.cloned().unwrap_or_default();
    if let Some(s) = &want.settings {
        let mut m = s.clone();
        map_keys(&mut m, &[&["data_tab"]], &mut |k| Ok(key(k)))?;
        let logo = logo_of(m.remove("logo").unwrap_or(Value::Null), d.logo.as_ref())?;
        let mut cur = match serde_json::to_value(&d)? {
            Value::Object(c) => c,
            _ => Map::new(),
        };
        for (k, v) in m {
            cur.insert(k, v);
        }
        d = serde_json::from_value(Value::Object(cur)).map_err(|e| anyhow::anyhow!("The report's settings are not what the app reads ({e}). The guide lists each setting's values."))?;
        d.logo = logo;
    } else if want.blocks.is_empty() && old.is_some() {
        // no line for the settings: they stay as they are
    }
    let before = std::mem::take(&mut d.blocks);
    for (i, b) in want.blocks.iter().enumerate() {
        let mut m = b.clone();
        map_keys(&mut m, KEY_PATHS, &mut |k| Ok(key(k)))?;
        let kind = join_kind(m.get("kind").and_then(Value::as_str).unwrap_or(""), m.get("content").unwrap_or(&Value::Null))?;
        let same_kind = |o: &DesignBlock| std::mem::discriminant(&o.kind) == std::mem::discriminant(&kind);
        let id = match before.get(i).filter(|o| same_kind(o)) {
            Some(o) => o.id.clone(),
            None => {
                let mut n = d.next_id.max(1);
                while before.iter().chain(d.blocks.iter()).any(|x| x.id == format!("b{n}")) {
                    n += 1;
                }
                d.next_id = n + 1;
                format!("b{n}")
            }
        };
        let get = |k: &str| m.get(k).cloned().unwrap_or(Value::Null);
        let num = |k: &str| get(k).as_u64().ok_or_else(|| anyhow::anyhow!("Block {}: {k} must be a whole number.", i + 1));
        d.blocks.push(DesignBlock {
            id,
            kind,
            width: u8::try_from(num("width")?).map_err(|_| anyhow::anyhow!("Block {}: width must be 0 to 100.", i + 1))?,
            beside: get("beside").as_bool().ok_or_else(|| anyhow::anyhow!("Block {}: beside must be true or false.", i + 1))?,
            height_mm: u16::try_from(num("height_mm")?).map_err(|_| anyhow::anyhow!("Block {}: height_mm is too big.", i + 1))?,
            same_height: get("same_height").as_bool().ok_or_else(|| anyhow::anyhow!("Block {}: same_height must be true or false.", i + 1))?,
            unit: serde_json::from_value(get("unit")).map_err(|e| anyhow::anyhow!("Block {}: unit is not one the app knows ({e}).", i + 1))?,
            format: format_of(get("format"), i)?,
            format_right: format_of(get("format_right"), i)?,
        });
    }
    d.settle();
    Ok(d)
}
