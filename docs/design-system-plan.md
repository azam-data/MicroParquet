# MicroParquet design system overhaul plan

Nov 26, 2026 · @humayun

Ten phases (about 26 build sessions) make the whole app and its exports look like one polished product, run fast and stay offline; nothing is built yet.

## In one page

The dashboard looks patchy because the app runs on several unrelated design systems; the fix is one token source, one tile and component kit, then speed, auto-explore and export fidelity. Found by reading the code:

1. **Two palettes that don't match.** The app (`ui/theme.rs`) uses cool greys with blue `#1F5FAD` (and amber `#E8A33D` in dark mode). The charts (`charts/tokens.rs`) use warm greys (`#FCFCFB`) and a different blue `#2A78D6`, so a chart is an off-white box inside a white tile. The HTML export holds a third hand-typed copy, and the PDF and PowerPoint code hold more.
2. **Tiles have no shared anatomy.** Title, padding and border are decided tile by tile. KPI cards mix 28/14/12 pt text with fixed-size sparklines, bullets and gauges.
3. **Charts are drawn loud.** Each carries its own title, legend, axis lines and gridlines, and defaults to the 8-colour set even for one series.
4. **Tables and KPI cards look like app widgets**, not report elements.
5. **One-off sizes everywhere.** `theme.rs` has about 150 constants, many used once.

| Phase | Name | Sessions | What you will see afterwards |
| --- | --- | --- | --- |
| DS0 | Baseline and measuring tools | 1 | Nothing new; before pictures and speed numbers exist |
| DS1 | One token source and theme engine | 2 | Charts and app share one palette; no off-white boxes |
| DS2 | The dashboard look | 4 | Grey canvas, equal tiles, new KPI cards and tables, filter pills |
| DS3 | Speed and smoothness | 2 | Hover, drag, resize feel instant; idle CPU near zero |
| DS4 | Component kit and app chrome | 3 | Buttons, tabs, rail, menus, dialogs all consistent |
| DS5 | Views: Data, Report, Model, Assistant | 3 | Polished grid, model diagram, assistant, start screen |
| DS6 | Auto-explore (X-ray) | 3 | One click builds a starter dashboard from any table |
| DS7 | Export fidelity | 3 | PDF, HTML, PPTX, Excel look like the screen |
| DS8 | Bank themes, accessibility, density | 2 | Your bank's colours; keyboard, contrast, colour-blind checks pass |
| DS9 | Hardening and release | 1 | Before/after report, guide update, release candidate |

## Ground rules and design language

**Rules for every phase (DS0 to DS9).** No new crates in any DS phase (connector and PDF crates live in the separate Pivotry OB2/OB2p phases), no web fonts, no network. A phase changes looks and feel, never a number: the calculation tests pass untouched. New saved fields get `#[serde(default)]`. Light and dark are written together. Decisions go to `docs/design-system-decisions.md`. One commit per task ID.

**Colour by role, not hex.** Screens ask for "card surface" or "positive", never a hex value.

| Group | Roles |
| --- | --- |
| Surfaces | canvas (behind tiles), surface (tiles, dialogs), surface\_raised (menus), surface\_sunken (inputs, table header), scrim |
| Lines | border\_subtle, border\_strong, focus\_ring |
| Text | primary, secondary, tertiary, disabled, on\_brand, link |
| Brand | brand, hover, pressed, soft, soft\_border |
| Status | good, warn, bad, info, each with a soft background and a text shade passing 4.5:1 |
| Data | 8 categorical series, 13-step sequential ramp, diverging, de-emphasis grey, target and band |

One cool-slate neutral family for app and charts. A chart has no background of its own (it inherits the tile). Dark mode is designed, not inverted. The brand hue is the same in light and dark. Starting light palette, validated in DS1: canvas `#F4F6F9`, surface `#FFFFFF`, text `#14202E` / `#46546A` / `#66758A`, brand `royal blue, about #4169E1 (4.8:1 on white; DS1 picks the exact hex)`.

**Type scale** (Source Sans 3 for everything, numbers included, because its figures are tabular; mono only for code):

| Role | Size | Use |
| --- | --- | --- |
| display | 32 semibold | KPI hero number |
| title | 20 semibold | Dashboard and dialog titles |
| heading | 16 semibold | Panels, sections |
| tile\_title | 14 semibold | Tile heading |
| body | 14 | Text, table cells |
| small | 13 | Secondary text, filter labels |
| caption | 12 | Units, notes, axis labels (smallest on screen) |

**Spacing** 4, 8, 12, 16, 24, 32. **Radius** 4 chip, 6 control, 10 tile/card/dialog, pill. **Elevation** 0 flat; 1 tile (hairline plus soft shadow in light, hairline only in dark); 2 menus; 3 dialogs with scrim. **Stroke** 1 px hairline, 2 px chart lines and focus ring.

**Motion.** Hover and press 90 ms, panels and tabs 150 ms, dialogs 120 ms, charts draw in 250 ms only on first appearance or data change, skeleton placeholders while a tile calculates. A "Reduce motion" setting makes it all instant; nothing animates when idle.

**Density and width.** Comfortable (row 32) or Compact (row 26). Width classes: under 1000, 1000 to 1500, over 1500. A dashboard page below scale 0.7 reflows to 2 then 1 column on screen; exports keep the designed layout.

### Spaciousness: why the screen feels cluttered, and the fix

Power BI shows more tools yet feels airy; ours shows fewer yet feels cramped. The code explains it (estimates at the default 1320x740 window, measured properly in DS0.6):

1. **The canvas gets only about half the window.** Fixed bars take 116 pt of height (top bar 44, tab strip 40, status bar 32) before the view's own rows. The rail (68) plus the right panel (316) take about 31% of the width; on the Dashboard the two fixed side panels (200 and 216) take about 38%.
2. **Outlines everywhere.** Every idle button, combo box and checkbox has a border, cards add another, panels add separator lines, tables are striped: many equal boxes, so the eye sees boxes, not content.
3. **One tight rhythm.** Gaps are 8 pt and 6 pt everywhere; the space between groups is almost the same as inside a group, so nothing reads as a group.
4. **No figure and ground.** Top bar, status bar, side panel and content are the same white slab; the content does not stand out from the chrome.
5. **Tiles are crowded inside.** A KPI card stacks up to six small text lines, and tile text keeps its point size while the page shrinks with the window.
6. **Everything is always visible,** and tile settings open as a floating popup over the tile being edited.
7. **Small start.** The window opens at 1320x740, and your office laptop (1080p at 125% scaling, confirmed) gives 1536x864 usable points, about 1463x823 after the app's own 1.05 zoom.

**What Power BI does that we don't:** it keeps the work area huge and everything else quiet (grey backdrop, white page, panels that fold away); buttons have no outlines until you point at them; gaps between groups are bigger than inside them; tools sit in labelled collapsible groups and the properties of the selected visual open in a side pane, not a popup on top of it; a card shows one number and one label.

**The fix, ten testable rules:**

| ID | Rule | Acceptance |
| --- | --- | --- |
| SP1 | Canvas budget: work area at least 60% of the window with the right panel open, 75% with side panels collapsed | Layout test at 1536x864 (office laptop), 1920x1080 and a 1280x720 stress size |
| SP2 | Chrome diet: fixed bars at most 84 pt in Compact (top 40, tabs 32, status 24); one toolbar row per workspace | Test sums panel heights |
| SP3 | Flat until hover: no borders on idle buttons, no striped rows, no box inside a box | Outline count down at least 40% vs baseline |
| SP4 | Three-tier rhythm: 8 inside a group, 16 between groups, 24 between sections; panel padding 16 | Kit spec and lint |
| SP5 | Figure and ground: grey canvas backdrop, white pages, tables and charts; one hairline where regions meet, no double borders | Screenshot check |
| SP6 | Collapse everything: rail (icon-only 48), right panel, Dashboard pages and properties panels collapse, resize, remember state, fold below 1100 pt; Focus mode shows only the canvas | Persistence test |
| SP7 | Progressive disclosure: at most 7 toolbar items plus More; accordion inspector sections; KPI card shows value, change and label (3 lines) by default | Text-line test |
| SP8 | Tile text scales with the tile; below a limit the subtitle and legend drop away instead of overlapping | Layout test at 3 scales |
| SP9 | Charts breathe: plot area at least 70% of tile body height; no legend when direct labels fit | Layout test |
| SP10 | Start big: first run opens maximised and remembers size; test sizes 1536x864, 1920x1080 and 1280x720 | Settings test |

**Seven ideas borrowed from the ChatGPT blueprint, and where they land:** tile settings move from the floating popup into the right inspector (DS2.2); one provenance line (source, filters, as-of, unit) on every tile, the status bar and the exports (DS2.2, DS7); a number is never truncated, it shrinks or gets a tooltip (DS2.3); null, zero, blank and parse-failure cells look different (DS5.1); status-bar items are clickable (DS5.6); the assistant shows a mode label and honest search states (DS5.4); one toolbar row per workspace (DS4.4, SP2). A Model validation view is noted as a later product feature.

## DS0 to DS2: baseline, tokens, the dashboard look

### DS0 Baseline and measuring tools (1 session)

Goal: know where we are, and build the tools that prove each later phase.

- **DS0.1** Screenshot harness: one test renders 16 canonical screens, light and dark, to `docs/design/shots/<phase>/`, with a before/after contact sheet.
- **DS0.2** Audit: every raw colour and size outside the token files, and every duplicate palette (UI, charts, `page.css`, `pptx.rs`, `dashboard_pdf.rs`).
- **DS0.3** Speed baseline: frame time, layout calls and shapes per frame for 5 scenarios (100k-row table, 12-tile dashboard idle, hover and resize, 5,000-mark chart, large pivot).
- **DS0.4** Specimen sheet to confirm Source Sans figures align in columns of Crore values.
- **DS0.5** Check which exports can be pictured in the cloud container (PDF, HTML, PPTX) and which you must open yourself.

Acceptance: 16 baseline screens in both themes, audit counts, numbers for 5 scenarios, no behaviour change.

### DS1 One token source and the theme engine (2 sessions)

Goal: one place defines colour, type, spacing, radius, elevation and motion; the app, charts and every export read it.

- **DS1.1** New library module `src/design/` with the role tokens; `ui/theme.rs` keeps only the egui adapters.
- **DS1.2** Theme engine: one brand colour produces the full set, derives the ramp, picks text-on-brand by contrast, nudges any role below 4.5:1. Themes live in `portable_data/themes/*.json`.
- **DS1.3** Rewire app and chart tokens; charts become transparent on the tile; keep the validated 8 series colours; add a single-series brand default and a "highlight one, grey the rest" mode.
- **DS1.4** HTML CSS variables and the ECharts theme are generated from the tokens; the hand-typed `page.css` colours go.
- **DS1.5** PPTX, PDF and Excel read colours from the tokens (duplicates deleted).
- **DS1.6** Checks: contrast test, colour-blind test, a lint that finds no raw colours outside the token files.

Acceptance: changing the brand colour in one file changes app, chart, HTML, PDF and PPTX together (a test finds the new hex in all four); no off-white box inside a tile; every number unchanged; old projects load.

### DS2 The dashboard look (4 sessions)

This is the phase that answers "patchwork". One `tile()` function draws every tile:

```
canvas ------------------------------------------------
  +--------------------------------------------+  radius 10, hairline, elevation 1
  | 16  Deposit mix by product        ...  [ ]  |  tile_title 14 semibold; actions on hover only
  |     BDT Crore - as of 31 Oct 2026          |  caption 12, secondary text
  |                                            |  8 gap
  |  [ body: chart / KPI / table ]             |
  |  Note or filter badge (only if present)    |  caption, tertiary
  +--------------------------------------------+  16 padding, 12 between tiles
```

- **DS2.1 Chart style v2** (one layout engine for screen and PDF): no in-chart title; horizontal gridlines only at 60% alpha; no axis lines except zero; legend top-right, clickable, dropped when direct labels fit; rounded bar tops; 2 px lines with last-point label; soft gradient under a single area; donut instead of pie; crosshair and popover tooltip; draw-in on first appearance.
- **DS2.2 Tile frame and page:** grey canvas, white tiles, gap 12, one-line titles with tooltip, consistent unit subtitle, invisible top-edge move grab, 2 px brand selection outline.
- **DS2.3 KPI card v2:** label, hero number with unit suffix, delta pill (arrow plus words, never colour alone), full-width sparkline with soft fill, target as a thin bar, graphics resize with the tile, empty and error states in the same card; a 4-card strip is the default first row.
- **DS2.4 Table v2 and page header:** no zebra, hairline rows, right-aligned tabular numbers, totals row, sticky header, optional data bars and heat tint; page header with as-of chip, filter pills instead of combo boxes, and a Presentation mode (full screen, type x1.25).

Acceptance: the 12-tile dashboard shows a grey canvas, equal padding, one title and unit style, at most one legend per chart, no vertical gridlines; a lint finds tile borders drawn only in `tile()`; KPI cards at 3 tile sizes have no clipped text; every `ItemData` hash of the Phase 10 sample dashboards is unchanged; fits 800x560; one series uses the brand colour, 9 series fold the smallest into "Other".

## DS3 to DS5: speed, component kit, the views

### DS3 Speed and smoothness (2 sessions)

Target: under 16.6 ms per frame in common cases and about 0% CPU when idle. Hotspots found by reading the code, to be confirmed by the DS0 numbers:

| Hotspot | Where | Fix |
| --- | --- | --- |
| Every chart is laid out twice per frame, uncached, on every mouse move | `ui/chart_render.rs` `show_chart_with` | Cache the layout keyed by data, options, size, theme; draw only the hover overlay per frame |
| `dashboard_tick` clones the whole dashboard and rebuilds every item signature each frame | `ui/dashboard.rs` | Revision counter; recompute only on change |
| Release profile is `opt-level = "z"` (smallest) with fat LTO | `Cargo.toml` | Measure `opt-level = 3` for the paint path only (`epaint`, `egui`, our chart code); keep if exe growth under about 15% |
| `format!` per cell per frame in tables and KPI text | `ui/table.rs`, `ui/dashboard.rs` | Cache formatted strings for the visible window |
| Unconditional `request_repaint()` while jobs run | `ui/steps.rs`, `ui/jobs.rs`, `ui/tabs.rs` | Repaint only while a job, animation or drag is active |
| One shape per mark in big charts | `charts/layout.rs` | Merge same-colour shapes into one mesh; down-sample lines to pixel width, tooltip still uses full data |

Tasks: **DS3.1** layout cache and revision counters; **DS3.2** string cache, repaint discipline, mesh merging, down-sampling; **DS3.3** release-profile experiment; **DS3.4** motion layer, Reduce motion setting, skeleton tiles.

Acceptance: idle 12-tile dashboard makes 0 layout calls per frame (deterministic test), hover at most 1; median frame time at least 3x lower than baseline and p95 under 16.6 ms on the build machine and re-measured on the 8 GB office laptop (Core Ultra 5, Windows 11), which is the target that counts; memory under 2 GB with a 12-tile dashboard on a 1-million-row file; idle CPU under 1%; scrolling 100k rows has no frame over 33 ms; no visual change except motion. A test changes each cache input and checks it misses.

### DS4 Component kit and app chrome (3 sessions)

No screen draws its own button, input or container; everything comes from `ui/kit/`.

| ID | Components | States |
| --- | --- | --- |
| DS4.1 | Button, icon button, segmented control, checkbox, radio, switch | primary / secondary / ghost / danger; hover, pressed, focus, disabled, loading |
| DS4.2 | Text, number, combo, search, date fields | focus, error message, unit suffix (Cr, %, bps) |
| DS4.3 | Chip, filter pill, badge, delta pill | selectable, removable, status with icon |
| DS4.4 | Tab strip, rail, top bar, breadcrumb, toolbar | selected, overflow, closable, reorder |
| DS4.5 | Menu, popover, rich tooltip, command palette | elevation 2, keyboard navigation |
| DS4.6 | Dialog frame (S 420 / M 640 / L 960), notices and toasts, empty state, progress, skeleton | Esc closes, Enter confirms, scrim |
| DS4.7 | Kit gallery (`Help > Design kit`): every component in every state | screenshot target |

Acceptance: a spec table per component in `docs/design/kit.md`; a lint (with a shrinking allow-list) finds no hand-built frames or raw colours in `ui/*.rs` outside the kit; all dialogs fit at 800x560 and 1320x740; a visible focus ring everywhere; disabled controls explain why on hover.

### DS5 The views (3 sessions)

> **Scope note (shared 6-panel shell alignment):** Both Pivotry and MicroParquet will adopt the same 6-panel shell in `OB3a` (`Data`, `Model`, `Measures`, `Visuals`, `Dashboard studio`, `Report studio`). Focus DS5 on the **inner workspace components** reused directly by the 6-panel shell (data grid, tile frame, model ER cards, assistant panel, start screen) and avoid over-investing in the old 4-view navigation chrome that `OB3a` replaces for both apps.

- **DS5.1 Data view:** grid per the table rules, column type icons and sort arrows, nulls as a muted dash, filter pills above, quiet footer summary, density switch, schema dialog rebuilt on one column spec.
- **DS5.2 Report view and chart tabs:** chart tabs use the tile frame so a chart looks the same in a tab, a dashboard and a PDF; chart studio and pivot builder in kit controls; drill-path breadcrumbs.
- **DS5.3 Model view:** tables as cards with header band and key icons; relationship lines with cardinality markers, orthogonal routing.
- **DS5.4 Assistant panel:** status dot, user bubble in soft brand, answer as a plain block with source chips, "Not from the guide book" as a warn badge, shimmer while answering.
- **DS5.5 Start screen and empty states:** drop zone, recent files, sample data, the three main jobs as cards; every empty view gets a purposeful empty state.
- **DS5.6 Status bar and errors:** one notice style; errors say what to do with a button; long jobs show a progress pill with cancel.

Acceptance: screens S01 to S16 share header height, panel padding, title and button style; nothing left on the lint allow-list except Settings and Export; each view has a before/after pair; screens fit at 800x560.

## DS6 and DS7: auto-explore and export fidelity

### DS6 Auto-explore, the X-ray (3 sessions)

Metabase's X-ray builds a starter dashboard from any table. MicroParquet's version is offline and rule-based with no AI, so the same table always gives the same dashboard and every number reconciles to the table.

**Entry points:** right-click a tab or the start screen (**Explore this table**); a column header menu (**Explore this column**); a chart or pivot mark menu (**Explore this segment**, compared with all).

**How it decides:**

1. **Profile** each column with the existing `column_stats` and schema: date, measure, rate, dimension (up to about 50 values), identifier or flag. Schema hints win, then names (balance, rate, branch, product, wing), then statistics.
2. **Pick the story:** main measure (the schema's balance column, else the largest numeric sum), main date (latest data date as as-of), dimensions ranked by interestingness (3 to 20 values best, concentration, spread over time).
3. **Recognise banking shapes** (deposit, advances, trial balance, investment, maturity ladder) and use the matching chart template and report-pack recipe, such as gap ladder, deposit mix, CL migration.
4. **Compose** at most 12 tiles on the 3x4 grid: KPI strip (total at as-of with change, row count, average rate, top-3 share); trend by month and stacked by the best dimension; top 10 bar, donut of the second dimension, histogram; biggest movers and a data-quality tile; page filters for as-of month and two dimensions.
5. Each tile has a "Why this tile" line. A banner says it is a starter dashboard and fully editable.
6. **Fail loudly:** a mixed-type column or unmapped code gives a notice tile saying what is wrong. A tile that does not reconcile with the table total is dropped and reported.

Tasks: **DS6.1** `explore.rs` (pure functions: roles, scoring, recipes, tested); **DS6.2** the three entry points, progress pill, banner, one-step undo; **DS6.3** banking-shape recognition and 5 fixture tables (deposit, advances, trial balance, plain, bad column) with snapshot tests.

Acceptance: each fixture gives 6 to 12 tiles with no error tile except the bad-column one, within 3 seconds for 1 million rows; same input gives the same JSON; every KPI and top-10 total reconciles to the table sum; the page looks like any other dashboard and exports to PDF, PPTX and HTML. Risk: odd tables give arbitrary tiles, so fewer and better tiles win and the skipped ones are explained.

### DS7 Export fidelity (3 sessions)

Goal: an exported dashboard looks like the screen. Every output reads the same tokens.

| Element | PDF | HTML | PPTX | Excel |
| --- | --- | --- | --- | --- |
| Fonts | Source Sans embedded | embedded subset, Segoe UI fallback | Segoe UI (Source Sans is not on office PCs), 10% slack in text boxes | Segoe UI or Calibri |
| Palette | tokens | CSS variables and ECharts theme | colours in `theme1.xml`, so edited charts inherit | workbook theme colours |
| Charts | same layout engine | ECharts configured to match | native editable, styled in XML | native, styled |
| KPI card | drawn natively | HTML card | grouped shapes | formatted cells |
| Gradient, rounded bars | yes | yes | solid fill (limit) | solid fill (limit) |
| Page header and footer | logo, title, as-of, Page n of N, confidentiality text | header bar | master slide footer | print header and footer |

- **DS7.1 HTML:** generated CSS and ECharts theme, tile and KPI equal to screen, embedded font subset, reflow below 900 px, dark toggle, reduced motion, ARIA and a table fallback; the 5 MB email check stays.
- **DS7.2 PDF:** A4 landscape dashboard pages (with page size, portrait/landscape orientation, margins, running header/footer with optional logo, page numbers, and repeating table headers built as parameterized primitives so Pivotry's `OB3c` Report Studio composes directly on top of them), tile frames, KPI v2, tables v2, always white (print-safe).
- **DS7.3 PPTX:** real theme with bank colours and fonts, slide master with title, footer and logo, native charts in chart style v2 with theme-coloured series, KPI cards as grouped shapes.
- **DS7.4 Excel:** workbook theme, header style, Crore, lakh, percent, bps and bracket number formats, freeze panes, fitted widths, hidden gridlines, landscape fit-to-width, styled native charts.
- **DS7.5 Parity checks:** an export gallery test builds the sample dashboard to all four formats, renders what the container can, writes a contact sheet; every hex in outputs belongs to the token set; XML golden tests for PPTX charts.

Acceptance: contact sheet shows App, PDF and HTML visibly the same design; you confirm in real PowerPoint (editable charts, theme-coloured series) and Excel (no repair prompt); every export number equals the screen; HTML stays under 5 MB.

## DS8 and DS9, verification, decisions, order

### DS8 Bank themes, accessibility, density (2 sessions)

- **DS8.1 Theme picker** in Settings with a live mini-dashboard preview. Presets named by colour, not bank: Royal blue (default), Teal, Emerald, Crimson, Navy and gold, Graphite. **Custom:** pick one brand colour and the engine derives the rest, shows a contrast report and fixes failing roles. Optional logo for PDF, PPTX and HTML headers. The theme travels with the project file. Light, Dark and System mode.
- **DS8.2 Density and zoom:** Comfortable or Compact; zoom 0.5 to 2.0 kept and chart text scales with it.
- **DS8.3 Accessibility pass:** contrast tests for every preset in both modes; focus ring and keyboard order on every dialog; charts and KPI cards expose a text summary to screen readers (painted charts have none today); a pattern-and-shape option (marker shapes, hatching) that also makes greyscale print readable; minimum text 12 on screen; HTML ARIA.
- **DS8.4 Colour-blind check** of every preset's series set with the existing palette validator.

Acceptance: every preset passes contrast and colour-blind checks in light and dark; switching theme repaints app, chart tab and dashboard without restart; a project opens with the theme it was saved with; a keyboard-only run (open file, build chart, export) works.

### DS9 Hardening and release (1 session)

Empty the lint allow-list and delete dead constants; full before/after report (16 screens, 4 exports, speed table); guide-book screenshots and notes for themes, density, presentation mode and Explore; release candidate and owner checklist.

### How each phase is verified

1. **Before/after pictures** of the 16 canonical screens (start, data table, schema dialog, pivot builder, chart studio, chart tab, 12-tile dashboard, report view, model, assistant, settings, command palette, export dialog, notices, explore result, kit gallery). The build session opens only light; dark ones are written for you.
2. **Deterministic tests** (hard gates): contrast, colour-blind distance, no raw colours or hand-built chrome outside the kit, layout calls per frame, dialogs fit at 800x560, KPI text never clipped, tokens present in each export, old projects load.
3. **Number integrity:** calculation and export tests pass unchanged and the sample dashboards produce identical `ItemData` before and after. A design phase that changes a number fails.
4. **Speed:** counters are hard gates; timings are compared with the DS0 baseline on the same machine.
5. **Owner check, 10 minutes per phase:** three things to look at, one to try, and open the PDF, PPTX or Excel in the real program where exports changed.

### Your acceptance checklist at the end

1. Open one dashboard in light and dark; every tile has the same padding, title and unit style.
2. Hover over every chart: no lag.
3. Resize from 800 wide to full screen: nothing overlaps.
4. Explore a deposit file and a trial balance: a sensible dashboard in seconds.
5. Export PDF, PPTX, HTML and Excel; each looks like the screen and numbers match.
6. Set your bank's colour; app and exports follow.
7. Open a file and build a chart using only the keyboard.

### Decisions I made in the plan (veto any)

1. One cool-slate neutral family for app and charts; charts have no background.
2. Royal blue brand (your choice) in light and dark; the amber dark accent becomes an optional theme.
3. Single-series charts use the brand colour; the 8-colour set only for multi-series.
4. Grey canvas, white tiles, 10 px radius, soft shadow (lighter tiles plus hairline in dark).
5. Source Sans 3 for all text including numbers (tabular); mono only for code; Office files use Segoe UI.
6. Presets named by colour, never by bank.
7. Modest motion, fully switchable; nothing animates when idle.
8. `opt-level = 3` for the paint path only if exe growth stays under about 15%; decided by measurement.
9. Explore is rule-based, deterministic, at most 12 tiles, drops any tile that does not reconcile.
10. Print and PDF are always light. No new dependencies in any DS phase (DS0 to DS9); connector and PDF crates belong to Pivotry's OB2/OB2p phases.

Answered: brand colour is royal blue; speed and memory targets are judged on the office laptop (Intel Core Ultra 5, Windows 11, 8 GB, integrated graphics); the 16 GB desktop is the easy case. **Questions that can wait (defaults chosen):** your bank's brand colour or logo for the first custom theme; the spec of your daily PC (default: 4-core, 8 GB, integrated graphics, 1080p); whether PowerPoint at work has Segoe UI (default: yes).

### Suggested order

DS0 and DS1 first. Then DS2, the visible win, before the full kit, then DS3 so later work is built on a fast base. DS4 and DS5, then DS6 once tiles are stable, DS7 after DS2, DS4 and DS6, then DS8 and DS9. Roughly: week 1 DS0, DS1, DS2.1; week 2 DS2.2 to DS2.4, DS3; week 3 DS4, DS5.1, DS5.2; week 4 DS5.3 to DS5.6, DS6; week 5 DS7, DS8, DS9. Each phase can be merged separately and leaves the app consistent.

Not in scope: new calculations, new banking functions, cloud features, an AI-generated dashboard. The full text, with every acceptance criterion, is `docs/design-system-plan.md` in PR #23.
