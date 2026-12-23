# v6 egui upgrade: decisions

egui and eframe 0.29 → 0.38.1 (the newest), egui_extras 0.38.1, egui_plot 0.39, egui-phosphor 0.15, in both editions
(MicroParquet, and Pivotry with `--no-default-features`). Approved by the owner on 22 Dec after the text test
(`pivotry/v6-shots/text-test/`): 0.38 draws text at the browser's weight, 0.29 drew it too heavy. No feature was added or
removed. One PR.

## Build choices
- **Renderer stays glow.** eframe 0.38 defaults to wgpu. glow is what the office laptop already runs, starts faster and
  needs no new GPU path; `default-features = false` with `accesskit, clipboard, default_fonts, glow, links, wayland, x11`.
- **No system fonts** (`system_fonts` off): the app works offline and ships its own fonts; reading the system's fonts would
  slow the start.
- **`monochrome_emoji_fonts`** keeps 0.29's fallback emoji font, so ↻ and ⚠ still draw.
- **Font:** the owner compared Source Sans 3 with Inter, IBM Plex Sans and Noto Sans on the Data page
  (`pivotry/v6-shots/fonts/`) and kept Source Sans 3.
- **Tests:** epaint 0.38 asserts in debug builds when a frame's texture changes are dropped, which the headless screen tests
  do on purpose. `[profile.dev.package.epaint] debug-assertions = false` turns that one check off for tests only.

## What 0.38 changed and how the app keeps its look and behaviour
- **Frames and windows measure their outside.** A frame's line now counts inside its size (as CSS `border-box`), and a window's
  min, max and default sizes are its outer size (frame, line and title bar included). Menus, popovers and dialogs subtract
  their line (`theme::framed_inner_w`), and `theme::Dialog` adds the frame to the widths it asks for, so every dialog keeps its
  width. Fixed-size prototype dialogs (Manage columns and the others) size their inside as before.
- **Dialogs reached their size one footer-height per frame** (0.38 lays a window out in last frame's size). The scrolling
  middle is now offered its full height, so a dialog has its size on the second frame.
- **Menus close on a click outside or when an item closes them,** as in 0.29. 0.38 closes a menu on any click inside it,
  which shut the Zoom menu after "Zoom in" and hid the reason of a greyed item such as "Show rows". All menus go through
  `kit::overlays::menu_button`, `menu_config` and `context_menu_keep_open`.
- **Column search boxes keep the cursor.** 0.38 took the focus away again when the click that opened the list ended; the box
  asks for it on the next frame too.
- **No scroll fades and no rubber band.** 0.38 fades content at a scroll area's edges and lets a scroll spring past the end.
  The prototype is a browser page on Windows and does neither, and a faded table row reads as a different value
  (`theme::no_scroll_effects`).
- **Panel edges:** 0.38 moves a 1 px line onto the pixel grid, which left half a pixel bare under the top bar and above the
  status bar at App 150% (the every-pixel test caught it). The panel borders are 1 pt bands now, and egui's own separator is
  off on the panels that draw their own border.
- **Text boxes measure their outside too.** A text box's `desired_width` now includes its inner margins (0.29 added 2 × 4 pt
  on top), and a hint wider than the box is cut with "…" where 0.29 let it run past the box. Prototype sizes are CSS
  `border-box`, so new v6 boxes now match exactly; the old filter dialog's value box keeps its 0.29 size (138 pt), and the
  second box of "between" shows the example alone (the word "and" before it says it is the upper limit; hover says so too).
- **Buttons are never narrower than their text and padding.** The Steps panel's Save macro / Load / To .py row uses 8 pt
  padding so the three still fit the 316 pt panel.
- **Linked chart panels** each get at least one chart's least height (a scrolling panel scrolls to the rest); at 1219 × 686
  the gap-ladder template's two panels said "too small to draw".
- Corner radii, margins and shadows are whole numbers in 0.38: fractional margins (for example 10.94) round to the nearest
  point, and the dashboard tile's 1.5 pt shadow offset is 2.
- The API renames (panels inside a `Ui`, `App::ui`, `CornerRadius`, `Popup`, `content_rect` and the rest) are mechanical.

## First-start size
The owner's side-by-side shots (22 Dec) show the prototype in the browser at the same size as the app at **App 100%** on a
100% Windows screen. Windows scales the browser and the app alike, so App 100% matches the browser at 125% too. The first
start is now **100% on every screen** (`theme::UI_ZOOM_DEFAULT`). D6's pick (125% on a 100% screen, 105% at 125%) and its
code are gone. A zoom the owner saved is kept. The screen tests still run at App 105% (`tests::SCREEN_TEST_ZOOM`), the size
they were written for.

## Page check (1920 × 1040, App 100%, light and dark)
Prototype pictures from Chromium with a local Tailwind 3 build of the page's classes (the Tailwind CDN is not reachable from
the build machine), app pictures from the screen-test rasteriser (`D6_WRITE_PAGES=1`). Side-by-side pairs:
`pivotry/v6-shots/egui/<page>-light.png` and `-dark.png`.
- At App 100% the app and the browser are the same size: top bar, ribbon, grid rows, side panel and status bar line up within
  a pixel or two. Text weight now matches the browser (the reason for the upgrade).
- Differences seen are not from egui: the pictures use the test data (other numbers, three steps instead of four, no recent
  projects), and the Visuals and Dashboard pictures of a plain file show empty pages (the prototype ships sample visuals).
- Visuals and Dashboard with real content (1536 × 864, the Q3/B1 rigs): a Combo and a Donut visual, and a dashboard with both
  as cards (`Q3_WRITE_SHOTS=1`, `visuals-combo-*`, `visuals-donut-*`, `dashboard-cards-*`). Against the same rigs' 0.29
  pictures nothing moved or broke; only the text is lighter. One fault found and fixed: in a narrow card a white value inside
  a bar ran past the bar's sides. Such a value now must fit the bar's width, else it goes above the bar or is counted in
  "N labels hidden", as the prototype does (test `q3_a_white_value_inside_a_bar_never_runs_past_the_bar`).

## What egui cannot match (told to the owner)
- Bold 700 is drawn with the semibold font (no 700 face is bundled), as before.
- The shared dropdowns, tick boxes, buttons and dialog frames still have egui's look until the restyle session.
- Pixel-exact anti-aliasing of thin lines differs slightly from Chromium's.
