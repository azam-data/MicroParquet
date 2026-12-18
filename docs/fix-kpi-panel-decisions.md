# Fix: a tile's settings panel stayed open over the Dashboard

- Cause: the floating panel (opened when a tile is selected, e.g. a new KPI) closed only on a click on the empty page. Esc, a click on the toolbar, and Present mode left it open (it showed over the cards in a presentation).
- Fix: it also closes on Esc (the first Esc goes to a text box or drop-down list that has the keyboard), on a press anywhere that is not the panel, its drop-down lists or the page (the page and the tiles handle their own clicks), and when Present is switched on. It is not drawn in Present mode.
- Test: `ui13_a_tiles_panel_also_closes_on_esc_and_in_present_mode_and_on_a_click_on_the_toolbar` (fails without the fix).
