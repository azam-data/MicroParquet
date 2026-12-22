# v6 P5 + P6: Ask before Python runs, and Python help

Plan lines: P5 "Ask before running Python in a project from someone else; Viewer mode behaviour; step-log lines for Python runs." P6 "Python help: the `pivotry` helper functions, snippets, and how to add libraries offline." The prototype has none of these dialogs; both are built from the About dialog's sizes.

## Chosen (P5)
- **Who is "someone else"**: any project holding a Python script (a step, or a chart on Visuals, the Dashboard or the Report) that was not allowed on this PC before. The scripts are fingerprinted (blake3 of each script, sorted); allowed fingerprints are kept in `<data folder>/python_trusted.txt`, never in the project, so no format change (still 15). A changed script asks again. Scripts the person writes here are their own and are not asked about.
- **When**: at "Open" of the Sources dialog, before anything of the current work is closed. The question: Allow Python / Keep Python off / Cancel. Allow remembers the fingerprint; Keep off opens the project with Python switched off (not remembered, so the next open asks again). A project with no Python never asks.
- **While off** (`python::gate`, a single switch the app sets when it opens or closes a project): a Python step stops its table with one plain message (never skipped, as the Python rules say); a Python chart shows its last saved picture with "Python not available, showing the last result". This covers the chart reruns on dashboard filter changes (they go through the same chart run) and the Python steps replayed on open. To allow later, open the project again.
- **The editor's Run button is not held back**: it is the person's own click on a script they can see. Its table is still made from the earlier steps, so an earlier Python step of an unallowed project stops it with the same message.
- **Viewer mode**: the same question and the same switch. A viewer copy with Python asks once (managers can allow, nothing in Viewer mode edits). No separate Viewer rule.
- **Step log**: "Python allowed for this project (N scripts)" or "Python kept off for this project (N scripts not run)" when a project opens; "Ran Python script: <first line>" for each good run in the editor (Run, Save as Step, Save Chart). Automatic chart reruns are not logged, so a filter change does not fill the log.

- **Recipe files (.mplog / .pivlog)**: the same rule. A recipe with Python steps not allowed on this PC before asks (Yes / No box) when it is loaded and replayed (Data ▸ Share ▸ Macros), imported into the step editor (which also feeds Replay on another file), or picked as the Batch recipe. No: it is not used and the status says so. Yes remembers the scripts' fingerprint, same list as projects.

## Chosen (P6)
- Button **Python help** in the Python editor's bar opens a dialog: what a script can use (`df`, `pivotry.table()`, `pivotry.table("tab name")`, `pivotry.output`, `pivotry.show`, `pl`, pandas), three snippets, and the three offline steps (`pip download … --python-version 3.12 --platform win_amd64 --only-binary=:all:`, copy the folder, Add from folder). Its **Python packages…** button opens the P4 dialog, so the editor now has a way in.

## Not matched with the prototype (tell the owner)
- Neither dialog exists in the prototype; wording and layout are new, built from the About dialog's sizes.

## Left out
- The question has no "always allow this person"; only these exact scripts.
