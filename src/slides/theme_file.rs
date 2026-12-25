//! "Take colours from a PowerPoint file": the colours and the font of a presentation or a template, and nothing else of it.

use super::Look;
use crate::charts::colours::HexColour;
use anyhow::{bail, Context, Result};
use std::io::Read;

/// A theme is a small file; a larger part is not one.
const MAX_THEME_BYTES: u64 = 4 * 1024 * 1024;

/// The look (named after the file) and the font of the PowerPoint file at `path`. The file is only read.
pub fn read(path: &std::path::Path) -> Result<(Look, String)> {
    let shown = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let f = std::fs::File::open(path).with_context(|| format!("The file {shown} could not be opened. Close it in PowerPoint and try again."))?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| anyhow::anyhow!("{shown} is not a PowerPoint file that can be read. Save it as .pptx in PowerPoint, then choose it again."))?;
    let name = master_theme(&mut z).with_context(|| format!("{shown} has no colours of its own. Choose another PowerPoint file."))?;
    let xml = part(&mut z, &name).with_context(|| format!("The colours of {shown} could not be read"))?;
    let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or(shown.clone());
    of_theme(&xml, &stem).with_context(|| format!("The colours of {shown} could not be read"))
}

fn part(z: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<String> {
    let f = z.by_name(name).with_context(|| format!("It has no part {name}"))?;
    if f.size() > MAX_THEME_BYTES {
        bail!("Its part {name} is too large");
    }
    let mut out = String::new();
    f.take(MAX_THEME_BYTES).read_to_string(&mut out).with_context(|| format!("Its part {name} is not text"))?;
    Ok(out)
}

/// The theme of the first slide master (a file can hold others, for its notes and handouts).
fn master_theme(z: &mut zip::ZipArchive<std::fs::File>) -> Result<String> {
    if let Ok(r) = part(z, "ppt/slideMasters/_rels/slideMaster1.xml.rels") {
        if let Some(t) = r.split("Target=\"").skip(1).filter_map(|x| x.split('"').next()).find(|t| t.contains("theme/")) {
            let t = t.trim_start_matches("/ppt/").trim_start_matches("../");
            return Ok(format!("ppt/{t}"));
        }
    }
    let mut names: Vec<String> = z.file_names().filter(|n| n.starts_with("ppt/theme/theme") && n.ends_with(".xml")).map(|n| n.to_string()).collect();
    names.sort();
    names.into_iter().next().context("No theme")
}

/// The text between `<a:tag …>` and `</a:tag>`.
fn inside<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<a:{tag}");
    let mut from = 0;
    loop {
        let a = from + xml[from..].find(&open)?;
        let after = &xml[a + open.len()..];
        if after.starts_with([' ', '>']) {
            let body = &after[after.find('>')? + 1..];
            return body.split(&format!("</a:{tag}>")).next();
        }
        from = a + open.len();
    }
}

fn attr<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    xml.split(&format!("{name}=\"")).nth(1).and_then(|x| x.split('"').next())
}

fn colour(xml: &str, tag: &str) -> Option<u32> {
    let c = inside(xml, tag)?;
    let hex = if c.contains("sysClr") { attr(c, "lastClr") } else { attr(c, "val") }?;
    HexColour::parse(hex).ok().map(|h| h.0)
}

fn luminance(c: u32) -> f32 {
    let f = |s: u32| {
        let v = ((c >> s) & 255) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}

/// White text on `c` can be read (contrast of 4.5 or more).
fn holds_white(c: u32) -> bool {
    1.05 / (luminance(c) + 0.05) >= 4.5
}

pub(crate) fn of_theme(xml: &str, name: &str) -> Result<(Look, String)> {
    let scheme = inside(xml, "clrScheme").context("It has no colour list")?;
    let accents: Vec<u32> = (1..=6).filter_map(|i| colour(scheme, &format!("accent{i}"))).collect();
    if accents.is_empty() {
        bail!("Its colour list has no accent colours");
    }
    // the deck's own colour carries white words on a title slide, so it is the first that can
    let main = accents.iter().copied().chain(["dk2", "dk1"].iter().filter_map(|t| colour(scheme, t))).find(|c| holds_white(*c)).unwrap_or(accents[0]);
    let mut list = vec![main];
    for c in accents {
        if !list.contains(&c) {
            list.push(c);
        }
    }
    // eight in all: lighter and darker steps of the ones there are
    let have = list.len();
    let mut k = 0;
    while list.len() < 8 {
        let base = list[k % have];
        list.push(if k < have { super::scene::mix(0xFFFFFF, base, 0.4) } else { super::scene::mix(0, base, 0.35) });
        k += 1;
    }
    let mut eight = [HexColour(0); 8];
    eight.iter_mut().zip(list).for_each(|(a, b)| *a = HexColour(b));
    let font = inside(xml, "minorFont").and_then(|f| f.split("<a:latin").nth(1)).and_then(|l| attr(l, "typeface")).filter(|t| !t.trim().is_empty() && !t.starts_with('+')).unwrap_or(super::FONTS[0]);
    let font = font.replace("&amp;", "&");
    Ok((Look { name: name.to_string(), colours: eight }, font))
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = r#"<a:theme><a:themeElements><a:clrScheme name="Bank"><a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="003366"/></a:dk2><a:accent1><a:srgbClr val="FFD200"/></a:accent1><a:accent2><a:srgbClr val="7A003C"/></a:accent2><a:accent3><a:srgbClr val="7A003C"/></a:accent3></a:clrScheme><a:fontScheme name="x"><a:majorFont><a:latin typeface="Georgia"/></a:majorFont><a:minorFont><a:latin typeface="Verdana"/><a:ea typeface=""/></a:minorFont></a:fontScheme></a:themeElements></a:theme>"#;

    #[test]
    fn the_first_colour_that_holds_white_words_is_the_decks_own() {
        let (l, f) = of_theme(THEME, "Bank deck").unwrap();
        assert_eq!((l.name.as_str(), l.main(), l.colours[1].0, f.as_str()), ("Bank deck", 0x7A003C, 0xFFD200, "Verdana"));
        assert!(of_theme("<a:theme/>", "x").is_err());
    }

    #[test]
    fn a_file_that_is_no_presentation_is_refused_in_words() {
        let p = std::env::temp_dir().join(format!("mp_not_a_deck_{}.pptx", std::process::id()));
        std::fs::write(&p, b"hello").unwrap();
        let e = format!("{:#}", read(&p).unwrap_err());
        std::fs::remove_file(&p).unwrap();
        assert!(e.contains("is not a PowerPoint file that can be read"), "{e}");
    }
}
