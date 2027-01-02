# MicroParquet

Desktop Parquet/CSV viewer, converter and editor (Rust, eframe/egui 0.29, Polars 0.43) for bank treasury, ALM and finance work in Bangladesh. Outputs feed ALCO packs and Bangladesh Bank returns: a silently wrong number is worse than an error.

## Layout
- `src/models.rs`: types, `TransformStep`, number formats
- `src/engine.rs`: CSV ingestion, schema inference, step compiler, group-by, filters
- `src/banking.rs`: maturity buckets, ΔNII shock, FTP, hygiene audit, reconcile, duration/ΔEVE, provisioning, limit utilisation
- `src/macros.rs`: saved recipes and Python code generation
- `src/project_data.rs`: a project saved with its data files in one locked file (`.mpfull`, `.pvfull`)
- `src/main.rs`: egui UI (large, so grep it; don't read it whole)
- `src/source_copy.rs`, `src/fast_copies.rs`: the working copy of an opened CSV that screen jobs read (exports read the file)
- `src/exporters.rs`, `src/batch.rs`: exports and batch conversion
- `vendor/polars-io`, `vendor/polars-sql`: Polars 0.43.1 with corrections (large Parquet files; SQL totals in HAVING and ORDER BY); why, and when to delete them: `vendor/README.md`
- `portable_data/`: user presets and rule files, next to the executable
- `docs/`: specs for each phase (for example `docs/phase1-spec.md`)

## Commands
- Build: `cargo build --release`. The first build compiles Polars (10–20 min), so never run `cargo clean`.
- While editing: `cargo check`
- Tests: `cargo test` (the calculation tests are in `tests/review.rs`)

## Rules
- Don't upgrade or add dependencies unless the task says so.
- Saved files keep opening (owner decision, 23 Dec 2026; `docs/file-format.md`): a project or recipe file of the first release, or any later one, opens in every newer version with nothing lost. The format number is `file_format::CURRENT` (now 32), shared by projects, recipe files, blueprints, saved charts, runs and packs.
  - Before the first release (`FIRST_RELEASE` was `None`; it is 29 since 29 Dec 2026; Pivotry 0.2.0 and MicroParquet 1.15.0 write 30, Pivotry 0.3.0 and MicroParquet 1.16.0 write 32, and so do 0.4.0 and 1.17.0): a format change raises `CURRENT` and writes the sample files again. Older files are refused with the plain message.
  - After it: a format change raises `CURRENT`, adds one `Upgrade` (the build stops without it) and adds a new sample folder. Never change `FIRST_RELEASE`, or a released format's samples in `tests/fixtures/file_format/`, again.
  - Never add an alias or `#[serde(default)]` just so an older file opens: the upgrade step does that, and fails loudly when it can't. A file from a newer version is always refused ("Update the app").
  - Reading a file never writes to it.
- No `unwrap()`/`expect()`/index-panics on user-data paths. Return `anyhow::Result` with a plain message a banker can act on.
- Fail loudly on bad input (wrong type, unmapped code) instead of defaulting a value.
- Change only what the task needs. Don't reformat untouched files.
- One commit per task, then push.

## Clean code (v6)
- One job per module. New v6 screens go in `src/ui/v6/<page>.rs`, one file per page.
- File size: warn over 1,500 lines, fail over 2,500 (`tests/v6_f1_file_size.rs`). Files already over 2,500 are grandfathered at their size and may not grow.
- Numbers come from the engine, never from screen code. Screen code only lays out and calls the engine.
- Every change goes through the one change path (from F2), so undo, the step log and replay never drift apart.
- Sizes and colours come from the theme, wording from one place; no hard-coded currency, periods or rates.
- Each session adds tests for what it builds, keeps 0 compiler warnings in both editions, and deletes the old code it replaces in the same PR.
- Each v6 session writes `docs/v6-<session>-decisions.md`: what was chosen and why.
- Match the v6 prototype exactly (owner rule, 19 Dec 2026): every UI element is checked against `/mnt/project-files/pivotry/ui-v6/Pivotry-v6.html` (artifact https://claude.ai/artifact/7PK3byhR2cfhLnKZ4PdYwL) and built with its sizes, fonts and weights, colours, spacing, corners, icons and wording. Read the element's markup and CSS first; put the values in the theme with the prototype's name in the comment. Anything egui can't match is listed in the decisions file and told to the owner explicitly in the report, never silently approximated. Where the owner chose otherwise (the 30 px title bar), the owner's choice wins and is noted.

## Python isolation (v6)
- Python lives only in `src/python/`, behind one small interface. No other module imports it or starts `python.exe`.
- Python is looked for only when a Python feature is opened, never at start-up; a missing or blocked Python never delays opening the app or a project.
- If Python cannot start, only Python features stop, with one plain message (what failed, what to ask IT). Every other page works as normal.
- A project with Python steps or charts still opens: charts show their last saved picture with "Python not available, showing the last result"; steps after a Python step are flagged, never silently skipped.
- SQL, step replay, exports and all non-Python charts never need Python. The full test suite must pass with Python absent, apart from the Python tests.

## Domain conventions
- CBS dates are usually D/M/Y. Money is BDT, displayed in Crore (1 Cr = 10,000,000).
- Rates are stored in percent (9.5 = 9.5%). Shocks are in basis points.
- Regulatory rates live in data files with effective dates, never hard-coded.

## Compact instructions
When compacting, keep: the task IDs in progress, which tests pass or fail, deviations from the spec, and open questions for the owner. Drop file contents and build logs.

## Working efficiently
- One or two task IDs per session; resume from the progress file.
- While editing: cargo check, then only the task's tests, e.g.
  cargo test -q --test phase3 w5 2>&1 | tail -40
  cargo test -q --test phase3 w4 2>&1 | tail -40
- Full cargo test once before each commit, piped through tail -40.
- Don't read src/main.rs or other large files whole; grep and read ranges.
- Never paste build logs or test lists into the reply; summarise.
- Lean sessions (owner decision, 24 Nov 2026; they replace stricter rules where the two differ):
  - Stub proofs: prove one or two key tests per task (the ones that pin the main numbers or rules), one stub at a time, restored after each. Name them in the progress file.
  - Pictures: write the light and dark versions, but open only the light one to check it. The owner checks the dark ones.
  - Read only what the task needs: named spec sections, grep for the rest, never a whole large file.
  - Keep the report to the spec's report format, with no narration of the work.
