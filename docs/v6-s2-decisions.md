# v6 S2: the new Home page — decisions

Session S2 of the Pivotry v6 build plan. Both editions. Checked against `Pivotry-v6.html` (`renderHomeWorkspace`).

## What Home is now
`src/ui/v6/home.rs` (one file, one page). Top to bottom, as the prototype: eyebrow, greeting title, sub line, **New Project** and
**Open Project**; **Bring data in** (ten pills: CSV / Parquet, Excel, JSON, HTML table, PDF publication, Paste clipboard, Append
folder, **Stack / merge files**, **Batch folder converter**, **CSV → Parquet (direct)**); **Auto-Explore this file** with its line
and the **What's new** link; **Recent projects** as cards; the quick-jump card (the open table's totals and Open Pivots / Visuals /
Dashboard); **Try sample projects**. The Stack, Batch and direct convert pills open the same dialogs as the Data toolbar.

## Measured from the prototype, not guessed
The prototype's page sets `html { font-size: 12.5px; line-height: 1.5 }`, so every Tailwind spacing class is in units of 12.5 px
(px-8 = 25 px, p-4 = 12.5 px, gap-3.5 = 10.9 px), not 16. I rendered the prototype offline (Tailwind 3 built from the file, as the
owner's browser does) and read every box with `getBoundingClientRect`; the theme names (`HOME_*` in `ui/theme.rs`) carry the
class they come from. Text is laid out in 1.5-line boxes (`TextFormat::line_height`), so blocks are the prototype's heights.
Result at 1229 × 820 pt (1536 × 1025 at 125%): every block's top is within 1 pt of the prototype's (head rule, pills, Auto-Explore
row, recent cards, quick-jump card, samples). The page is 1140 pt wide at most, centred, 25 pt padding; recent cards four across
from 1024 pt window width, two from 640, one below (the prototype's `lg` / `sm` breakpoints); samples three across from 768.
The page fills the whole central panel (it ignores the panel's 16 / 14 pt margin and owns its padding, as the prototype does).

## What is real, what is chosen
- **Recent projects** are the real recent files, newest four. Each card shows the file's name, "size · folder", when the file
  changed ("2 days ago"), and a badge: **Open** (the project that is open, "Active now"), **Saved**, or **Missing** (the file is
  gone: amber badge, not clickable). The prototype's "36 rows · 4 tables · 2,099.56 M" and "Reconciled / Frozen" badges need the
  project's contents; reading each project file on every visit is slow and was not asked for, so the card says only what the file
  system knows. The files are looked at again every 10 s, not every frame.
- **Quick-jump card**: open tables, rows of the active table (`TabState::total_rows`), its control total in the table's unit, and
  the Δ vs source pill with the same rule as the status bar (match, moved, or filtered). All from the table's engine results. The
  prototype's "Active Book Balance / WAVG Rate / CASA Share" are sample measures; Home has no measure to read them from.
  With no table open the card says so.
- **Greeting** follows the hour (Good morning / afternoon / evening); the prototype always says "Good morning".
- **Try sample projects** opens the three offline sample tables (Retail Sales, SaaS, Regional Plan vs Actual) with one click;
  the prototype's sample names are bank samples that do not exist in the app.
- **Auto-Explore this file** needs an open table; without one it is greyed with the reason on hover (the prototype never greys it).
- **What's new** is a window (the prototype's drawer) with what v6 added and the egui differences.

## Not matched, told to the owner
1. **"Import Power BI / JSON Blueprint" button** is left out: the importer does not exist in the app (the prototype shows it).
   It comes with the dashboard sessions (V-phase).
2. **Emoji on the pills** (📄 📊 🌐 …) are Phosphor line icons: egui draws no colour emoji. Same icon meaning.
3. **Prototype wording** "What changed in this prototype (v6)" is "What's new in this version"; "Reconciled / Frozen" badges and
   sample project names are replaced as above.
4. **Inter / Source Sans digits**: the prototype's tabular digits are not available in egui (known, already in the egui list).
5. The prototype's 4-recent-cards row shows exactly four; with more recent projects only the newest four are shown.

## Code
- Old Home (`shell6.rs`: cards, quick starts, Open list, `HomeAction`, `HomeOverview`) is deleted in this PR. The "Open" list
  (dashboard pages), "Build a visual" and "New measure" quick starts are gone because the prototype has no such block; the rail
  reaches the same pages.
- `render_home_live` and the click handling moved from `app.rs` to `home.rs` (app.rs shrank by 150 lines; its grandfathered
  cap in `tests/v6_f1_file_size.rs` is lowered to 2,616).
- `Shell6Ui` got `home_samples_open`, `whats_new_open`, `home_recent` (the cards cache).
- Wording is in `ui::v6::words::home`.

## Tests (`src/ui/v6_s2_tests.rs`, and the two Home tests in `r6_tests.rs`)
Words for age, size and greeting; recent cards four across, 126 pt tall, 10.9 pt apart, page centred; a missing project is
marked and does not open; the Stack, Batch and What's new controls work by real clicks; Auto-Explore greyed without a table; a
sample card loads a table whose rows the engine counted; Home blocks stay inside the window and never overlap at 1291 and at
800 × 560. `S2_WRITE_SHOTS=1` writes the pictures.
