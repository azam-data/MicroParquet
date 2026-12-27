//! The made-up tables the trial's requests are about. Every value comes from a formula on the row number, so each run has the
//! same tables and nothing in them is, or looks like, a real customer.

use anyhow::Context;
use micro_parquet::models::ColDataType;
use micro_parquet::step_replay::replay_source;
use micro_parquet::tab_source::TabSource;
use std::path::Path;

pub struct Table {
    pub name: &'static str,
    pub source: TabSource,
    /// The first rows of the file as written, for the model to see how the values look.
    pub sample: String,
}

fn pick<'a>(list: &[&'a str], i: usize) -> &'a str {
    list.get(i % list.len().max(1)).copied().unwrap_or_default()
}

fn accounts() -> String {
    let mut s = String::from("Account_No,Branch,Product,Side,Segment,Status,Officer,Open_Date,Maturity_Date,Balance,Limit,Rate_Pct\n");
    for i in 0..60usize {
        let product = pick(&["Savings", "Term Deposit", "SME Loan", "Current", "Home Loan"], i * 7 + i / 5);
        let loan = product.ends_with("Loan");
        let dated = loan || product == "Term Deposit";
        let maturity = if dated { format!("{}-{:02}-{:02}", 2026 + (i * 5) % 6, (i * 7) % 12 + 1, (i * 11) % 28 + 1) } else { String::new() };
        let balance = 50_000.0 + ((i * 7919) % 9973) as f64 * 812.25;
        let limit = if loan { format!("{:.2}", (balance * 1.4 / 100_000.0).ceil() * 100_000.0) } else { String::new() };
        let rate = if product == "Current" { 0.0 } else { 3.5 + ((i * 13) % 37) as f64 * 0.25 };
        s.push_str(&format!(
            "AC{:04},{},{product},{},{},{},{},{}-{:02}-{:02},{maturity},{balance:.2},{limit},{rate:.2}\n",
            1001 + i,
            pick(&["DHK", "CTG", "SYL", "KHL"], i * 3 + i / 7),
            if loan { "Asset" } else { "Liability" },
            pick(&["Retail", "SME", "Corporate"], i + i / 4),
            pick(&["ACT", "ACT", "DMT", "ACT", "CLS"], i * 3 + i / 9),
            pick(&["Rina", "Tanvir", "", "Mitu"], i + i / 6),
            2015 + (i * 3) % 11,
            (i * 5) % 12 + 1,
            (i * 13) % 28 + 1,
        ));
    }
    s
}

fn imported() -> String {
    // text that needs cleaning: spaces, amounts as text, dates as text, branch written once per group, repeated rows
    let mut s = String::from("Branch,Customer,Code,Amount_Text,Txn_Date\n");
    for i in 0..24usize {
        let branch = if i % 6 == 0 { pick(&["Dhaka", "Sylhet", "Khulna", "Bogura"], i / 6) } else { "" };
        let k = if i % 8 == 7 { i - 1 } else { i };
        let name = pick(&["  Nodi Traders", "Akash  Stores ", "Padma Foods", "rupali textiles", " Meghna   Steel"], k);
        let branch = if i % 8 == 7 && i % 6 != 0 { "" } else { branch };
        s.push_str(&format!("{branch},{name},{}-{}-{:02},\"{},{:03}.50\",{:02}/{:02}/2026\n", pick(&["DHK", "SYL", "KHL"], k), pick(&["SB", "TD"], k), k % 9 + 1, k % 9 + 1, (k * 137) % 1000, (k * 5) % 27 + 1, k % 6 + 1));
    }
    s
}

fn sales() -> String {
    let mut s = String::from("Month,Region,Channel,Product,Units,Amount,Returns\n");
    let mut i = 0usize;
    for m in 1..=12usize {
        for region in ["North", "South", "East"] {
            for channel in ["Online", "Shop"] {
                let units = 40 + (i * 37) % 90;
                s.push_str(&format!("2026-{m:02}-01,{region},{channel},{},{units},{:.2},{:.2}\n", pick(&["Rice", "Oil", "Tea", "Salt"], i + i / 4), units as f64 * (55.0 + ((i * 17) % 40) as f64), ((i * 29) % 11) as f64 * 120.0));
                i += 1;
            }
        }
    }
    s
}

fn wide() -> String {
    let mut s = String::from("Region,Jan,Feb,Mar\n");
    for (i, r) in ["North", "South", "East", "West"].iter().enumerate() {
        s.push_str(&format!("{r},{},{},{}\n", 120 + i * 15, 135 + i * 9, 150 + i * 21));
    }
    s
}

const BRANCHES: &str = "Branch_Code,Branch_Name,Region\nDHK,Dhaka Main,Central\nCTG,Agrabad,East\nSYL,Zindabazar,East\nKHL,Khulna Road,South\n";

/// Writes the tables as CSV files in `dir` and reads them the way the app opens a file.
pub fn make(dir: &Path) -> anyhow::Result<Vec<Table>> {
    std::fs::create_dir_all(dir).with_context(|| format!("The folder {} could not be made.", dir.display()))?;
    let mut out = Vec::new();
    for (name, text) in [("Accounts", accounts()), ("Import", imported()), ("Sales", sales()), ("Wide", wide()), ("Branches", BRANCHES.to_string())] {
        let path = dir.join(format!("{name}.csv"));
        std::fs::write(&path, &text).with_context(|| format!("{} could not be written.", path.display()))?;
        let sample = text.lines().take(5).collect::<Vec<_>>().join("\n");
        let mut source = replay_source(&path, None)?;
        // the app reads these dates and amounts by itself; here they stay text, as when a person sets the column so
        if let TabSource::SingleFile { config, .. } = &mut source {
            for c in config.columns.iter_mut().filter(|c| c.name == "Txn_Date" || c.name == "Amount_Text") {
                c.dtype = ColDataType::Utf8;
            }
        }
        out.push(Table { name, source, sample });
    }
    Ok(out)
}
