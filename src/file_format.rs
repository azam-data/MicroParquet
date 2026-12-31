//! The one saved-file format (projects and recipe files share its number) and how a file of an older format is brought up to it.
//!
//! The promise (owner, 23 Dec 2026): a project or recipe file saved by the first release, or by any later one, opens in every
//! newer version with nothing lost. So once `FIRST_RELEASE` is set, raising `CURRENT` needs one `Upgrade` per number: the build
//! stops without it. Files from before the first release, and files from a newer version, are refused with one plain message.
//! `docs/file-format.md` says what to do at the release and at each later change.
//!
//! An upgrade works on the text of the file as it is read, never on the file: the original is not written to. The structs only
//! ever read `CURRENT`; a field is never given a `#[serde(default)]` just so that an older file opens.

use crate::steps_lang::syntax::Call;
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use serde_json::{json, Value};

/// The format this build writes.
pub const CURRENT: u32 = 32;

/// RELEASE STEP: the format of the first release. `None` while nothing is released: only `CURRENT` opens. At the first release
/// it becomes `Some(CURRENT's number)` and never changes again (a release tag is refused while it is `None`).
pub const FIRST_RELEASE: Option<u32> = Some(29);

/// Every upgrade since the first release, in order.
pub const UPGRADES: &[Upgrade] = &[
    // descending orders: a pivot field's `descending` and a chart's `order_descending`. Both are written only when they are on, and
    // a format 29 file can only mean "off", so there is nothing to change in it.
    Upgrade { to: 30, project: same_project, recipe_line: same_line },
    // a chart's `palette` and `marks`, a "More charts" chart's `palette`, and the "colourful" look of a design. Each is written only
    // when it is not the look every format 30 file has, so there is nothing to change in one.
    Upgrade { to: 31, project: same_project, recipe_line: same_line },
    // slicers: a page has room for 8 picks where it had 4, and each page filter says what it picks (values, until now). A recipe
    // holds no picks, and a page filter written in one without its kind is a list of values, as before.
    Upgrade { to: 32, project: slicers_of_pages, recipe_line: same_line },
];

fn same_project(_: &mut Value) -> Result<()> {
    Ok(())
}

fn slicers_of_pages(v: &mut Value) -> Result<()> {
    for page in v.pointer_mut("/dashboard/pages").and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(picks) = page.pointer_mut("/state/filter_picks").and_then(Value::as_array_mut) {
            picks.resize(8, Value::Null);
        }
        for f in page.get_mut("filters").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            f.insert("kind".to_string(), json!("Values"));
        }
    }
    // a slide's "Show only" is a page filter too
    let slides = v.pointer_mut("/slides/decks").and_then(Value::as_array_mut).into_iter().flatten().filter_map(|d| d.get_mut("slides").and_then(Value::as_array_mut)).flatten();
    for f in slides.filter_map(|s| s.pointer_mut("/filter/field").and_then(Value::as_object_mut)) {
        f.insert("kind".to_string(), json!("Values"));
    }
    Ok(())
}

fn same_line(_: &mut Call) -> Result<()> {
    Ok(())
}

/// How a file of format `to - 1` becomes one of format `to`.
pub struct Upgrade {
    pub to: u32,
    /// Changes a project's JSON. It is also given parts of a project (see `Part`), so a section that is not there is skipped.
    pub project: fn(&mut Value) -> Result<()>,
    /// Changes one line of a recipe file: the `Data.Table` line and each step.
    pub recipe_line: fn(&mut Call) -> Result<()>,
}

/// The formats a build opens. The app has one (`Formats::APP`); tests make others.
pub struct Formats<'a> {
    pub oldest: u32,
    pub current: u32,
    pub upgrades: &'a [Upgrade],
}

/// What is wrong with the formats, if anything: every format from the first release on needs its upgrade, in order.
pub const fn problem(first_release: Option<u32>, current: u32, upgrades: &[Upgrade]) -> Option<&'static str> {
    let Some(first) = first_release else {
        return if upgrades.is_empty() { None } else { Some("file_format: there are upgrades, but FIRST_RELEASE is not set") };
    };
    if first > current {
        return Some("file_format: FIRST_RELEASE is newer than CURRENT");
    }
    if upgrades.len() != (current - first) as usize {
        return Some("file_format: CURRENT was raised without an upgrade step. Add one Upgrade per format since FIRST_RELEASE (docs/file-format.md)");
    }
    let mut i = 0;
    while i < upgrades.len() {
        if upgrades[i].to != first + 1 + i as u32 {
            return Some("file_format: UPGRADES must be in order, one per format");
        }
        i += 1;
    }
    None
}

// the build stops when a format has no upgrade
const _: () = {
    if let Some(p) = problem(FIRST_RELEASE, CURRENT, UPGRADES) {
        panic!("{}", p);
    }
};

/// The message for a file in a format from before the first release (or none we know).
pub fn older_message() -> String {
    format!("This file was made by an older version of {} and can't be opened.", crate::edition::APP_NAME)
}

/// The message for a file written by a newer build.
pub fn newer_message() -> String {
    format!("This file was made by a newer version of {} and can't be opened. Update the app to open it.", crate::edition::APP_NAME)
}

impl Formats<'static> {
    pub const APP: Formats<'static> = Formats {
        oldest: match FIRST_RELEASE {
            Some(f) => f,
            None => CURRENT,
        },
        current: CURRENT,
        upgrades: UPGRADES,
    };
}

impl Formats<'_> {
    /// The format in `v[key]`, when this build opens it. Anything else (missing, too old, newer, not a number) is refused.
    pub fn check(&self, v: &Value, key: &str) -> Result<u32> {
        match v.get(key).and_then(Value::as_u64) {
            Some(f) if f > self.current as u64 => bail!(newer_message()),
            Some(f) if f >= self.oldest as u64 => Ok(f as u32),
            _ => bail!(older_message()),
        }
    }

    fn since(&self, from: u32) -> impl Iterator<Item = &Upgrade> {
        self.upgrades.iter().filter(move |u| u.to > from)
    }

    /// Brings a project's JSON to the current format; gives the format it had.
    pub fn upgrade_project(&self, v: &mut Value) -> Result<u32> {
        let from = self.check(v, PROJECT_KEY)?;
        for u in self.since(from) {
            (u.project)(v).with_context(|| failed(from))?;
            v[PROJECT_KEY] = json!(u.to);
        }
        Ok(from)
    }

    /// Brings one line of a recipe file of format `from` to the current format.
    pub fn upgrade_line(&self, call: &mut Call, from: u32) -> Result<()> {
        for u in self.since(from) {
            (u.recipe_line)(call).with_context(|| failed(from))?;
        }
        Ok(())
    }

    /// Brings a part of a project, kept in a file of its own, from format `from` to the current one: it is put where a project
    /// holds it, so an upgrade is written once.
    pub fn upgrade_part(&self, part: Part, v: &mut Value, from: u32) -> Result<()> {
        if self.since(from).next().is_none() {
            return Ok(());
        }
        let (mut project, at) = part.in_project(v.take());
        for u in self.since(from) {
            (u.project)(&mut project).with_context(|| failed(from))?;
        }
        *v = project.pointer_mut(at).map(Value::take).ok_or_else(|| anyhow!(failed(from)))?;
        Ok(())
    }
}

fn failed(from: u32) -> String {
    format!("The file (format {from}) could not be brought up to this version of {}. The file itself was not changed.", crate::edition::APP_NAME)
}

/// Where a project keeps its format.
pub const PROJECT_KEY: &str = "project_version";

/// Where the other files keep theirs.
pub const FORMAT_KEY: &str = "format";

/// A part of a project that other files hold too (saved charts and runs, report packs, dashboard blueprints).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Dashboard,
    Chart,
    Run,
    Steps,
    Schema,
    /// A design of the gallery that the user kept.
    Extended,
}

impl Part {
    /// The part inside an otherwise empty project, and where it is.
    fn in_project(self, v: Value) -> (Value, &'static str) {
        let tab = |t: Value| json!({ "tabs": [t] });
        match self {
            Part::Dashboard => (json!({ "dashboard": v }), "/dashboard"),
            Part::Chart => (tab(json!({"recipe": {"kind": "chart", "spec": v}})), "/tabs/0/recipe/spec"),
            Part::Run => (tab(json!({"recipe": {"kind": "run", "run": v}})), "/tabs/0/recipe/run"),
            Part::Steps => (tab(json!({"steps": v})), "/tabs/0/steps"),
            Part::Extended => (json!({"extended_charts": [v]}), "/extended_charts/0"),
            Part::Schema => (tab(json!({"recipe": {"kind": "file", "config": v}})), "/tabs/0/recipe/config"),
        }
    }
}

/// The text of a file that holds parts of a project, with the current format in it.
pub fn write_stamped<T: Serialize>(what: &T) -> Result<String> {
    let mut v = serde_json::to_value(what)?;
    if let Some(m) = v.as_object_mut() {
        m.insert(FORMAT_KEY.to_string(), json!(CURRENT));
    }
    Ok(serde_json::to_string_pretty(&v)?)
}

/// The format of a file written by `write_stamped`. A file with none is from before the stamp and is read as the oldest one that
/// opens; one from a newer version is refused.
pub fn stamp_of(v: &Value) -> Result<u32> {
    match v.get(FORMAT_KEY) {
        None => Ok(Formats::APP.oldest),
        Some(_) => Formats::APP.check(v, FORMAT_KEY),
    }
}

/// Upgrades the part at `at` (a JSON pointer) of a file of format `from`; a part that is not there, or is null, is left.
pub fn upgrade_at(v: &mut Value, at: &str, part: Part, from: u32) -> Result<()> {
    match v.pointer_mut(at) {
        Some(p) if !p.is_null() => Formats::APP.upgrade_part(part, p, from),
        _ => Ok(()),
    }
}
