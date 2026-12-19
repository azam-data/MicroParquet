# v6 F2 decisions: one change path and the step log

Session F2 of the Pivotry v6 build plan: "Every edit on every page goes through one `apply(change)` function, which feeds Undo/Redo and writes a step-log line (page, time, who, change). The log is saved in the project."

## What was built
- **`src/change.rs` (engine side, no UI):** the step-log line `LogLine { page, at, who, change }`, the one undo stack type `UndoStack<T>` (labelled, 100 levels), and helpers for the time, the user and the Undo/Redo wording.
- **`src/ui/change.rs`:** `Change { page, label, before }` and `MicroParquetApp::apply(change)`, the one change path. It keeps the state before the change on the right undo stack and writes the log line. Helpers on top of it: `edit_tab` (a change to a data tab, applied only when the edit changed something), `apply_measures_change`, `apply_dashboard_change`.
- **Every edit that had undo now goes through `apply`:** data steps (add, edit, move, delete, duplicate, turn off, macro run), filter condition removal, sort removal, pivot layout, summary choice, control column, Visuals shelves, Measures, Dashboard tiles and Auto-Explore, Report edits, logo and Send to report.
- **Undo and Redo write their own lines** ("Undo: Add step: … (table 'Loans')"). The log is a record of what happened, so an undo does not delete the line it takes back. E2's replay reads the log, so it sees the same order the user did.
- **The log is saved in the project** (`step_log`) and comes back when the project opens. Closing a project clears it. A session without a project keeps its log, which goes into the file at the first save.

## Choices
- **Screen code without the app.** The Visuals shelves and the report widgets are drawn by code that only holds `Shell6Ui`. They hand their change to `Shell6Ui::propose_edit`, and the app applies it at the end of the same frame (and before any Undo, and before a save). It is still the one `apply`; only the timing differs.
- **Two undo stacks, one type.** Ctrl+Z on Data still undoes the active table's last change, and elsewhere the last change on the other pages, as before. Merging both into one global stack would change what Ctrl+Z does on Data, which the plan did not ask for. Both stacks are now the same `UndoStack`. `StepHistory` and `GlobalUndoStack` are deleted. The pages stack grew from 50 to 100 levels to match.
- **Who** is the Windows user name (`USERNAME`, else `USER`). With neither set the log says "Unknown user" and does not guess.
- **Time** is local time, `YYYY-MM-DD HH:MM:SS`.
- **Format version 5.** Adding the log changes the file, so by the one-format rule the version goes from 4 to 5 and the fixtures were regenerated (the 3 project fixtures gain `"step_log": []`; the 13 macro fixtures only change their version number, because macros share `PROJECT_VERSION`). A version 4 project saved since F1 is refused as "made by an older version". Every replay hash is unchanged except the two "project bytes after save-open-save" hashes, because the file now has the log.
- **Enforced by a test.** `tests/v6_f2_change_path.rs` fails if any file other than `src/ui/change.rs` pushes to an undo stack or writes the log, or if the old undo code comes back.

## Not done here (for later sessions)
- Edits that had no undo before (Model links and calendar, tab rename and close, settings) are not yet in the log. They need undo states of their own; they join the path when their pages are rebuilt (M1, S1, S3).
- The log has no screen yet. It can be read in the `.mpproj` file (search for `step_log`). The step log editor is E2, and the written step language is E1.
- The `#[serde(default)]` on nested types and the old Group/Pivot step kind (left by F1) belong with E1, which rewrites how steps are stored; F2 did not touch the step types.
