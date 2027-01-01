# Speed and stability review: what was chosen and why

Review of the whole code base for speed under the hood and stability (asked for 31 Dec 2026). No number, file format or dependency changed.

## Folder conversion and plain Parquet exports (`src/fast_convert.rs`)
- The usual way read every CSV file twice (once to check amounts and dates, once to write) and kept most of it in memory. Now it is read once: parts of 122,880 rows are read, typed, checked and packed on their own processor core and written in the file's order.
- Used for folder batches, "Convert directly to Parquet", Parquet exports of a CSV tab with no steps (or only: clean line breaks, choose or rename columns, round) and the working copy of an opened CSV.
- Anything unusual goes the usual way, which also gives the error: Dr/Cr with no sign chosen, a masked amount or date, other steps, no rows, a line the reader refuses. So there is one place that words the errors.
- The values that did not convert are known from the same look and are kept for the checks that follow (`keep_scan`).
- The rows are the same and in the same order. The file's inner parts are all of 122,880 rows now; before, their size varied.
- The lines of the file are counted beside the conversion, not after it.

## Two workers (`src/jobs.rs`)
- One worker did everything, so a long export held up every table, pivot and chart. Now one worker serves the screen and one writes files. Two exports still go one after the other, so memory is not taken twice.
- What the person is waiting for (a pivot preview, a filter's values, a refresh, a file being opened) goes before queued dashboard tiles.

## Excel, JSON, web pages, folders (`src/file_open.rs`, `src/xlsx_read.rs`)
- They were read by the window itself, which froze until the file was in. They are now a job with progress and Stop. Refresh of an Excel table too.
- The Excel reader takes the sheet in pieces of 1 MB instead of holding all of its text. A damaged part of a workbook is an error; before, damaged texts or styles were taken for "none".
- New import warning: formulas that Excel saved without a result.

## Faults (`src/ui/frame_guard.rs`, `src/problem_log.rs`)
- A fault while a screen is drawn closed the app. Now that screen is closed, Home is shown with a plain message, and tables, steps and project stay. After 3 failed frames in a row the app ends, as before.
- `portable_data/problem_log.txt` gets one line per fault: time, version, place in the code, message up to the first quoted value (so no data of the bank). At most 200 KB.
- A fault inside a panel that is popped out into its own window is caught too, but that window was not tried with a real fault.

## Saves (`src/whole_file.rs`)
- Settings, projects, presets, lists, recipes, runs, packs and rule files are written beside the old file, handed to the disk, then put in its place. A power cut leaves the old file.
- Saving a new maturity bucket or rate band preset over a damaged presets file wiped the other presets. It is refused now, and says why.
- Schema templates: a failed save said "Saved"; a file that could not be read said nothing. Both are said now.
- Big exports are not forced to the disk (they can be made again, and it costs time).

## Files left behind (`src/fast_copies.rs`)
- Copies of opened Excel, JSON and clipboard tables stayed in the temp folder for ever. They are now in the run's own folder, which goes when the app closes (or at the next start after a crash). Those of older versions go once they are a week old.
- Closing one window of the app deleted the chart tables of another open window. Each has its own folder now.

## Left for later
- No automatic recovery copy of an unsaved project.
- A few checks still run in the window: the file's hash when a run or a pack is saved, and the liquidity and behaviour windows (they now read the working copy, so they are quick).
- A single huge export with many steps still uses a lot of memory.
