# Design System Decisions Log

Decisions recorded across phases DS0–DS9 (see [`docs/design-system-plan.md`](design-system-plan.md)).

## DS0 — Baseline & Measuring Tools (1 Dec 2026)

1. **Dual-edition screenshot harness**: `src/ui/ds0_harness.rs` renders all 16 canonical screens (light & dark) into `docs/design/shots/ds0/microparquet/` (banking loan data) and `docs/design/shots/ds0/pivotry/` (non-banking sales data). PNG writing is gated on `DS0_WRITE_SHOTS=1` so normal `cargo test` stays fast while still verifying every screen renders without panic.
2. **Python rasteriser fallback**: `ds0_harness.rs` probes `python3` then `/usr/bin/python3` so `tools/egui_mesh_png.py` and `tools/contact_sheet.py` work even when a `pyenv` shim precedes system `python3-numpy`/`python3-pil`.
3. **Tabular figures confirmed**: Source Sans 3 digits `0`–`9` have identical glyph advance widths at 12, 14, 20, and 32 pt (verified programmatically in `ds0_specimen_tabular_figures` and visually in `docs/design/shots/ds0/specimen-tabular-figures.png`). No monospace font is needed for numeric table columns or KPI numbers.
4. **Export visual-check split (DS0.5)**: App UI, PDF (`pdftoppm`), and HTML (`google-chrome --headless=new`) are visually pictured in the cloud container; PPTX and Excel are verified via XML/ZIP golden tests in the container and visually checked by the owner in real PowerPoint/Excel during DS7.
5. **Pivotry wording findings from DS0.1 baseline shots**: Visual inspection of `docs/design/shots/ds0/pivotry/contact-light.png` confirmed 4 remaining banking-wording strings in shared UI (S01 "core banking system", S10 assistant sample prompts, S11 "BDT Crore" default display label, S12 command palette "TRY TYPING" banking hints) — logged for the OB2 rename pass.
