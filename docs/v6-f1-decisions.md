# v6 F1 decisions: one project file format

Session F1 of the Pivotry v6 build plan. The owner decided (19 Dec 2026) that old file formats need no support.

## What changed
- **One project format, version 4**, for both editions (`project::PROJECT_VERSION`). The version ladder (1 = plain, 2 = with a model, 3 = with a dashboard) is gone. Every project is written as version 4 with every section present, empty or not (`model`, `dashboard: null`, `report_tabs: []`, `extended_charts: []`, `report_design: null`, `visual_only_tabs: []`).
- **No defaults for missing parts.** The `#[serde(default)]` and `skip_serializing_if` attributes that existed only so older projects open are removed from every type in `src/project.rs`. A version 4 file with a missing part is refused ("The project file … is not valid: missing field …"), never filled in with a guess.
- **Refusal messages.** Any other version, no version, or a version that is not a number gives: "This file was made by an older version of Pivotry and can't be opened." (the edition's own name in MicroParquet). One exception: a higher version gives "This file was made by a newer version of … and can't be opened. Update the app to open it.", because calling a newer file "older" would be wrong. Both live in `project::older_format_message` / `newer_format_message`, and `project::check_format` is the one check.
- **Macro files (`.mpq.json`)** keep working (the step log replaces them in E2) but follow the same rule: they carry `"format_version": 4`, and a file without it is refused with the same message. The loader that read any old macro is gone; `macros::macro_from_json` is the one reader. `MacroRecipe.summary` is now required.
- **FTP interpolation is required.** The `legacy_ftp_interpolation` default (a step with no field silently read as "Next point up") is removed: a missing value is now an error, not a different calculation.
- **Fixtures regenerated.** The 13 macro fixtures and 3 project fixtures were rewritten in the v4 format by loading them with the old rules (old FTP steps written out as `NextPointUp`, so their numbers are unchanged) and saving them with the new code. Every replay hash is unchanged except the two "project bytes after save-open-save" hashes, which change because the file now has every section.
- **Tests.** Tests that only proved an old file still opens were turned into tests that it is refused, or removed where another test already covers the refusal.
- **File size lint** (`tests/v6_f1_file_size.rs`): warns over 1,500 lines, fails over 2,500. The 10 files already over 2,500 are listed with their current size: they may not grow, and must come off the list once split below 2,500.
- **CLAUDE.md**: the serde-default rule is replaced by the one-format rule; the clean-code rules (plan point 5) and the Python isolation rule (plan point 4) are added.

## Left for later sessions (not old-file loaders of the project format)
- Types the project nests from other modules (`Model`, `Dashboard`, `ReportDesign`, `TransformStep`, `ChartSpec`, `IngestionConfig`) still carry `#[serde(default)]` on some fields. They are shared with `settings.json`, presets, schema files and PDF recipes, which are not part of this format change. F2 (one change path) and E1 (step language) rewrite how steps and changes are stored; the remaining step-level defaults and the old Group/Pivot step kind go there.
- Saved PDF recipes and `settings.json` keep their own versions: they are not project files.
