# R17 decisions: MicroParquet tidy-up (#11) and zero warnings

1. **Banking tools in Data's Analyse menu.** The new shell (R6/R7) already put them there: the old
   top-bar menus are gone, and the Analyse menu (Treasury & ALM, Loans & credit, Islamic window,
   Reports, then Data checks) is drawn in the Data panel's toolbar only. R17 does not move anything
   again; it pins the layout with tests (`src/ui/r17_tests.rs`): every banking command is in Data ▸
   Analyse and in no other panel's toolbar, the menu is drawn under the top bar in Data and nowhere
   else, a click through Analyse ▸ Treasury & ALM ▸ Liquidity gap ladder opens the dialog in Data, and
   a banking command run from another panel takes the window to Data (or, if it cannot run on this
   table, says why and stays). Pivotry's Analyse menu is a plain list of the general tools.
2. **Classic layout stays** for this release, as the plan's safeguard (Settings ▸ Switch to Classic
   layout, MicroParquet only). It still has the old menu bar; that is its purpose.
3. **Zero warnings** in both editions for every target (`cargo check --all-targets`, with and without
   `--no-default-features`): 91 warnings in MicroParquet and 114 in Pivotry before, 0 after. How:
   - Code nothing calls was deleted (old dialog-title constants, an unused card lookup, two kit
     widgets, `redo_global`, the chart share "base" that was always empty, a `plain` flag never read,
     an unused link copy in the Model lookup list, Ctrl+Enter on the kit dialog that no caller read).
   - Code only tests call is `#[cfg(test)]` (render reports, test-only wrappers of panels, chart
     layout counters, the motion helper, two kit dialog sizes).
   - Code only the banking edition calls is `#[cfg(feature = "banking")]` (the shared risk-dialog
     controls `ui/pick.rs`, a step-edit helper, banking-only test helpers and imports).
   - The structs the screen tests read (status bar, steps, grid, tab strip, nested grid, chart
     rectangles) are written by the app and read only by tests, so each carries
     `#[cfg_attr(not(test), allow(dead_code))]` on that struct alone. This is the only allow R17 adds;
     there is no crate- or module-wide allow. (`tests/phase10/p9_baseline.rs` keeps the
     `#![allow(dead_code)]` it already had.)
   - Imports used only under `#[cfg(not(test))]` (file dialogs) are gated the same way.
4. **Auto-Explore undo.** Auto-Explore kept its own one-step undo that nothing called. It is now one
   step of the shared undo stack ("Undid: Auto-Explore." on Ctrl+Z, or Undo in Visuals), so a
   replaced dashboard can be brought back.
5. **Kept at zero by CI.** `test.yml` gains a step after the two test runs that replays the build's
   warnings for both editions and fails if any line from `src/` or `tests/` is a warning. It adds no
   second build. The future-incompatibility note about `polars-sql` is a dependency's and does not
   count.
6. Not done here: `cargo clippy` warnings (the step stays informational, as before).
