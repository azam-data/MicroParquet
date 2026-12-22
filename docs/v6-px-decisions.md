# v6 PX: black strip and grey lines on Windows (22 Dec 2026)

Owner's screenshot (Pivotry, Data page, 1920 x 1040, App 125%) showed a near-black strip right of the grid with the side
panel folded, and grey lines under the top bar and the ribbon.

## Cause
- The GPU clears the window with eframe's default colour, (12, 12, 12, 180) = #090909, before the app paints.
- The strip beside the folded side panel (`panel_show_strip`) had no fill, so that colour showed in full.
- At 125% (and 105%, 150%) panel heights such as 30 points end half-way through a pixel. Both panels paint that row only
  partly (egui's soft edges), and the dark clear colour shows through as a grey line.

## What was chosen
- `theme::window_clear` = the page colour; `App::clear_color` uses it. Anything left bare can never show black again.
- The folded strip is filled with the page colour.
- `theme::snap_px` rounds every outer panel's size (top bar, ribbon rows, tab strip, status bar, rails, Queries & Sources,
  side panel, folded strip; the Classic layout's top bar and rail too) to whole pixels, so panels meet without a shared,
  part-painted row.
- Not changed: the resizable Assistant panel and the pop-out windows (PDF table, pivot builder) size themselves; any
  part-painted row there now blends with the page colour, not black.

## Test
- `src/ui/pixel_cover_tests.rs` lays every solid triangle of a frame over an empty window, as the GPU blends them, and lists
  pixels under 99.5% cover. `src/ui/v6_px_tests.rs` checks all nine pages, side panel folded and open, light and dark,
  at App 100/105/125/150% and a 125% Windows screen at App 105%, plus the Classic layout. With the fix removed it fails
  on exactly the owner's rows (y 37 and 122 at 125%) and the strip.

## Picture tool
- `tools/egui_mesh_png.py` filled the picture with the page colour before drawing, so bare pixels looked fine there. It
  now starts from the real clear colour (`background` written by `dump_output` from `theme::window_clear`).
- Compared with the owner's screenshot (same CSV, same size): text pixels match almost exactly (mean difference 0.15 of
  255), colours match; the only miss was the background. Edges left part-painted come out a little lighter in the tool
  than on Windows (grey line #d9dbdd vs #b3b6ba), but now show. Remaining differences were from the test opening the CSV
  without the type step (Process Date as text), not from drawing.
- `PX_OWNER_CSV=<file> PX_OUT=<png> cargo test --no-default-features --bin pivotry px_write_owner_screen` redraws the
  owner's screen.
