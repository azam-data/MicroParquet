# v6 V3: KPIs page: decisions

Session V3 of the Pivotry v6 build plan. Both editions. Checked against `Pivotry-v6.html` (`renderKpiStudio`, `openQuickKpi`), measured
with `getBoundingClientRect` in a Tailwind 3 build at 1536 × 864 (html 12.5 px). Pictures: `pivotry/v6-shots/v3/` (prototype_*.png,
app_microparquet_*.png, compare_*.png). Prototype body `line-height` is **1.4** (the app's `SHELL_LINE` is 1.5); this page uses 1.4
(`KPIS_LINE`), so its card is 120.3 px high as in the prototype. Other pages still use 1.5 and are about 7 % taller than the prototype
in text lines: one job for a later session.

## What changed
- **The page** (`src/ui/v6/kpis.rs`, sizes in `theme_kpis.rs`, each with the prototype's class): 42 px toolbar ("KPI cards", count,
  "+ KPI from a column…", "+ New KPI card", Send to Dashboard, Send to Report), a 3-column grid (max 1000 px, gap 10.94 px) of cards
  (title, band dot, number, change, sparkline), and the 300 px inspector (Author mode). The old list of cards (S1) is deleted.
- **A card is a KPI item of the project's dashboard**, so it is the same card on the Dashboard page, in the report and in exports.
  Its number, change, sparkline and band come from the engine (`kpi::compute_kpi` on the worker, `kpi::view` for the words); the
  page asks the worker for the cards of every dashboard page (`kpi_tick`, same signatures as the Dashboard's own tick).
- **Inspector** (`kpis_inspector.rs`): Title, Measure, Compare with, Red / amber / green, Sparkline, Number format and the note. The
  rules are plain functions (`apply_edit`) with tests. A change that cannot be made is refused in words and the card is left as it was.
  - *Compare with*: Last month = prior period, Same period last year = SPLY, **Target** = no comparison but a target, Nothing. Target
    needs a target first; Nothing is refused while the card has a target (both would otherwise look the same).
  - *Red / amber / green*: **From the measure's targets** puts the measure's own band on the card (`band_as_kpi_target`: the green limit is
    the target, amber runs to the red limit); a measure with no band is refused. **Custom for this card** keeps a typed target in the
    card's own unit and adds Good direction, Target, Green within % and Amber within % (not in the prototype; the engine's bands need them).
    **None** clears target and limits. The line under it says the bands in words ("Green ≥ 2,000.00 M · Amber ≥ 1,750.00 M").
  - *Number format*: Follow the units setting (Automatic), Plain, Lakh, Crore, Millions. A typed target follows the unit (2,000 M
    becomes 20,000 Lakh), so it never changes meaning.
  - *Measure*: model measures and formula measures. A card made from a column shows "Sum of Balance" there.
- **KPI from a column** (`kpis_quick.rs`): Column, Work it out as, Title, Add card. The choices and rules are the engine's
  (`quick_choices`, `quick_default`, `quick_measure`): a rate is weighted by its balance, a balance is read on the snapshot date
  ("Closing balance (stock)"), a table with several date columns and no snapshot date is refused in words. Works on a plain file:
  adding the first card makes the project and the dashboard, as the Dashboard's quick measure does. A Table select is added only when more
  than one table is open.
- **+ New KPI card** adds an empty card (compare last month, sparkline on) on the dashboard's open page: it says "Pick a measure in the
  card's settings." until one is picked.
- **Send to Dashboard** opens the Dashboard page on the selected card's page (the cards already live there). **Send to Report** adds a KPI
  strip of the cards that show a named measure and says which cards it left out; with none it says so.
- Every edit goes through `settle_dashboard_edit` (undo, step log, Viewer mode refusing it); typing in a box is one undo step.
- Old code deleted: the S1 list page text (`KPIS_*` words) and its tests; the `Go to the Dashboard` button.

## Not matched (told to the owner)
- **Sparkline**: the prototype's cards all have one. A card over a whole table (KPI from a column) has no calendar to draw it from, so it
  has none; a card on a measure with the model calendar has the engine's 12 periods (not 6), so the checkbox says "last 12 months".
  The drawing keeps the prototype's 100 : 30 shape (it is narrow and centred there too); the line is the accent colour, 1.46 px.
- **Delete card**: the prototype has none either; delete a card on the Dashboard page.
- **The number** is the app's mono SemiBold (the prototype's is JetBrains Mono Bold; the app has no Bold mono) and has a space before the
  unit ("36,182.25 M", the engine's wording; the prototype has "2,099.56M"). A number too wide for its card gets smaller, never cut.
- **Delta line**: the prototype's "+3.2% vs last month" is the engine's change ("+125.00 M · +2.66%") with "vs last month" or "vs same
  period last year"; a card compared with its target shows "Target … · % of target · green" in place of it.
- **Selects** are the app's drop-down (a caret icon, the list under the box), not the browser's native select.
- **Band dot colours** are the prototype's fixed green, amber and red in both themes.
- **Compare with** wording is the prototype's; "Last month" is the model's prior period (the calendar is monthly).
- No backdrop blur behind the dialog (egui cannot blur): a plain tint, as in the other dialogs.
- "+" is a plain plus (the prototype uses a full-width one), as on the other pages.
- Buttons are 22.5 px high (the shared button, 1.5 line) against 21.4 px in the prototype.
- The measure format settings (M2: format, decimals, scale) are not used by cards yet.
