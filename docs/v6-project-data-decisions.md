# Project with its data: decisions (31 Dec 2026)

The owner asked for the full data inside a project file, for Author mode: a colleague opens it without the data files and keeps working.

## What it is
- Projects ▸ "Save project with its data…" writes one locked file, `.mpfull` from MicroParquet and `.pvfull` from Pivotry. Both apps open both.
- **A copy to send.** The author's project stays open, small and without data. In a project opened from such a file, Save writes the same
  file again with its data and password, and "Save project as…" makes a new one with its own password.
- **The data files go in byte for byte**, not as tables worked out before. So every step, type and number is made by the same code from the
  same bytes, and next month's files can replace them on the Sources page as usual. A file read by several tabs is in it once.
- Tables the app keeps itself (a query's result, a PDF table) go in too. An ordinary project leaves those out.
- The author's folder names are taken out of the file references.

## The lock
- `viewer_file::crypt`, the same as the protected viewer file: the **age** format, at least 8 characters, no way back from a lost password.
- Inside is an ordinary zip, each data file in pieces of 4 MB, so nothing large is held in memory. Measured with the same zip and lock code
  on the build machine: 4.6 GB saved in 10 s and read in 5 s; the memory used peaked at 270 MB, nearly all of it for the password.
  A 141 MB CSV took 3 s to save and became 38 MB. The laptop is not measured yet.
- Every byte is checked on opening. A changed or cut file is refused.

## While it is open
- The engine reads files, so the data is **unpacked, not locked, in this run's own temporary folder**. It goes when the project closes, when
  the app closes, or at the next start after a crash. The window says so. The disk needs room for the unpacked files.
- Closing the project is refused while the file is written; closing the app waits for it.

## The window
- Owner, 31 Dec 2026: the password first, then the warning about a forgotten one and the files; every other explanation is behind the ? at the top; one font. The warning about masked columns stays in sight, only when there are any.

## What it says
- Every row and column goes in, also what the steps and filters leave out.
- Masked columns are inside unmasked, because the original files go in; the tables are named.
- A file that isn't there is listed, and named again after the save. Its tab opens with the reason.

## Left out
- A viewer copy of such a project (a viewer copy holds no data): the window points to the protected viewer file.
- The headless mode doesn't open it: it would need the password on a command line.
- Settings and rate or rule files of the data folder are not in it, as with an ordinary project.

## Not in the prototype
The save window, built from the window guide. Pictures: `VIEWER_WRITE_SHOTS=1 cargo test --bins v6_project_data`.
