# Pivotry

**Offline BI for people who outgrew Excel pivots.**

Pivotry is a fast, single-file desktop BI workstation built in Rust on Polars and egui. It opens spreadsheets, CSVs, Parquet files, JSON/NDJSON, HTML tables, and folders of files on an ordinary 8 GB laptop—with no server, no account, no internet connection needed, and no telemetry.

> **Project promise — nothing leaves the machine.** Pivotry works offline. It goes online only when you ask it to fetch a table from a web page ("From web"). Every data source is imported as a local snapshot; every chart, dashboard, HTML export, PowerPoint deck, and vector PDF is generated locally on your computer.
>
> **Strict about bad data ("fail loudly").** Blank, zero, text-in-a-number-column, merged Excel cells, and ambiguous dates are shown plainly—never silently turned into zero.

---

## The six-verb flow

No step is compulsory. Many users only do **Connect → Explore → Share**.

| Step | What you do | Where it lives |
| --- | --- | --- |
| **Connect** | Open CSV, Parquet, Excel (`.xlsx`), JSON/NDJSON, HTML `<table>` files, tables of a web page, clipboard pastes, or a folder of files—or start from one of 3 built-in offline sample datasets. | **Home** & **Data** |
| **Explore** | Click **Explore this table** for an instant, reconciled 6–12 tile starter dashboard with distributions, trends, top movers, and outliers. | **Data** & **Dashboard studio** |
| **Prepare** | Clean and shape tables with recorded, undoable steps (filter, sort, join, stack, calc/conditional columns, SQL editor, name normaliser) and exportable Python recipes. | **Data** |
| **Model** | Optionally link tables, check duplicate keys, configure a shared calendar, and define reusable **Measures** (Stock, Flow, Ratio) with time-intelligence presets and Red/Amber/Green target bands. | **Model** & **Measures** |
| **Build** | Build interactive charts (including Combo, Funnel, Gauge, Bullet, Radar, Pareto, and Small Multiples), 5+-level Excel-style Nested pivots, and KPI cards, then place them by reference in **Dashboard studio** (screen) or **Report studio** (A4/Letter paginated paper reports with repeating table headers, live measure numbers, and Table of Contents). | **Visuals**, **Dashboard studio**, **Report studio** |
| **Share** | Present full-screen, switch to read-only **Viewer** mode, or export self-contained interactive HTML, editable PowerPoint (`.pptx`), print-safe vector PDF, Excel (`.xlsx`), CSV, or Parquet. | **Present** & **Export** |

---

## Why Pivotry (and what it is not)

**Compared with traditional BI tools:** Pivotry ships as a single portable executable (`pivotry.exe` or `Pivotry.app`) designed to stay fast and calm on an 8 GB laptop, with a unified colour-blind-safe design system, Power BI theme JSON import, and strict data-honesty checks.

**What Pivotry is not:**
- **Not a server or cloud portal.** Sharing happens via self-contained files (HTML, PDF, PowerPoint, Excel, or `.pvbi` / `.mpbi` project files) and read-only Viewer mode.
- **No live database queries yet.** All sources import as reproducible local snapshots; SQLite, ODBC, PostgreSQL, and MySQL snapshot connectors are planned for a future wave.
- **No telemetry or auto-updaters.** Nothing phones home.

---

## MicroParquet is the banking edition

Pivotry and **MicroParquet** share the same Rust core and 6-panel UI in one repository. **MicroParquet** adds treasury, ALM, IRRBB, LCR/NSFR, loan classification, IFRS 9 ECL, and Islamic Mudaraba tools on top of Pivotry (enabled via the `banking` Cargo feature). See [`README.md`](README.md) for MicroParquet details.

Projects saved in MicroParquet (`.mpbi`, or the older `.mpproj`) open cleanly in Pivotry: any banking-specific transform step is preserved verbatim as a greyed-out *Unavailable step* so nothing is silently dropped.

---

## Download (Standard Portable Build)

Portable archives are attached to each [GitHub Release](../../releases):

| Platform | Archive | How to run |
| --- | --- | --- |
| Windows 10/11 (x64) | `Pivotry-Windows-x64-Portable.zip` | Unzip anywhere and run `pivotry.exe`. No admin rights required. |
| macOS (Apple Silicon) | `Pivotry-macOS-AppleSilicon-App.zip` | Unzip and open `Pivotry.app` (first launch: right-click → Open for ad-hoc signed builds). |

On first run, Pivotry creates a `pivotry_data` folder beside the executable for settings, themes, saved schemas, and macros.

---

## Building from source

Requires the Rust stable toolchain. Always pass `--no-default-features` when building Pivotry:

```bash
# Build Pivotry (general BI edition — no banking feature)
cargo build --release --no-default-features --bin pivotry

# Run Pivotry test suite
cargo test --no-default-features --lib --test phase3
```

Attempting to compile `pivotry` with the default `banking` feature enabled is blocked by a compile-time guard in `src/bin/pivotry.rs`.

---

## Licence & Notices

Licensed under the **MIT License** ([`LICENSE`](LICENSE)). Bundled fonts, icons, and third-party libraries (including Apache ECharts 6.1.0) are documented in [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md). Contributions require a Developer Certificate of Origin sign-off (`git commit -s`); see [`CONTRIBUTING.md`](CONTRIBUTING.md).
