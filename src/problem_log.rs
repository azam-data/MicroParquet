//! `problem_log.txt` beside the app's settings: where in the program a fault happened, with the time and the version, so that it can be
//! found and put right. It holds no data of the user: a fault's message is cut before the part that quotes a value.

use std::io::Write;
use std::path::{Path, PathBuf};

pub const FILE: &str = "problem_log.txt";
/// A log over this size starts again, so it never fills the folder.
const MOST: u64 = 200 * 1024;

/// From now on every fault (panic) of the program writes one line to the log in `root`.
pub fn start(root: &Path) {
    let (file, before): (PathBuf, _) = (root.join(FILE), std::panic::take_hook());
    std::panic::set_hook(Box::new(move |fault| {
        let said = fault.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| fault.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let place = fault.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        add(&file, &place, &said);
        before(fault);
    }));
}

/// One line of the log. Failing to write it is no reason for another fault.
pub fn add(file: &Path, place: &str, said: &str) {
    let fresh = std::fs::metadata(file).is_ok_and(|m| m.len() > MOST);
    let opened = std::fs::OpenOptions::new().create(true).append(!fresh).write(true).truncate(fresh).open(file);
    if let Ok(mut f) = opened {
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(f, "{when} | {} {} | {place} | {}", crate::edition::APP_NAME, crate::edition::APP_VERSION, without_values(said));
    }
}

/// The message up to the first quotation: what is quoted can be a value of the user's data.
fn without_values(said: &str) -> String {
    let end = said.find(['`', '"', '\'', '\n']).unwrap_or(said.len());
    said[..end].trim().chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_is_noted_without_the_values_it_quotes() {
        let file = std::env::temp_dir().join(format!("mp_problem_log_{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&file);
        add(&file, "src/a.rs:7", "byte index 3 is not a char boundary; it is inside `Karim & Sons 1234`");
        add(&file, "src/b.rs:9", "index out of bounds: the len is 2 but the index is 5");
        let text = std::fs::read_to_string(&file).expect("written");
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains("src/a.rs:7") && text.contains("not a char boundary") && text.contains("the index is 5"));
        assert!(!text.contains("Karim"));
        // a log that grew too big starts again
        std::fs::write(&file, vec![b'x'; MOST as usize + 1]).expect("written");
        add(&file, "src/c.rs:1", "again");
        assert_eq!(std::fs::read_to_string(&file).expect("read").lines().count(), 1);
        let _ = std::fs::remove_file(&file);
    }
}
