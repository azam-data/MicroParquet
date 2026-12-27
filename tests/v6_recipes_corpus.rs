//! Not part of the normal run: draws a folder of real recipes with made-up numbers and says how many work. This is how the counts in
//! `docs/v6-recipes-decisions.md` were made.
//! `RECIPE_DIR=<folder> RECIPE_OUT=<folder for the pictures> cargo test --release --test v6_recipes_corpus -- --ignored --nocapture`

use micro_parquet::charts::extended::{compute_closing, extended_layout, resolve};
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::recipes::{library, RecipePick, Takes, KIND};
use micro_parquet::treat_as::Roles;
use polars::prelude::*;

/// The rows a Vega-Lite example names itself: written in it, or in a file of `RECIPE_DATA` (the vega-datasets package).
fn own_rows(text: &str) -> Option<Vec<serde_json::Map<String, serde_json::Value>>> {
    use serde_json::Value;
    fn find(v: &Value) -> Option<&Value> {
        match v {
            Value::Object(m) => m.get("data").filter(|d| d.get("url").is_some() || d.get("values").is_some()).or_else(|| m.iter().filter(|(k, _)| *k != "data").find_map(|(_, v)| find(v))),
            Value::Array(a) => a.iter().find_map(find),
            _ => None,
        }
    }
    let spec: Value = serde_json::from_str(text).ok()?;
    let data = find(&spec)?;
    let rows = match data.get("values") {
        Some(v) => v.clone(),
        None => {
            let url = data["url"].as_str()?;
            let body = std::fs::read_to_string(format!("{}/{}", std::env::var("RECIPE_DATA").ok()?, url.rsplit('/').next()?)).ok()?;
            if url.ends_with(".json") {
                serde_json::from_str(&body).ok()?
            } else {
                let df = CsvReadOptions::default().with_has_header(true).with_infer_schema_length(None).map_parse_options(|p| p.with_separator(if url.ends_with(".tsv") { b'\t' } else { b',' })).into_reader_with_file_handle(std::io::Cursor::new(body)).finish().ok()?;
                let one = |v: AnyValue| match v {
                    AnyValue::Null => Value::Null,
                    AnyValue::String(s) => s.into(),
                    v => v.try_extract::<f64>().map_or(Value::Null, Value::from),
                };
                (0..df.height()).map(|r| Value::Object(df.get_columns().iter().map(|c| (c.name().to_string(), one(c.get(r).unwrap()))).collect())).collect()
            }
        }
    };
    let rows = rows.as_array()?;
    Some(rows.iter().map(|r| r.as_object().cloned().unwrap_or_else(|| [("data".to_string(), r.clone())].into_iter().collect())).collect())
}

fn date(s: &str) -> Option<chrono::NaiveDateTime> {
    use chrono::{NaiveDate, NaiveDateTime};
    for f in ["%Y-%m-%dT%H:%M:%S%.fZ", "%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y/%m/%d %H:%M", "%Y-%m-%d %H:%M", "%d %b %Y %H:%M:%S", "%a, %d %b %Y %H:%M:%S", "%m/%d/%Y %H:%M"] {
        if let Ok(d) = NaiveDateTime::parse_from_str(s.trim(), f) {
            return Some(d);
        }
    }
    let day = ["%Y-%m-%d", "%Y/%m/%d", "%b %d %Y", "%m/%d/%Y", "%m/%d/%y", "%d-%b-%y", "%b %d, %Y"].iter().find_map(|f| NaiveDate::parse_from_str(s.trim(), f).ok());
    day.or_else(|| s.parse::<i32>().ok().filter(|y| (1000..3000).contains(y)).and_then(|y| NaiveDate::from_ymd_opt(y, 1, 1))).and_then(|d| d.and_hms_opt(0, 0, 0))
}

/// A table with a column for each field, named f0, f1…: the example's own numbers, or else four groups, twelve dates and numbers
/// from 1 to 1,000.
fn table(info: &micro_parquet::recipes::RecipeInfo) -> DataFrame {
    let own = own_rows(&info.text);
    let n = 96usize;
    let mut seed = 7u64;
    let mut next = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let mut cols: Vec<Series> = Vec::new();
    for (k, f) in info.fields.iter().enumerate() {
        let name = PlSmallStr::from(format!("f{k}"));
        if let Some(rows) = &own {
            let of = |r: &serde_json::Map<String, serde_json::Value>| r.get(&f.key).cloned().or_else(|| f.key.split('.').try_fold(serde_json::Value::Object(r.clone()), |v, k| v.get(k).cloned())).unwrap_or_default();
            let v: Vec<serde_json::Value> = rows.iter().map(of).collect();
            let number = v.iter().all(|x| x.is_null() || x.is_number());
            cols.push(if f.takes == Takes::Date {
                let ms: Vec<Option<i64>> = v.iter().map(|x| x.as_str().and_then(date).map(|d| d.and_utc().timestamp_millis()).or_else(|| x.as_f64().and_then(|y| if (1000.0..3000.0).contains(&y) { date(&format!("{y}")).map(|d| d.and_utc().timestamp_millis()) } else { Some(y as i64) }))).collect();
                Series::new(name, ms).cast(&DataType::Datetime(TimeUnit::Milliseconds, None)).unwrap()
            } else if number || f.takes == Takes::Number {
                Series::new(name, v.iter().map(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).collect::<Vec<_>>())
            } else {
                Series::new(name, v.iter().map(|x| if x.is_null() { None } else { Some(x.as_str().map_or_else(|| x.to_string(), str::to_string)) }).collect::<Vec<_>>())
            });
            continue;
        }
        cols.push(match f.takes {
            Takes::Number => Series::new(name, (0..n).map(|_| (1.0 + next() * 999.0).round()).collect::<Vec<f64>>()),
            Takes::Date => Series::new(name, (0..n).map(|i| 20_000 + (i as i32 / 4 % 12) * 30).collect::<Vec<i32>>()).cast(&DataType::Date).unwrap(),
            Takes::Any => Series::new(name, (0..n).map(|i| format!("{} {}", ["North", "South", "East", "West", "Hill"][(i / (k + 1)) % 5], k + 1)).collect::<Vec<String>>()),
        });
    }
    DataFrame::new(cols).unwrap()
}

#[test]
#[ignore = "needs a folder of recipes"]
fn a_folder_of_recipes() {
    let dir = std::env::var("RECIPE_DIR").expect("RECIPE_DIR");
    let out = std::env::var("RECIPE_OUT").expect("RECIPE_OUT");
    std::fs::create_dir_all(&out).unwrap();
    let mut files: Vec<_> = walkdir::WalkDir::new(&dir).into_iter().flatten().map(|e| e.into_path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let (mut drawn, mut refused, mut failed) = (0, 0, 0);
    let mut times: Vec<u128> = Vec::new();
    for f in &files {
        let name = f.strip_prefix(&dir).unwrap().display().to_string();
        let started = std::time::Instant::now();
        let info = match library::read_file(f) {
            Ok(i) => i,
            Err(e) => {
                failed += 1;
                println!("FAULT {name}: {e}");
                continue;
            }
        };
        if let Some(why) = info.refused() {
            refused += 1;
            println!("REFUSED {name}: {why}");
            continue;
        }
        let df = table(&info);
        let cols: Vec<(String, DataType)> = df.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
        let mut used = info.as_use();
        // the example's own rows, as they are
        used.every_row |= own_rows(&info.text).is_some();
        used.picks = info.fields.iter().zip(&cols).map(|(f, c)| RecipePick { field: f.key.clone(), column: c.0.clone(), total: f.total }).collect();
        let chart = SavedExtendedChart { kind: KIND.into(), title: name.clone(), recipe: Some(used), ..Default::default() };
        let made = resolve(&chart, &cols, &Roles::default(), None).and_then(|c| compute_closing(df.lazy(), &c, &Roles::default()).map_err(|e| format!("{e:#}"))).and_then(|d| {
            let l = extended_layout(&d, "", egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 420.0)), std::env::var("RECIPE_DARK").is_ok())?;
            Ok((d, l))
        });
        match made {
            Ok((d, l)) => {
                drawn += 1;
                times.push(started.elapsed().as_millis());
                let file = name.replace(['/', ' '], "_");
                std::fs::write(format!("{out}/{file}.svg"), micro_parquet::charts::svg::layout_svg(&l, &name).replacen("<svg ", "<svg style=\"background:#fff\" width=\"700\" height=\"420\" ", 1)).unwrap();
                println!("OK {name}: {} shapes, {} words, {} tips, {} ms {:?}", l.prims.len(), l.texts.len(), l.marks.len(), started.elapsed().as_millis(), d.notes);
            }
            Err(e) => {
                failed += 1;
                println!("FAILED {name}: {e}");
            }
        }
    }
    times.sort();
    println!("{} recipes: {drawn} drawn, {refused} refused with what is missing, {failed} not drawn. Middle time {} ms", files.len(), times.get(times.len() / 2).unwrap_or(&0));
}
