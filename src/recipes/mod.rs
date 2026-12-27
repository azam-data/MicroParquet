//! Chart recipes: charts written as text in Vega or Vega-Lite, the languages of Deneb (a Power BI visual) and of many free
//! collections. A recipe is matched to the columns of a table and drawn offline, inside the app.
//!
//! - `engine`: Vega itself, shut in a small script engine with no file, network or browser access.
//! - `shapes`: its drawing as the app's own shapes, so the screen, the PDF, the slides and Excel's sheet all work as for any chart.
//! - `data`: the numbers a recipe is given, worked out by the app's own rules (rates weighted, balances on their last date).
//! - `draw`: the drawing in a rectangle, and the last drawings kept.
//! - `library`: the recipes that come with the app, and the user's own.

pub mod data;
pub mod draw;
pub mod engine;
pub mod library;
pub mod shapes;

use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// The form's name among the extended charts.
pub const KIND: &str = "Recipe";
/// A recipe is a page of text; Deneb templates hold a small picture too. Anything larger is not one.
pub const MAX_BYTES: usize = 5 << 20;

/// What a recipe's field takes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Takes {
    #[default]
    Any,
    Number,
    Date,
}

/// A column a recipe asks for.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct RecipeField {
    /// Its name inside the recipe.
    pub key: String,
    pub label: String,
    pub about: String,
    #[serde(rename = "type")]
    pub takes: Takes,
    /// It is a total (a sum, or a weighted rate) for each group, not a group itself.
    pub total: bool,
    /// The recipe is drawn without it.
    pub optional: bool,
}

/// The column picked for a field.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct RecipePick {
    pub field: String,
    pub column: String,
    /// The column's total for each group; otherwise its values make the groups.
    pub total: bool,
}

/// A recipe as a chart of the project uses it: its whole text, so the project needs no other file.
#[derive(Serialize, Deserialize, Clone, PartialEq, Default)]
pub struct RecipeUse {
    pub name: String,
    pub author: String,
    pub licence: String,
    pub text: String,
    pub fields: Vec<RecipeField>,
    /// The recipe counts, bins or averages by itself, so it is given the table's rows.
    pub every_row: bool,
    pub picks: Vec<RecipePick>,
}

impl std::fmt::Debug for RecipeUse {
    /// Charts are compared by their `Debug` text on every frame; the recipe's text is written as its fingerprint.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecipeUse").field("name", &self.name).field("text", &(self.text.len(), fingerprint(&self.text))).field("every_row", &self.every_row).field("picks", &self.picks).finish()
    }
}

fn fingerprint(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl RecipeUse {
    pub fn pick(&self, field: &str) -> Option<&RecipePick> {
        self.picks.iter().find(|p| p.field == field && !p.column.trim().is_empty())
    }

    /// The columns in use, once each.
    pub fn columns(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in &self.fields {
            if let Some(p) = self.pick(&f.key).filter(|p| !out.contains(&p.column)) {
                out.push(p.column.clone());
            }
        }
        out
    }
}

/// What the app knows of a recipe before it is drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecipeInfo {
    pub name: String,
    pub author: String,
    pub about: String,
    pub licence: String,
    /// The small picture a Deneb template carries (PNG).
    pub picture: Option<crate::dashboard::ImageSpec>,
    /// The text without that picture.
    pub text: String,
    pub fields: Vec<RecipeField>,
    /// It counts, bins or averages the rows by itself.
    pub every_row: bool,
    /// It has parts that answer to the pointer; the app draws them as they are at the start.
    pub still: bool,
    /// Tables of its own (a legend, a scale) that stay as they are.
    pub own: Vec<String>,
    /// What it needs that the app does not have; empty for a recipe that can be drawn.
    pub missing: Vec<String>,
}

impl RecipeInfo {
    pub fn as_use(&self) -> RecipeUse {
        RecipeUse { name: self.name.clone(), author: self.author.clone(), licence: self.licence.clone(), text: self.text.clone(), fields: self.fields.clone(), every_row: self.every_row, picks: Vec::new() }
    }

    /// Why the recipe cannot be drawn, or `None`.
    pub fn refused(&self) -> Option<String> {
        (!self.missing.is_empty()).then(|| format!("This recipe can't be drawn here. It needs {}.", self.missing.join("; ")))
    }
}

/// Reads a recipe: what it is called, the columns it asks for, and what the app can't draw of it. `Err` when it is not a recipe.
pub fn read(text: &str, file_name: &str) -> Result<RecipeInfo, String> {
    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Answer {
        error: Option<String>,
        name: String,
        author: String,
        about: String,
        licence: String,
        picture: String,
        fields: Vec<RecipeField>,
        rows: bool,
        missing: Vec<String>,
        own: Vec<String>,
        still: bool,
        fault: String,
    }
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("The recipe is empty.".to_string());
    }
    if text.len() > MAX_BYTES {
        return Err(format!("The recipe is {} MB. A chart recipe is a few pages of text, never more than {} MB.", text.len() >> 20, MAX_BYTES >> 20));
    }
    let a: Answer = serde_json::from_str(&engine::inspect(text)?).map_err(|_| "This is not a chart recipe.".to_string())?;
    if let Some(e) = a.error {
        return Err(e);
    }
    if a.missing.is_empty() && !a.fault.is_empty() {
        return Err(format!("The recipe itself has a fault: {}. Ask whoever wrote it, or try another.", a.fault.trim_end_matches('.')));
    }
    let picture = a.picture.split_once(";base64,").map(|(_, b)| crate::dashboard::ImageSpec { png_b64: b.to_string(), ..Default::default() }).filter(|p| p.png().is_ok());
    let name = if a.name.trim().is_empty() { file_name.to_string() } else { a.name };
    Ok(RecipeInfo { name, author: a.author, about: a.about, licence: a.licence, picture, text: without_picture(text, &a.picture), fields: a.fields, every_row: a.rows, still: a.still, own: a.own, missing: a.missing })
}

/// The preview picture of a Deneb template can be larger than all the rest, and every project file would carry it.
fn without_picture(text: &str, picture: &str) -> String {
    if picture.len() < 100 { text.to_string() } else { text.replacen(picture, "", 1) }
}
