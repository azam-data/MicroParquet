# v6 B1: Dashboard studio, decisions

What was built: the Dashboard page redrawn to the v6 prototype (`navigate('dashboard')`). Slicer strip with "+ Filter",
bookmarks select and "+ Bookmark", the page-shape switch (16:9 / 16:10 / 4:3), the layout select (12-column grid, Grid 1–4
per row, Free), Templates, Auto-Explore, Export and Present; the pages column; the canvas with cards that drag, resize by the
corner, go Immune or Focus; the Card Inspector (width and height sliders, Immune, per-kind settings, Add Dashboard Card); the
Auto-Explore preview dialog; Present mode.

Code: `src/dash_columns.rs` (engine: 12-column places, spans and limits, corner drag, move, page shapes, starter templates),
`src/ui/v6/dashboard.rs` (page and bar), `dashboard_canvas.rs`, `dashboard_inspector.rs`, `dashboard_menus.rs` (menus,
Auto-Explore dialog), `src/ui/theme_dashboard.rs` (DASH_* sizes with the prototype's names). The old dashboard screen
(`render_dashboard_main`, page settings, KPI editor, quick-pick, add-filter dialog, layout confirm, design settings, tile
frame helpers) is deleted, with its tests moved onto the new screen.

## Format
- Project format is now **version 10** (R1 took 9 while B1 was open): `PageLayout::Columns`, `DashItem.span`
  (`{cols, height}`, written only when set) and `DashItem.immune` (written only when true). Fixtures and replay hashes
  regenerated; a version 9 file is refused with the usual plain message.

## Choices
- **12-column grid** is the layout of every new page (prototype default). Cards flow in rows like CSS grid, with no
  backfilling. Width 3–12 columns, height 96–520 px; the corner drag takes whole columns and 8 px steps, as the prototype's
  `Math.round(h/8)*8`. A drag with no up/down move keeps the height (the prototype would pull 250 to 248).
- **Page shape** (16:9 / 16:10 / 4:3) sets the page height for a 1000-unit width: 562.5 / 625 / 750.
- **Layout switch** applies at once and is one Ctrl+Z; the old "Switch layout / Keep layout" dialog is gone. "Allow overlap"
  is a toggle in the layout select on Free pages.
- **Immune**: page filters and cross-filter clicks leave an immune card alone (engine `cross_for` returns none).
- **Bookmarks** are the saved views, with a "Follow latest period" box; the default name is the prototype's
  "Custom ALCO View n". Slicers allow several values.
- **Templates**: the prototype's 4 starters (Executive, Scorecard, Trend, Blank) add a 12-column page and keep the other
  pages; plus Power BI theme, house colours and design pictures. The old 7 built-in templates and the "Wide grid" preset
  are removed.
- **Auto-Explore** shows a preview (4 numbers, up to 4 charts as plain bar strips, all from the engine over every row) and
  "Add as a dashboard page" adds pages; it no longer replaces the dashboard. A lone empty page is replaced.
- **KPI from a column** and KPI settings use the KPIs page's code (one place).
- **Bar Chart Card** opens a list of the open visuals and pivots. **Dynamic Narrative Card** is a text card.
- Errors show in a red strip under the bar. Esc lets the selected card go when nothing else is open.
- The card title no longer opens the source tab on click; right-click ▸ Open source does.

## Not matched to the prototype (egui or scope)
- Icons: Phosphor glyphs for 🔖, ⋮⋮, ⤢, ✕, ✦ and ▶.
- Numbers use mono SemiBold, not Bold (no bold mono font in the app).
- The KPI card's second line shows the change or the period, not "36 accts".
- A KPI number shrinks to fit a narrow card (minimum 13 px); the prototype lets it run out.
- Card buttons (Immune, Focus, ✕) take no room until the card is pointed to; the prototype keeps their room.
- Narrative card: `{{tokens}}` are not worked out (text only).
- "+ Filter" drops out when the slicer pills fill a narrow bar.
- Export ▸ Excel and JSON are dimmed "Not in the app yet." (B2).
- The "Clear" button (all page state) is gone; the cross chip clears the cross filter.
- Selects (layout, bookmarks) use the app's own popup, no backdrop blur.
- The guide pictures in `docs/guide/img` are not regenerated in this PR (as in earlier v6 sessions); the two wide-grid
  pictures were deleted with the feature.
