//! Working copies of a CSV in the temp folder: one with its broken lines joined, one in UTF-8. A copy belongs to one file: two
//! months called `deposits.csv` in two folders never share it, and a reader never sees a copy that is half written.
use crate::engine::{ByteLoop, CountingReader};
use anyhow::{Context, Result};
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const HEALED: &str = "healed_";
const UTF8: &str = "utf8_";
const PART: &str = ".part";
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 3600);
static NEXT_PART: AtomicU64 = AtomicU64::new(0);

fn hash_of(v: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// The copy of `input` made with `options`: written by `write` when the file has none yet, or was changed since.
fn copy_of(kind: &str, input: &Path, options: (u8, usize), temp_dir: &Path, write: impl FnOnce(&mut BufWriter<File>) -> Result<()>) -> Result<PathBuf> {
    let meta = std::fs::metadata(input).with_context(|| format!("Failed to open {:?}", input))?;
    let full = std::fs::canonicalize(input).unwrap_or_else(|_| input.to_path_buf());
    let changed = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos());
    let source = format!("{kind}{:016x}_", hash_of((&full, options)));
    let name: String = input.file_name().unwrap_or_default().to_string_lossy().chars().take(60).collect();
    let copy = temp_dir.join(format!("{source}{:016x}_{name}", hash_of((meta.len(), changed))));
    if copy.is_file() {
        return Ok(copy);
    }
    let part = temp_dir.join(format!("{source}{}_{}{PART}", std::process::id(), NEXT_PART.fetch_add(1, Ordering::Relaxed)));
    let written = File::create(&part).with_context(|| format!("Failed to create {:?}", part)).and_then(|f| {
        let mut writer = BufWriter::new(f);
        write(&mut writer)?;
        writer.flush().with_context(|| format!("Failed to write {:?}", part))
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&part, &copy) {
        let _ = std::fs::remove_file(&part);
        // another read of the same file made the same copy first (Windows does not replace a file in use)
        if !copy.is_file() {
            return Err(e).with_context(|| format!("Failed to write {:?}", copy));
        }
    }
    // the copies of what this file held before
    remove_copies(temp_dir, |p, n| p != copy && n.starts_with(&source) && !n.ends_with(PART));
    Ok(copy)
}

fn remove_copies(temp_dir: &Path, unwanted: impl Fn(&Path, &str) -> bool) {
    let Ok(rd) = std::fs::read_dir(temp_dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_file() && unwanted(&p, &e.file_name().to_string_lossy()) {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// At start-up: deletes the copies written more than a week ago. They are made again when they are needed.
pub fn clean_old_copies(temp_dir: &Path) {
    remove_copies(temp_dir, |p, n| {
        (n.starts_with(HEALED) || n.starts_with(UTF8)) && std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > KEEP_FOR)
    });
}

/// Joins physical lines until each record has as many unquoted separators as the header.
/// The first `skip_rows` lines (titles above the header) are dropped.
pub fn heal_broken_csv_file(input_path: &Path, temp_dir: &Path, separator: u8, skip_rows: usize) -> Result<PathBuf> {
    copy_of(HEALED, input_path, (separator, skip_rows), temp_dir, |writer| {
        let counter = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let reader = BufReader::new(CountingReader { inner: File::open(input_path)?, counter: counter.clone() });
        let sep = separator as char;
        let mut progress = ByteLoop::new("Healing broken lines", input_path);

        let mut lines = reader.lines().skip(skip_rows);
        let Some(Ok(header)) = lines.next() else {
            anyhow::bail!("CSV file is empty");
        };
        let expected = count_unquoted(&header, sep);
        writeln!(writer, "{}", header)?;

        let mut pending_line = String::new();
        for line_res in lines {
            let line = line_res?;
            // bytes the reader has taken from the file so far
            progress.reach(counter.get());
            if pending_line.is_empty() {
                pending_line = line;
            } else {
                pending_line.push(' ');
                pending_line.push_str(line.trim());
            }

            if count_unquoted(&pending_line, sep) >= expected {
                writeln!(writer, "{}", pending_line)?;
                pending_line.clear();
            }
        }
        if !pending_line.is_empty() {
            writeln!(writer, "{}", pending_line)?;
        }
        progress.reach(counter.get());
        Ok(())
    })
}

pub(crate) fn count_unquoted(s: &str, sep: char) -> usize {
    let mut in_quotes = false;
    let mut count = 0;
    for c in s.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c == sep && !in_quotes {
            count += 1;
        }
    }
    count
}

/// Windows-1252 to text: 0x00-0x7F and 0xA0-0xFF are the same code points; 0x80-0x9F use the
/// Windows-1252 table (the five unassigned bytes map to the C1 code point of the same value).
pub fn decode_windows_1252(bytes: &[u8]) -> String {
    const HIGH: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022,
        0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => char::from_u32(HIGH[(b - 0x80) as usize]).unwrap_or('\u{FFFD}'),
            _ => b as char,
        })
        .collect()
}

/// Writes a Windows-1252 file as UTF-8 into the temp folder and returns the copy's path.
pub(crate) fn transcode_windows_1252(input_path: &Path, temp_dir: &Path) -> Result<PathBuf> {
    copy_of(UTF8, input_path, (0, 0), temp_dir, |writer| {
        let mut reader = File::open(input_path).with_context(|| format!("Failed to open {:?}", input_path))?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut progress = ByteLoop::new("Converting the file's encoding", input_path);
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                return Ok(());
            }
            writer.write_all(decode_windows_1252(&buf[..n]).as_bytes())?;
            progress.add(n);
        }
    })
}
