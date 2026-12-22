# v6 G3d: cards that show new pivots and visuals, and DeletePage with KPI cards

## What was built
- **Two passes.** A Dashboard card, a Dashboard page filter, or a Report block can name a pivot or visual that the same text makes
  (`Pivot.Add` / `Visual.Add` lines). Check reads the text with those names "planned" (`Names::with_planned`; stand-in key
  `pages::planned_key`) and checks the card's kind against the line that makes the tab (a Chart card on a pivot is refused with its
  own message). Apply makes the pivots and visuals first. Their tabs open in the background, so the Dashboard, KPIs and Report
  lines wait (`LatePages`, `run_late_pages` at the end of `poll_jobs`) and are applied once every named tab is open. If a tab does not
  open, the waiting lines are dropped with a plain message; nothing is half-applied to the pages.
- **DeletePage and KPI cards.** A page the Dashboard lines no longer list is deleted with its KPI cards when the KPIs lines no
  longer list those cards (same name and page). Refused at Check, in plain words, when the KPIs lines still list a card, when the
  editor shows only the Dashboard page (so the KPIs lines can't say the cards go), or when the page has a picture. The deletion is
  one undoable change on the Dashboard page, like any other Dashboard Apply.
- No format change (stays 13). No command changed, so `docs/v6-step-guide.md` is unchanged.

## Not done / gaps
- A KPI card whose source table is a pivot tab made by the same text still needs the tab open first (KPI sources are tables).
- Apply reports the first pass's count at once; the second pass sets its own status line when it finishes.
- Pictures still can't be deleted with their page by a line (G3f adds the command).
- Windows build for both editions was dispatched on the branch (G4b merged without one).
