# S1: window really maximised, bigger PDF page, Pop out

## 1. Window that says "maximised" but is small
- Cause (a guess from the screenshot, not reproduced here): Windows reported "maximised" while the window still had its 1320 x 740 restore size, so `keep_maximised` stopped asking.
- Fix: `MaximiseGuard` in `src/app.rs` compares the window's outer rectangle with the monitor. "Maximised" but under 90 % of the screen in width or height: send restore, then maximise again, at most 3 times, then give up. If the screen size is unknown the flag is trusted, as before. The 300-frame limit stays.
- Tests: `maximise_tests` in `src/app.rs` fake the window info (1320 x 740 on 1536 x 864).

## 2. Mark a table
- The page's height is no longer a fixed 440 px: the wizard gives it the dialog body's height less 100 px (text and zoom row), never under 300 px. The dialog already follows the window height, so the page grows with the window. At 1536 x 864 @125 % it is about the old size (the body is the limit there); on bigger windows it is taller.
- **Pop out** (next to the zoom buttons) opens the page in its own native window (same pattern as the chart pop-out): resizable, with maximise, so it can go to a second screen. Marking works there; the table read from the box shows in a strip under the page. Closing that window, or a backend without windows, docks the page back. The dialog shows a note and "Bring the page back here" while it is out.
- Tests: `src/ui/s1_tests.rs` (page height at 1536 x 864 and 2200 x 1300; the page window draws, marks and docks back).

## Open
- The user's real Windows machine is needed to confirm the maximise fix; if it still opens small, the log of `outer_rect` and `monitor_size` is the next thing to look at.

## Follow-up (18 Dec): still needed two presses on the real window
- The user's test: the window looks maximised but is not; pressing the button twice maximises it. The first fix relied on the window reporting its size, which the real window apparently does not, so it trusted the flag.
- Now: the window is created un-maximised (a maximised-at-creation window kept its 1320 x 740 size), then asked to maximise from the first frames. When it reports maximised and its size cannot be checked, it is restored and maximised once anyway (what the double press does), then trusted. With a known size the 90 % check from above still applies.
