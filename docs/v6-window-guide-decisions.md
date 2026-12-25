# v6 window guide (25 Dec 2026)

The owner approved a design guide for the windows the prototype does not draw, with five samples, and asked for all of them: the 53
windows of group 3, then the 20 MicroParquet banking windows of group 5 (list: `pivotry/old-windows/old-windows-list.md` in the project
folder; guide and samples: `pivotry/window-guide/`). The format number stays 21. Group 4 (old builders) is not part of this.

## Owner's choices (25 Dec)
- A medium size between the prototype's two: small 540, medium 720, large 78 % of the screen (at most 1180 × 820), side panel 460.
- Every window stands in the centre at every size, never at the top.
- A live preview of the result in as many windows as possible.
- Keep top / bottom / range is one window, "Keep rows". The two export pickers and the PDF options are one window, "Export tabs".
- Sort lists, Calendar, House colours and About are pages of Settings; their old windows are deleted and the menus open the page.

## Shared parts
- `src/ui/window_kit.rs`: labels over boxes, segmented switch for 2 or 3 choices, list for more, coloured lines (green, amber, red),
  tables, list rows, the footer's main button (greyed with its reason on hover).
- `src/window_preview.rs`: works the preview out as a job, on the same step or tool source the button makes, so the two cannot differ.
  It waits 0.2 s after the last change. Nothing is added to the table until the button is pressed.
- The preview shows the first 6 rows. With more than 3 new columns it keeps one old column, and a tool can name the columns to show
  first (Loan provision: the required provision).
- `src/ui/pick.rs` (banking): a column box never shows a name the open table lacks. It takes the first column with a likely name, or
  "Choose…". Editing a saved step never guesses.

## Behaviour that changed
- **Append:** the row count of an appended table was wrong; it now counts both tables (`src/stack.rs`).
- **Cutoff dates** of the bucketer, rate shock, duration, FTP and the audit start at the last month-end. They were fixed at 31 Oct 2026.
- **Reconcile** opens with the open table as the current period and the one before it as the previous.
- **Audit:** the account number box is gone; the audit never used it.
- **Bucketer:** an error when saving a set is shown.
- **Settings:** Esc closes it, and the page behind is dimmed like behind every window. The same Esc in "Sources and next month".
- Calendar choices in Settings are saved at once; there is no Save or Cancel. "Back to January and Saturday" replaces Defaults.

## Not matched to the guide
- An open list looks like the app's own list, not the browser's.
- Text boxes have no soft glow around them while typing.
- No preview where there is no table to show: saving a file, messages, Python help and packages, and Data-quality scorecard, which shows
  its result after "Run checks" because it reads the whole file. Behaviour profile shows its Core % in the table as it is typed.

## Tests
`src/ui/v6_wg_tests.rs`: every window centred and inside the screen at three sizes; what the preview says is what the button makes; the
four Settings pages; provision first; Reconcile's two tables. The older screen tests were moved to the new words and places.
