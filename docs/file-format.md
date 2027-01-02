# Saved files and updates

Promise (owner, 23 Dec 2026): a project or recipe file saved by the first release, or any later one, opens in every newer version
with nothing lost. The code is `src/file_format.rs`, the tests are `tests/v6_file_format.rs`.

## RELEASE STEP: at the first release, once

Done for Pivotry 0.2.0 and MicroParquet 1.15.0: `FIRST_RELEASE` is **29**.

Do this in the last pull request before the first tag, after the last format change:

1. In `src/file_format.rs` set `FIRST_RELEASE` to `Some(<the number in CURRENT>)`.
2. Run `cargo test --test v6_file_format` in both editions.
3. Merge, then tag. The release workflow refuses a tag while `FIRST_RELEASE` is `None`.

`FIRST_RELEASE` and the sample folder of that format never change after that.

Set on 29 Dec 2026, just before the first tag: files from format **29** on open. The first release itself writes format 30 (descending
orders), so the projects saved with the last test builds open in it too. Format 31 (31 Dec) adds a chart's palette and shapes. Format 32 (31 Dec) adds slicer cards, ranges and room for 8 slicers on a page. Pivotry 0.3.0 and MicroParquet 1.16.0 write format 32, and so do 0.4.0 and 1.17.0.

## Changing the format before the first release

1. Raise `CURRENT`.
2. If something new can be saved, add it to `tests/file_format/sample.rs`.
3. `UPDATE_FORMAT_FILES=1 cargo test --test v6_file_format write_the_sample_files` (MicroParquet edition).

## Changing the format after it

1. Raise `CURRENT`. The build now stops until step 2 is done.
2. Add one `Upgrade` to `UPGRADES`: `project` changes the project's JSON (a new field gets its value here), `recipe_line` changes a
   line of a recipe file. If the old value can't be carried over exactly, return an error in plain words; never guess a number.
3. Add the new things to `sample.rs` and run the command above. It writes a folder for the new format and leaves the old ones.
4. The tests open every folder and compare every value.

`project` is also run on parts of a project kept in other files (`Part`), so it must skip a section that is not there.

## What each saved file does after an update

| File | After an update | Saved by a newer version |
|---|---|---|
| Project (`.mpbi`, `.pvbi`; older `.mpproj`, `.pvproj`) | Opens, brought up to date in memory | Refused: update the app |
| Recipe / macro (`.pivlog`, `.mplog`) | Opens, the same way | Refused |
| Dashboard blueprint (`.json`) | Opens, the same way | Refused |
| Saved chart, saved run, report pack, a design under Mine | Opens, the same way; one with no number is read as the oldest format | Refused |
| Protected viewer file (`.mpview`, `.pvview`) | Opens with its password. It has its own number (`viewer_file::file::FORMAT`, now 1), because it is a finished copy, never edited; after it is released, a change must keep reading number 1 | Refused: update the app |
| Project with its data (`.mpfull`, `.pvfull`) | Opens with its password. The project inside is brought up to date like any project. The box around it has its own number (`project_data::FORMAT`, now 2; written only when a web table is inside, otherwise 1); a change must keep reading numbers 1 and 2 (`tests/fixtures/project_data/`). Saving an older one keeps no copy of the old file, because it holds all the data | Refused: update the app |
| Settings | Kept. A setting the app no longer has is dropped | Opens; what it doesn't know is dropped. A damaged file is kept as `settings.json.bad` |
| PDF recipe, schema, sort list, data-quality rules | Kept: no number, so the code must keep reading the old shape (tested) | Opens |
| Themes, house colours, rates and rule files | Kept: plain files the user edits | Opens |

- These files are in the data folder beside the app (`portable_data` or `pivotry_data`). **An update must keep that folder**: replace the
  app inside the old folder, or copy the data folder to the new one. The zip holds the app's own PDF recipes and maps, so unzipping over
  the old folder replaces changes made to those; recipes saved under other names stay.
- Opening never writes to the file. The first save of an older project keeps the old file beside it as `Name (before update)`, with
  the same ending.
  If that copy can't be made, nothing is saved.
