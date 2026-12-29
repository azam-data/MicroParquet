# A side panel you can drag (Pivots and Visuals)

Owner's request (29 Dec 2026): the right side panel takes too much of the laptop's screen and is fine on the desktop, so its width
should change by dragging. In the prototype both panels are fixed; their widths there (305 and 308) stay the normal ones here.

## What was chosen

- **Drag the panel's left edge.** The pointer turns into a two-way arrow and the edge shows a line. A double-click brings back the
  normal width. It works like the Data page's side panel, which could already be dragged wider.
- **From 230 points to half the page.** Below 230 the Analytics cards and the four chart types in a row no longer fit.
- **Each page has its own width.** A ready-made design on the Visuals page uses the Visuals width.
- **Kept on this computer** (`settings.json`: `pivots_panel_width`, `visuals_panel_width`), not in the project: a laptop and a desktop
  can differ with the same file. The project file format does not change. On a smaller window the panel is drawn narrower and the kept
  width stays.
- **In a narrow panel** the grey hint beside "Fields" goes when there is no room for it.

## Checks

`src/ui/v6_sw_tests.rs` drags and double-clicks the edge at 125% scaling. Pictures: `SW_WRITE_SHOTS=1`.
