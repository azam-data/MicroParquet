# Shorter project file endings (29 Dec 2026)

The owner chose `.pvbi` (Pivotry) and `.mpbi` (MicroParquet) in place of `.pvproj` and `.mpproj`, for the first release.

- **New files get the short ending**: New Project, Save project as, and a viewer copy.
- **The old endings still open.** The owner said they don't have to; keeping them is one list in `src/edition.rs`, and test projects
  saved so far open without renaming. A file renamed by hand opens too: the app reads what is in the file, not its ending.
- **Save and rename keep the ending a file has**, so saving an older project never leaves two files of one project.
- **Both apps open both apps' files.** Until now Pivotry in fact saved `.mpproj` (the save code had its own constant), so
  MicroParquet listed Pivotry's projects. With different endings each app has to list the other's.
- **A dot in a name stays**: "ALCO 31.12" is saved as "ALCO 31.12.mpbi". Before, the part after the dot was replaced.
- **The format number stays 30**: what is in the file has not changed. Which formats open is decided by that number
  (`docs/file-format.md`), so a project from MicroParquet 1.14.0 or earlier is still refused.
- The released sample files keep their names.
- The Home page says `.mpbi` / `.pvbi` where the prototype says `.mpproj` (owner's choice wins).

Test: `ext_new_files_get_the_short_ending_...` in `src/ui/v6_q4_tests.rs`.
