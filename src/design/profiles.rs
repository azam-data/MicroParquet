//! The user's own colour profiles: five colours and a name, one file each in the folder `themes` of the data folder
//! (Settings ▸ House colours ▸ Colour profile). The first colour is the main one (buttons, links, the first chart colour); all
//! five are the first chart colours. The ready-made profiles are [`ThemePreset`]s and have no file.

use super::engine::{
    colour_distance, contrast_ratio, derive_palette, load_theme, save_theme, simulate_cvd, CvdKind, ThemePreset, ThemeSpec, MIN_FILL_CONTRAST, MIN_TEXT_CONTRAST,
};
use super::tokens::Rgb;
use anyhow::{anyhow, bail, Context, Result};
use std::path::Path;

/// How many colours a profile has.
pub const COLOURS: usize = 5;
/// The longest name of a profile.
pub const MAX_NAME: usize = 40;
/// Two colours closer than this, to a full-colour or a colour-blind reader, are said to look alike.
const LOOK_ALIKE: f64 = 42.0;
/// A main colour this close to the warning red is pointed out.
const NEAR_WARNING: f64 = 60.0;

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn preset(name: &str) -> Option<ThemePreset> {
    ThemePreset::ALL.into_iter().find(|p| same(p.label(), name))
}

/// The user's profiles in `dir`, by name, and a line for each file that could not be read.
pub fn list(dir: &Path) -> (Vec<ThemeSpec>, Vec<String>) {
    let (mut found, mut problems) = (Vec::<ThemeSpec>::new(), Vec::new());
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (found, problems),
        Err(e) => return (found, vec![format!("The colour profiles in {} could not be read: {e}", dir.display())]),
    };
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    for f in files {
        match load_theme(&f) {
            Ok(s) if s.name.trim().is_empty() || preset(&s.name).is_some() || found.iter().any(|o| same(&o.name, &s.name)) => {
                problems.push(format!("{} is not shown: its name '{}' is empty or used by another profile.", f.display(), s.name));
            }
            Ok(s) => found.push(s),
            Err(e) => problems.push(format!("{e:#}")),
        }
    }
    found.sort_by_key(|s| s.name.to_lowercase());
    (found, problems)
}

/// The profile called `name`: a ready-made one, or one of the user's in `dir`.
pub fn find(dir: &Path, name: &str) -> Result<ThemeSpec> {
    if let Some(p) = preset(name) {
        return Ok(p.to_spec());
    }
    let (own, problems) = list(dir);
    own.into_iter().find(|s| same(&s.name, name)).ok_or_else(|| match problems.first() {
        Some(p) => anyhow!("The colour profile '{name}' could not be opened. {p}"),
        None => anyhow!("The colour profile '{name}' was not found in {}.", dir.display()),
    })
}

/// The five colours a profile shows on the light theme: what a copy of it starts with.
pub fn five(spec: &ThemeSpec) -> [Rgb; COLOURS] {
    let shown = derive_palette(spec, false).0.data.series;
    let mut out = [shown[0]; COLOURS];
    for (i, c) in out.iter_mut().enumerate() {
        // the colours as they were typed, where the profile has its own
        *c = spec.series.get(i).and_then(|h| Rgb::from_hex(h)).unwrap_or(shown[i]);
    }
    if let Some(main) = Rgb::from_hex(&spec.brand) {
        out[0] = main;
    }
    out
}

/// `base` under a new name with these five colours; what else it holds (more chart colours, status colours) stays.
pub fn with_five(base: &ThemeSpec, name: &str, five: &[Rgb; COLOURS]) -> ThemeSpec {
    let mut series: Vec<String> = five.iter().map(|c| c.hex()).collect();
    series.extend(base.series.iter().skip(COLOURS).cloned());
    ThemeSpec { name: name.trim().to_string(), brand: five[0].hex(), series, ..base.clone() }
}

/// Reads a colour as a person types it: #FF69B4, ff69b4 or the short #F6B.
pub fn parse_colour(text: &str) -> Option<Rgb> {
    let t = text.trim().trim_start_matches('#');
    if t.len() == 3 && t.is_ascii() {
        return Rgb::from_hex(&t.chars().flat_map(|c| [c, c]).collect::<String>());
    }
    Rgb::from_hex(t)
}

/// Why `name` can't be the name of a profile. `was` is the name the profile being changed has now.
pub fn name_problem(dir: &Path, name: &str, was: Option<&str>) -> Option<String> {
    let n = name.trim();
    if n.is_empty() {
        return Some("Type a name for the profile.".to_string());
    }
    if n.chars().count() > MAX_NAME {
        return Some(format!("The name is too long: {MAX_NAME} letters at most."));
    }
    if preset(n).is_some() {
        return Some(format!("'{n}' is a ready-made profile. Choose another name."));
    }
    let own = |other: &str| was.is_some_and(|w| same(w, other));
    // (a name that differs only in signs a file name can't have would write over the other one's file)
    let file = crate::paths::default_export_file_name(n, "json").to_lowercase();
    let mine = was.and_then(|w| file_holding(dir, w));
    let file_taken = std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().to_lowercase() == file && Some(e.path()) != mine);
    let taken = file_taken || list(dir).0.iter().any(|s| same(&s.name, n) && !own(&s.name));
    taken.then(|| format!("There is already a profile called '{n}'. Choose another name."))
}

/// The file that holds the profile `name` now.
fn file_holding(dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    entries.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")) && load_theme(p).is_ok_and(|s| same(&s.name, name)))
}

/// Saves a profile; `was` is its name before the change (none: a new one). Nothing else is written over.
pub fn save(dir: &Path, spec: &ThemeSpec, was: Option<&str>) -> Result<()> {
    if let Some(p) = name_problem(dir, &spec.name, was) {
        bail!(p);
    }
    let old = was.and_then(|w| file_holding(dir, w));
    let new = save_theme(dir, spec)?;
    if let Some(old) = old {
        // (the same file under another case on Windows is the file just written)
        let one_file = matches!((old.canonicalize(), new.canonicalize()), (Ok(a), Ok(b)) if a == b);
        if !one_file {
            std::fs::remove_file(&old).with_context(|| format!("The profile was saved, but its old file {} could not be removed", old.display()))?;
        }
    }
    Ok(())
}

/// Deletes the user's profile `name`.
pub fn delete(dir: &Path, name: &str) -> Result<()> {
    let f = file_holding(dir, name).ok_or_else(|| anyhow!("The colour profile '{name}' was not found in {}.", dir.display()))?;
    std::fs::remove_file(&f).with_context(|| format!("Could not delete {}", f.display()))
}

/// A name for a copy of `name` that no profile has yet: "Hot pink copy", "Hot pink copy 2" and so on.
pub fn copy_name(dir: &Path, name: &str) -> String {
    let stem: String = name.chars().take(MAX_NAME - 10).collect();
    let first = format!("{} copy", stem.trim());
    std::iter::once(first.clone()).chain((2..).map(|n| format!("{first} {n}"))).find(|n| name_problem(dir, n, None).is_none()).unwrap_or(first)
}

/// What the app does with the five colours, and what may be hard to read. The choice stays the user's: nothing here refuses it.
pub fn advice(spec: &ThemeSpec) -> Vec<String> {
    let mut out = Vec::new();
    let colours = five(spec);
    for (dark, word, shade) in [(false, "light", "deeper"), (true, "dark", "lighter")] {
        let p = derive_palette(spec, dark).0;
        if contrast_ratio(colours[0], p.surfaces.surface) < MIN_TEXT_CONTRAST {
            out.push(format!("In the {word} theme, buttons and links use a {shade} shade of colour 1 ({}), so words stay easy to read.", p.brand.brand.hex()));
        }
        let faint: Vec<String> = (0..COLOURS).filter(|&i| contrast_ratio(colours[i], p.surfaces.surface) < MIN_FILL_CONTRAST).map(|i| (i + 1).to_string()).collect();
        if !faint.is_empty() {
            let (noun, verb) = if faint.len() == 1 { ("Colour", "is") } else { ("Colours", "are") };
            out.push(format!("{noun} {} {verb} hard to see in the {word} theme, so charts there use a {shade} shade.", faint.join(", ")));
        }
        if colour_distance(p.brand.brand, p.status.bad.fg) < NEAR_WARNING {
            out.push(format!("In the {word} theme, colour 1 is close to the red of warnings."));
        }
    }
    let near = |a: Rgb, b: Rgb| colour_distance(a, b) < LOOK_ALIKE;
    for i in 0..COLOURS {
        for j in i + 1..COLOURS {
            let (a, b) = (colours[i], colours[j]);
            if near(a, b) {
                out.push(format!("Colours {} and {} look alike in a chart.", i + 1, j + 1));
            } else if CvdKind::ALL.iter().any(|&k| near(simulate_cvd(a, k), simulate_cvd(b, k))) {
                out.push(format!("Colours {} and {} look alike to colour-blind readers.", i + 1, j + 1));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("mp_profiles_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn colours(hex: [&str; COLOURS]) -> [Rgb; COLOURS] {
        hex.map(|h| parse_colour(h).expect("a colour"))
    }

    const PINKS: [&str; COLOURS] = ["#FF69B4", "#0E7C66", "#D97706", "#6D4AC4", "#0284C7"];

    #[test]
    fn a_profile_is_saved_found_renamed_and_deleted() {
        let d = folder("round");
        let base = ThemePreset::Teal.to_spec();
        let mine = with_five(&base, " My pink ", &colours(PINKS));
        save(&d, &mine, None).expect("saved");
        let back = find(&d, "my PINK").expect("found in any case");
        assert_eq!((back.name.as_str(), five(&back)), ("My pink", colours(PINKS)));
        // a name can't be used twice, nor a ready-made one
        for taken in ["my pink", "Hot pink", "", "My pink "] {
            assert!(name_problem(&d, taken, None).is_some(), "'{taken}'");
            assert!(save(&d, &ThemeSpec { name: taken.into(), ..mine.clone() }, None).is_err());
        }
        save(&d, &ThemeSpec { name: "ALCO".into(), ..mine.clone() }, Some("My pink")).expect("renamed");
        assert_eq!(list(&d).0.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), ["ALCO"], "the old file is gone");
        // two names that would share one file
        save(&d, &ThemeSpec { name: "A:B".into(), ..mine.clone() }, None).expect("saved");
        assert!(name_problem(&d, "A?B", None).is_some());
        assert_eq!(copy_name(&d, "Hot pink"), "Hot pink copy");
        delete(&d, "ALCO").expect("deleted");
        assert!(find(&d, "ALCO").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_damaged_profile_is_named_and_the_others_still_open() {
        let d = folder("damaged");
        save(&d, &with_five(&ThemePreset::Teal.to_spec(), "Good", &colours(PINKS)), None).expect("saved");
        std::fs::write(d.join("bad.json"), "{\"name\":\"Bad\",\"brand\":\"#FF69B4\",\"series\":[\"pinkish\"]}").expect("written");
        let (own, problems) = list(&d);
        assert_eq!(own.len(), 1);
        assert!(problems.len() == 1 && problems[0].contains("pinkish"), "{problems:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn colours_are_read_as_people_type_them() {
        let pink = Rgb::new(0xFF, 0x69, 0xB4);
        for t in ["#FF69B4", "ff69b4", "  #ff69b4 "] {
            assert_eq!(parse_colour(t), Some(pink), "{t}");
        }
        assert_eq!(parse_colour("#F6B"), Some(Rgb::new(0xFF, 0x66, 0xBB)));
        for t in ["", "#FF69B", "pink", "#GG69B4", "\u{9ed2}\u{9ed2}", "\u{9ed2}"] {
            assert_eq!(parse_colour(t), None, "{t}");
        }
    }

    #[test]
    fn charts_draw_the_five_colours_as_chosen_and_buttons_stay_readable() {
        let spec = with_five(&ThemePreset::RoyalBlue.to_spec(), "Mine", &colours(PINKS));
        for dark in [false, true] {
            let p = derive_palette(&spec, dark).0;
            assert_eq!(p.data.series[..COLOURS], colours(PINKS), "dark={dark}");
            assert!(contrast_ratio(p.text.on_brand, p.brand.brand) >= MIN_TEXT_CONTRAST);
            assert!(contrast_ratio(p.brand.brand, p.surfaces.surface) >= MIN_TEXT_CONTRAST);
            for i in 0..8 {
                for j in i + 1..8 {
                    assert_ne!(p.data.series[i], p.data.series[j], "dark={dark}: eight different colours");
                }
            }
        }
        // on the dark card hot pink is itself; on the white one it is a deeper pink, not a grey one
        assert_eq!(derive_palette(&spec, true).0.brand.brand, colours(PINKS)[0]);
        let b = derive_palette(&spec, false).0.brand.brand;
        assert!(b.r > 200 && b.g < 40, "{}", b.hex());
        assert_eq!(advice(&spec).len(), 1, "{:?}", advice(&spec));
    }

    #[test]
    fn a_profile_with_a_ready_made_main_colour_keeps_it_in_the_dark_theme() {
        // royal blue's own dark accent is amber; a user who picked blue must see blue
        let spec = with_five(&ThemePreset::RoyalBlue.to_spec(), "Mine", &five(&ThemePreset::RoyalBlue.to_spec()));
        let b = derive_palette(&spec, true).0.brand.brand;
        assert!(b.b > b.r, "{}", b.hex());
    }

    #[test]
    fn hot_pink_is_readable_and_its_warnings_stand_apart() {
        let spec = ThemePreset::HotPink.to_spec();
        assert_eq!(derive_palette(&spec, true).0.brand.brand, Rgb::new(0xFF, 0x69, 0xB4));
        for dark in [false, true] {
            let p = derive_palette(&spec, dark).0;
            let bad = p.status.bad.fg;
            assert!(colour_distance(bad, p.brand.brand) >= 130.0, "dark={dark}: {} beside {}", bad.hex(), p.brand.brand.hex());
            assert!(CvdKind::ALL.iter().all(|&k| colour_distance(simulate_cvd(bad, k), simulate_cvd(p.brand.brand, k)) >= 100.0));
            assert!(colour_distance(bad, p.status.warn.fg) >= 100.0);
            // the other ready-made profiles keep the usual red
            let usual = if dark { "#F87171" } else { "#C22935" };
            for other in ThemePreset::ALL.into_iter().filter(|p| *p != ThemePreset::HotPink) {
                assert_eq!(derive_palette(&other.to_spec(), dark).0.status.bad.fg.hex(), usual, "{other:?} dark={dark}");
            }
        }
    }
}
