# v6 P2: Python editor and Python step

The plan line: "Runner: separate process, Parquet in and out, time limit, Cancel, output and errors panel. 'Python step' in the pipeline, recorded and replayable." The owner also asked to remove the old right-panel SQL tab that E4 kept.

## Chosen
- **Runner** (`src/python/runner.rs`, the only place that starts Python): the table is written as Parquet into a folder per run under the system temp folder, the pack's Python runs `run.py` (`-I -X utf8`, no console window on Windows), which loads the helper module, gives the script `df` (a Polars DataFrame) and `pl`, runs it, and writes the result Parquet. The app reads it back. A crash in Python never takes the app down.
- **Helper**: `pivotry.table()` and `pivotry.output(...)` (the same module also answers to `microparquet`). `output` takes a Polars DataFrame or LazyFrame or a pandas DataFrame; anything else is refused in words. With no `output(...)` call the result is `df`. `table("x")` for another table is refused plainly: a Python step reads only the table it runs on, so it replays the same on next month's file (the prototype's example names its demo table `alco_deposits`).
- **Errors**: the runner writes the error as JSON; the message is "Python stopped at line N of the script: Kind: message". What the script printed (and the traceback) is kept and shown under the result as "Printed output".
- **Time limit** 120 s (`python::TIME_LIMIT`). **Cancel**: Run Script turns into "■ Cancel" while it runs; Cancel kills Python and says nothing changed. Closing the editor cancels a run.
- **Python step** `TransformStep::PythonScript { script }` (step language `Table.Python(Prev, "…")`, guide entry, Python export with a small stand-in for the helper). It goes through the one change path (`push_step_to_active_tab`), so undo, the step log and replay see it. **Format is now version 11** (the new step); fixtures and version tests moved to 11.
- **Reuse**: a run with the same script and the same input table (checked by a BLAKE3 hash of the Parquet bytes) reuses the last good result in this app session, because the pipeline is recomputed often and a Python start costs 1 to 2 s. The numbers cannot differ for the same input.
- **Save as Step runs the script first**; a script that stops is never added.
- **Python is looked for only when the editor opens** (`python::check`, files only) or when a pipeline reaches a Python step. If it cannot be used, the editor shows `python::message` (what failed, what to ask IT); a Python step stops its table with that message (never skipped). Every other page works.
- **Editor**: the step editor dialog with `Kind::Python` (same as E4's SQL editor): badge "Python IDE", title "Polars / Pandas Script Editor", Import .py / Export .py, Tidy / Format, Copy, Paste (greyed), ? Helper, ▶ Run Script, Save as Step, ✕. Python colours from `src/python/syntax.rs` (the prototype's keyword and function lists). Snippets are the prototype's three made from the open table's columns (new column, total by group, top-5 share) plus "Work in pandas". "Tables and columns" shows `df` and its columns. Ctrl+Enter runs.
- **Old SQL side panel removed**: `RightTab::Sql`, `src/ui/sql.rs`, `CommandId::ToggleSql`, the "SQL panel" ribbon button and the toolbar SQL button are deleted; `TabState.sql_history` and `sql_error` too. The SQL editor keeps the check-then-add path (`run_sql_query`, `apply_sql_checked`, now in `sql_editor.rs`). The Phase 6 render tests that used the panel now drive the SQL editor (12-line query saved as a step and opened as a tab, bad query, Ctrl+K), and the side-panel tests count three tabs.

## Not matched with the prototype (tell the owner)
- **Printed output box** under the result is new: the prototype has no output panel, the plan asks for one.
- **Run Script → Cancel** while running is new (the plan asks for Cancel; the prototype has none).
- **"✨"** dropped from Tidy / Format (as in the other editors: the fonts have no emoji).
- **Paste** greyed, as in the SQL and step editors (egui cannot read the clipboard on a click; Ctrl+V works in the text).
- **No suggestions box** in the Python editor (the prototype's box offers column names; E3's box knows the step language only).
- **Result line** says "Ran in N ms · N rows returned" (prototype "Executed in 3.2ms · … · Reconciled": there is no reconciliation of a script's result).
- **Starter script** is a short example for any table, not the prototype's ALCO script.

## For later sessions
- P3: `pivotry.show(fig)` and Python charts. P4: packages dialog. P5: ask before running Python from someone else's project; Viewer mode.
- A Python step cannot be cancelled while the pipeline recomputes (only the time limit applies there); the editor's run can.
