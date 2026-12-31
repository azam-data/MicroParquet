# Protected viewer file: decisions (31 Dec 2026)

The owner asked for a file for managers: locked with a password, only in Viewer mode, only the totals its pages need, and the reader can
go down and up every level the author designed. Exports are the author's choice.

## What is in it
- **Dashboard pages** with their KPI cards, the author's pick. Report and Slides are not in it; the save window says so.
- **Totals, not rows.** For each card, one table added up to the levels and filters that card has, with whole-number keys to small lists of names.
  A table of customers is never in it, unless the author made customer a level or filter; the save window then warns.
- **Nothing of the author's set-up**: no file path, SQL, step, pick list of a filter left out, or name of the PC user.
- **Dates may be kept by day** where a card needs a closing balance: that is how the last date stays right under a filter.

## How the numbers stay right
- A total alone can't give an average, a rate or a closing balance one level up. So the table holds the parts: sums, counts, balance x rate,
  and the day. The app's own engine works out every level from them, by the same code as on the author's page (`src/merged_rows.rs`).
- **Numbers that can't be added up** (different customers counted, a rate with no weight, box plots, what-if): the file holds the ready
  answer of each state. Where the states are too many, one filter value or click at a time; the save window lists those cards, and a choice
  that isn't there says so. It is never guessed.
- **Checked while saving.** Each card is read back from the finished contents and compared with the author's page over a sample of levels and
  picks. A card that differs by more than rounding gets ready answers instead.
- A filter left out stays at what it is set to now; only those figures are in the file. The reader isn't told which, because the pick itself
  could be what the author keeps back; the save window says so.

## Slicers
- **Lists and date ranges** work in the file, as cards and in the top bar. The totals keep the days, so any range gives the author's number.
- **A range of amounts can't be the reader's**: it would need every single amount in the file. It stays as it is set, and its card is left out.
- A card with ready answers works with the dates as they were set, or with none, and says so for other dates.

## The lock
- The **age** format through the `age` library (scrypt and ChaCha20-Poly1305), not a scheme of our own. About a second to unlock, on purpose.
- At least 8 characters. There is no way back from a forgotten password.
- The contents never reach the disk unlocked, when saving or when opening. `viewer_file::crypt` knows nothing of viewer files, so the project
  with data can use it.
- **What it does not cover**, said in the window: whoever has the password sees every figure and can photograph or retype it, also with
  exports off; a sent file can't be called back. "No Author mode" and "no exports" are rules this app keeps, not part of the lock.

## In the app
- Projects ▸ "Save a protected viewer file…" (also Ctrl+K). Exports are off until ticked. Nothing can be saved before "Check contents and size".
- `.mpview` from MicroParquet and `.pvview` from Pivotry; both apps open both, with "Open project…".
- What is open stays open until the password is right. Then the file has the window to itself: no rail, menu, search, Save or Author button.
- Allowed exports are PDF, PowerPoint and Excel, of what is on the screen. HTML and the layout file are not offered.
- The file has its own format number (`viewer_file::file::FORMAT`, 1), apart from the projects' one, which doesn't change.

## Not in the prototype
The save and password windows (built from the window guide), and the reader's bar, which uses the top bar's own sizes and buttons.

Pictures: `VIEWER_WRITE_SHOTS=1 cargo test --bins viewer_`. Why a card has ready answers: `MP_VIEWER_FILE_LOG=1`.
