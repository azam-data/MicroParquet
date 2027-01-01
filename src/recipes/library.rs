//! The recipes to pick from: those that come with the app and the user's own, which are plain files in a folder next to the app.

use super::{read, RecipeInfo};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Where a recipe is kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Home {
    /// Part of the app, by its name in `BUNDLED`.
    App(&'static str),
    /// A file of the user.
    File(PathBuf),
}

/// A recipe to pick.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub home: Home,
    pub info: RecipeInfo,
}

macro_rules! bundled {
    ($($name:literal),* $(,)?) => { [$(($name, include_str!(concat!("../../assets/chart_recipes/", $name, ".json")), include_bytes!(concat!("../../assets/chart_recipes/", $name, ".png")) as &[u8])),*] };
}

/// Name, text and picture of each recipe of the app, in the order they are listed. Their credits are in
/// `assets/chart_recipes/README.md`.
const BUNDLED: &[(&str, &str, &[u8])] = &bundled![
    "sankey", "violin", "barcode", "box_and_points", "running_share", "heatmap",
    "bubbles", "connected_scatter", "parallel_coordinates", "stream", "shares_over_time", "small_lines",
    "low_to_high", "back_to_back_bars", "population_pyramid", "proportional_symbols",
];

/// Recipes with their texts, for the tests.
pub fn bundled_texts() -> impl Iterator<Item = (&'static str, &'static str)> {
    BUNDLED.iter().map(|b| (b.0, b.1))
}

/// The recipes that come with the app; they are read once.
pub fn bundled() -> &'static [Entry] {
    static READ: OnceLock<Vec<Entry>> = OnceLock::new();
    READ.get_or_init(|| {
        BUNDLED
            .iter()
            .filter_map(|(name, text, png)| {
                let info = read(text, name).ok()?;
                Some(Entry { home: Home::App(name), info: RecipeInfo { picture: crate::dashboard::ImageSpec::from_bytes(name, png).ok(), ..info } })
            })
            .collect()
    })
}

/// The folder of the user's recipes.
pub fn folder() -> PathBuf {
    crate::models::portable_root_dir().join("chart_recipes")
}

/// The user's recipes in `dir`, by name; a file that is no recipe is passed over.
pub fn own(dir: &Path) -> Vec<Entry> {
    let Ok(files) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Entry> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
        .filter_map(|p| read_file(&p).ok().map(|info| Entry { home: Home::File(p), info }))
        .collect();
    out.sort_by_key(|e| e.info.name.to_lowercase());
    out
}

/// Reads a recipe file (.json, .vg.json, .vl.json).
pub fn read_file(path: &Path) -> Result<RecipeInfo, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let size = std::fs::metadata(path).map_err(|e| format!("'{name}' could not be read: {e}"))?.len();
    if size > super::MAX_BYTES as u64 {
        return Err(format!("'{name}' is {} MB. A chart recipe is a few pages of text, never more than {} MB.", size >> 20, super::MAX_BYTES >> 20));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("'{name}' could not be read: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("'{name}' is not a text file, so it is not a chart recipe."))?;
    let plain = name.trim_end_matches(".json").trim_end_matches(".vl").trim_end_matches(".vg").replace(['_', '-'], " ");
    read(&text, plain.trim())
}

/// Adds a recipe to the user's own, under its name, and gives its file. The same recipe is not kept twice.
pub fn keep(dir: &Path, info: &RecipeInfo) -> Result<PathBuf, String> {
    if let Some(e) = own(dir).into_iter().find(|e| e.info.text == info.text) {
        if let Home::File(p) = e.home {
            return Ok(p);
        }
    }
    let no = |e: std::io::Error| format!("The recipe could not be kept in {}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(no)?;
    let plain: String = info.name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    let plain = if plain.is_empty() { "Recipe".to_string() } else { plain };
    let mut n = 1;
    let path = loop {
        let p = dir.join(if n == 1 { format!("{plain}.json") } else { format!("{plain} ({n}).json") });
        if !p.exists() {
            break p;
        }
        n += 1;
    };
    crate::whole_file::save(&path, &info.text).map_err(no)?;
    Ok(path)
}

/// Takes one of the user's recipes out of the list. Charts made with it keep their own copy.
pub fn remove(dir: &Path, path: &Path) -> Result<(), String> {
    if path.parent() != Some(dir) {
        return Err("Only a recipe of your own can be deleted.".to_string());
    }
    std::fs::remove_file(path).map_err(|e| format!("The recipe could not be deleted: {e}"))
}
