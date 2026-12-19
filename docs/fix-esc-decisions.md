# Fix: Esc did not close tool dialogs

- Cause: the shared `theme::modal` dialogs (about 78) had no Esc handling; only the chart dialog, pivot builder, command palette and schema screen read Esc themselves.
- Fix: `render_active_tool_modal` closes the open tool dialog on Esc, the same as its Cancel button.
- Decision: Esc does nothing to the dialog while a text box, drop-down or pop-up has the keyboard (that closes first, the next Esc closes the dialog). Read before drawing, as the pivot builder does. The chart and pivot dialogs and the command palette keep their own Esc.
- Not covered (separate windows in `app.rs`: Excel sheet, Import warnings, Paste table): left as they were.
- Test: `esc_closes_a_tool_dialog` (fails without the fix).
