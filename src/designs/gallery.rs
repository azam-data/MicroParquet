//! What the design gallery works out: what the user's tables hold, a design on one of them or on its sample, the designs the user
//! kept ("Mine"), and a whole page of the dashboard.

use super::fit::{self, Profile};
use super::{samples, Design, DesignPick, DesignUse, LookKind, OnlyRows, Page};
use crate::charts::extended::ExtendedData;
use crate::dash_columns::CardSpan;
use crate::dashboard::{DashItem, DashItemKind, DashPage, PageLayout};
use crate::file_format::{stamp_of, upgrade_at, write_stamped, Part};
use crate::models::{TabSource, TransformStep};
use crate::project::SavedExtendedChart;
use crate::treat_as::Roles;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// A table of the user's, as the gallery reads it.
#[derive(Clone, Debug)]
pub struct TableIn {
    pub tab: u64,
    pub title: String,
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub temp_dir: PathBuf,
    /// The table's pinned control column, which weighs a rate.
    pub control: Option<String>,
    /// Changes when the table does.
    pub sig: u64,
}

impl TableIn {
    pub fn roles(&self) -> Roles {
        Roles::of_source(&self.source)
    }

    /// The table after its steps, without the total rows of a pivot.
    fn rows(&self) -> std::result::Result<LazyFrame, String> {
        let lf = crate::engine::compile_tab_lazy(&self.source, &self.steps, &self.temp_dir).map_err(|e| format!("{e:#}"))?;
        Ok(crate::pivot_table::without_total_rows(lf, &self.steps))
    }

    pub fn profile(&self) -> std::result::Result<Profile, String> {
        fit::profile(self.rows()?)
    }

    pub fn work_out(&self, u: &DesignUse) -> std::result::Result<ExtendedData, String> {
        work_out(self.rows()?, u, &self.roles(), self.control.as_deref())
    }
}

fn work_out(mut lf: LazyFrame, u: &DesignUse, roles: &Roles, control: Option<&str>) -> std::result::Result<ExtendedData, String> {
    let schema = lf.collect_schema().map_err(|e| format!("The columns of the table could not be read: {e}"))?;
    let cols: Vec<(String, DataType)> = schema.iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
    let chart = crate::charts::extended::resolve(&as_chart(u.clone(), String::new()), &cols, roles, control)?;
    crate::charts::extended::compute_closing(lf, &chart, roles).map_err(|e| format!("{e:#}"))
}

/// The design as a chart of the project, on the table with this key.
pub fn as_chart(u: DesignUse, tab: String) -> SavedExtendedChart {
    let title = super::find(&u.id).map(|d| d.name().to_string()).unwrap_or_default();
    SavedExtendedChart { kind: super::KIND.to_string(), title, tab, design: Some(u), ..Default::default() }
}

/// The design with the columns of its own sample.
pub fn sample_use(d: &Design) -> DesignUse {
    DesignUse {
        id: d.id.clone(),
        picks: d.roles.iter().map(|r| DesignPick { role: r.key.clone(), column: r.sample.clone() }).collect(),
        only: d.only.clone().map(|(column, value)| OnlyRows { column, value }),
        look: LookKind::App,
    }
}

/// The design on its sample: the pictures of the gallery.
pub fn sample(d: &Design) -> std::result::Result<ExtendedData, String> {
    work_out(samples::table(&d.table)?.lazy(), &sample_use(d), &Roles::default(), None)
}

// ------------------------------------------------------------------------------------------------ whole pages

/// The height of a page's cards, as the approved sample has them.
const FIGURE_H: u16 = 108;
const TILE_H: u16 = 350;

/// A page of the dashboard: four figures, then the designs in 12 columns. `place` gives each design its chart, on the table that
/// holds its columns; a design no table can fill keeps its card, which says what it needs.
/// A card has no title of its own: it shows what its design says, which follows the numbers.
pub fn dash_page(page: &Page, id: &str, title: &str, look: LookKind, place: &dyn Fn(&str) -> Option<(DesignUse, String)>, next_id: &mut dyn FnMut() -> String) -> DashPage {
    let mut card = |design: &str, cols: u8, height: u16| {
        super::find(design)?;
        let (u, tab) = place(design).unwrap_or_else(|| (DesignUse { id: design.to_string(), ..Default::default() }, String::new()));
        let chart = as_chart(DesignUse { look, ..u }, tab);
        Some(DashItem { id: next_id(), kind: DashItemKind::Extended(chart), span: Some(CardSpan { cols, height }), ..Default::default() })
    };
    let figures: Vec<DashItem> = page.figures.iter().filter_map(|f| card(f, 3, FIGURE_H)).collect();
    let tiles: Vec<DashItem> = page.tiles.iter().filter_map(|t| card(&t.design, t.wide as u8, TILE_H)).collect();
    DashPage { id: id.to_string(), title: title.to_string(), layout: PageLayout::Columns, items: figures.into_iter().chain(tiles).collect(), ..Default::default() }
}

// ------------------------------------------------------------------------------------------------ the user's own designs

/// A design the user kept, with its columns and look.
#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    pub name: String,
    pub design: DesignUse,
    pub file: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct MineFile {
    name: String,
    chart: SavedExtendedChart,
}

/// The folder of the user's designs.
pub fn folder() -> PathBuf {
    crate::models::portable_root_dir().join("my_designs")
}

/// Keeps a design under `name`. Another design of that name is not written over: the new one gets a number.
pub fn keep(dir: &Path, name: &str, design: &DesignUse) -> Result<Mine> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Give the design a name first.");
    }
    if let Some(m) = mine(dir).into_iter().find(|m| m.name == name && m.design == *design) {
        return Ok(m);
    }
    std::fs::create_dir_all(dir).with_context(|| format!("The folder {} could not be made", dir.display()))?;
    let mut n = 1;
    let (name, file) = loop {
        let try_name = if n == 1 { name.to_string() } else { format!("{name} ({n})") };
        let file = dir.join(crate::paths::default_export_file_name(&try_name, "json"));
        if !file.exists() {
            break (try_name, file);
        }
        n += 1;
    };
    let text = write_stamped(&MineFile { name: name.clone(), chart: as_chart(design.clone(), String::new()) })?;
    // through a temporary file, so a crash never leaves half a design
    let tmp = file.with_extension(format!("json.tmp{}", std::process::id()));
    crate::whole_file::write_through(&tmp, text).and_then(|_| std::fs::rename(&tmp, &file)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        anyhow::anyhow!("The design could not be saved to {}: {e}", file.display())
    })?;
    Ok(Mine { name, design: design.clone(), file })
}

pub fn read(file: &Path) -> Result<Mine> {
    let no = || format!("The design file {} can't be opened", file.display());
    let text = std::fs::read_to_string(file).with_context(no)?;
    let mut v: serde_json::Value = serde_json::from_str(&text).with_context(no)?;
    let from = stamp_of(&v).with_context(no)?;
    upgrade_at(&mut v, "/chart", Part::Extended, from).with_context(no)?;
    let f: MineFile = serde_json::from_value(v).with_context(no)?;
    let design = f.chart.design.with_context(|| format!("{}: it holds no design", no()))?;
    design.design().map_err(anyhow::Error::msg)?;
    Ok(Mine { name: f.name, design, file: file.to_path_buf() })
}

/// The user's designs, by name; a file that can't be read is passed over.
pub fn mine(dir: &Path) -> Vec<Mine> {
    let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Mine> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"))).filter_map(|p| read(&p).ok()).collect();
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

/// Takes one of the user's designs out of the list. Charts made with it stay.
pub fn forget(dir: &Path, file: &Path) -> Result<()> {
    if file.parent() != Some(dir) {
        bail!("Only a design of your own can be deleted.");
    }
    std::fs::remove_file(file).with_context(|| format!("The design {} could not be deleted", file.display()))
}
