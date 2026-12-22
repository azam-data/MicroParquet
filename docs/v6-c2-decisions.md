# v6 C2: guide pictures and release notes

## What was done
- **Guide notes** (`docs/guide/`): new notes [Sources and next month](guide/sources-and-next-month.md), [Step editor and step language](guide/step-editor.md) and [Python editor, charts and packages](guide/python-editor.md), all with the eight sections and none naming a banking tool, so both editions embed them. `sql-editor.md` now says Model-linked tables are read by name and that suggestions appear; `projects.md` says format 15 and that only that version opens; the README lists the new notes.
- **Release notes** (`docs/release-notes/`): `pivotry-v0.2.0.md` and `v1.15.0.md`. The build workflow already picks up `docs/release-notes/<tag>.md`. Both start with the format change: only version 15 opens, earlier projects and macros are refused (`project::check_format`), nothing is converted.
- **Pictures** under `docs/guide/img/` were drawn again by the render tests so they show the v6 look; only pictures that changed are committed.

## Choices
- Version numbers are my proposal (Pivotry 0.2.0, MicroParquet 1.15.0). `Cargo.toml` still says 1.14.0; the owner picks the tag and bumps it.
- The Classic layout is mentioned as still present in MicroParquet's notes only; nothing says it will be removed (open owner decision).
- The older notes for banking tools were not rewritten; they still describe their own tools.

## Not done
- Pictures of the Sources page and the step editor come from the v6 screenshot tests (SRC_WRITE_SHOTS, E2_WRITE_SHOTS), drawn in the MicroParquet edition (the Pivotry notes use the same two pictures).
- No picture of the Python editor or a Python chart: the Python shots need Polars and matplotlib in a Python on this machine, which it does not have.
