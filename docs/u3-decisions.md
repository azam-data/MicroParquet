# U3: open maximised, and a chart dialog of its own (decisions)

Scope: the owner's app check of 12 Dec 2026, points 1 and 4: the app does not open full screen; making a chart still sends
the user to the Data side panel, and should be an independent dialog like the pivot table. Both editions.

## 1. The window opens maximised (and stays so)
- Cause: R20 (PR 61, not merged) added `with_maximized(true)`, but eframe 0.29 asks for `WINDOW_SIZE` again right after the
  window is made (`apply_viewport_builder_to_window` → `request_inner_size`), and on Windows winit takes a maximised window
  out of maximised when its size is set. So the window opened at 1240 × 760 even with the flag.
- Fix: keep `with_maximized(true)` and send `ViewportCommand::Maximized(true)` once when the app starts; eframe carries it out
  after the first frame, when the size request is behind it. `WINDOW_SIZE` stays the size the window takes when it is restored.
- Maximised, not full screen (no title bar): the Windows taskbar, the title bar and the close button stay. Same as R20.
- PR 61 adds the same `with_maximized(true)` line: whichever merges second needs a one-line merge in `src/app.rs`.
- Not testable here (no Windows window in the sandbox): checked in the owner's Windows build.

## 4. The chart dialog
- Everything that starts or edits a chart opens the chart studio in a dialog titled "Chart": the toolbar's Chart button
  (Data and Report toolbars), New chart ▸ a card or "Use this chart", Chart this result, a banking template, Open saved chart,
  Edit on a chart tab, and closing the chart's own window (Pop out). None of them opens the Data side panel or switches page:
  the user stays on Visuals, Report or wherever they were.
- The dialog is as wide as the pivot builder (`DIALOG_W_PIVOT_BUILDER_OPEN`, up to 1,600 pt) and as tall as the window allows.
  The controls sit in a 330 pt column on the left (they scroll); the chart fills the rest, the same "wide" studio the Pop out
  window already used, so no chart code was duplicated.
- Top row: "Data: <tab>" on the left; "Chart forms…" (back to the gallery) and "Pop out" (own window, where windows work) on
  the right. Bottom: "Open as chart tab" (primary; makes the chart tab and closes the dialog) and "Close". Save chart… and
  Open saved chart… stay among the controls; their own dialogs come back to the chart dialog when they close. Close on the
  gallery also comes back to it. Esc closes the dialog (a text box or open drop-down list takes Esc first).
- While a chart tab is edited, the editing banner's "Update chart tab" is used instead of "Open as chart tab"; updating ends
  the dialog.
- The Chart button closes the dialog when it is open (it was a show/hide toggle before). While the chart is popped out, the
  button says the chart is in its own window instead of opening a second studio.
- "More chart forms" (Combo, Funnel …) in the gallery still go to the Visuals studio, as in R14.
- The side panel's Chart tab is kept (View ▸ Side panel, Classic layout), but nothing opens it any more; while the dialog is
  open it says "The chart is open in the Chart dialog." so the studio is never drawn twice.

## Tests and pictures
- `src/ui/u3_tests.rs` at 1536 × 864 at 125% and 800 × 560, both editions: the Chart button opens the dialog (page and folded
  side panel unchanged, controls and chart inside, chart beside the controls, width > 85% of the window) and closes it; a
  gallery card opens it and "Open as chart tab" makes the tab; "Chart forms…" and back; Esc. `U3_WRITE_SHOTS=1` writes light
  and dark pictures to `docs/design/shots/u3/<edition>/`.
- Older tests changed to the new behaviour: P7 C2 (gallery card/suggestion, saved chart), P7 C5 (gap ladder template), P6 F2
  (Pop out docks back into the dialog), R27 (saved chart); each now checks the chart dialog opens, then goes on in the side
  panel as before.
- Local: MicroParquet bin 491/491, Pivotry bin 432/432.
