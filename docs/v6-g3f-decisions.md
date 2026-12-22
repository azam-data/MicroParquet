# v6 G3f: dashboard pictures and the report logo read from their files

## What was built
- **A picture is a Dashboard card.** `Dashboard.AddCard("Logo", "Page 1", kind = "Picture", content = {file = "C:\\Reports\\logo.png"}, span = …)`
  with Edit and Delete like the other cards (title, page, span, rect, slot, immune). A picture with no title of its own is
  "Picture 1", "Picture 2" … counted over the dashboard, like "Text 1".
  - Chosen over a separate `Dashboard.Picture(…)` command (the plan's working name): a picture has the same place, size and
    title settings as every other card, so one family of lines covers it and the G3c/G3d rules (names, places, pages) apply as
    they are. The guide lists `Picture` among the card kinds.
  - `content` is a record `{file = "…"}`, not a bare text: a bare text in `content` is read as a tab name (Chart and Pivot cards).
- **The report logo is a `Report.Settings` argument**: `logo = "C:\\Reports\\logo.png"`, `none` (or left out) takes it off.
  Chosen over a separate `Report.Logo(…)` line because the Settings line already carries the report's page setup; a report with
  a logo and nothing else still writes one Settings line.
- **When the file is read.** Apply reads the file only when the card (or logo) is new or its `file` changed. An unchanged
  location keeps the picture the project holds, even if the file has since moved or been deleted, so opening the step text and
  applying other edits never fails on an old picture. Check reads new or changed files too, so a wrong path is caught before Apply.
- **Same rules as the picker** (`ImageSpec::from_file`, now used by the Dashboard picker, the report "Pick logo…" and the step
  text): PNG or JPEG, at most 20 MB, made to fit 1600 px. Plain refusals: "The picture … could not be read: … Check the file's
  location", "… is a folder, not a picture", "… is larger than 20 MB", "'…' is not a PNG or JPEG picture". Each names the card
  ("The card \"Logo\": …") or "The report's logo: …".
- **DeletePage now takes the page's pictures** (they are cards of that page). A page with KPI cards keeps the G3d rule.
- **Windows paths.** The step text uses JSON escapes, so a backslash is written twice (`"C:\\Reports\\logo.png"`); forward
  slashes (`"C:/Reports/logo.png"`) also work. A single backslash is refused with that hint (the escape error now says how to
  write a location).

## Format: 13 → 14
`ImageSpec` gained `file` (where the picture was read from). The written form must show the location, so it has to be saved with
the picture; that is a change to the saved file, so the format is now 14 (CLAUDE.md rule). Fixtures (`format = 14`,
`project_version: 14`), the newer/older probes and the Phase 8/9 project-bytes hashes were regenerated. Files saved by format 13
are refused as before ("made by an older version").

## Not done / gaps (tell the owner)
- The location is kept as it was picked or typed (usually a full path). A relative location is read from the app's working
  folder, not the project's folder. The Sources page (later session) is where locations are edited for next month.
- A picture already in a project keeps its picture when its file is gone; there is no "file changed on disk" check (Apply does
  not re-read an unchanged location). Change the location, or delete and add the line, to read it again.
- No screen changed: the prototype has no step text for pictures, so there is nothing to match there. The Dashboard picture
  inspector does not show the file's location (prototype has no such field).
