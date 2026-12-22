# v6 G5: full-colour emojis

**Chosen:** Noto Emoji (Google, Apache 2.0) as 64 px pictures in `assets/emoji/`, compiled in. 19 emojis (the clock is the owner's addition for Time and Duration badges): every one the prototype
uses in its buttons and labels (globe, doughnut, floppy disk, page, calendar, two charts, clipboard, tabs, key, bookmark, printer,
card dividers, ladder, sparkles, bolt, snowflake, warning).

**Why pictures, not a font:** egui 0.29 draws text from outline fonts only; a colour emoji font (COLR/CBDT) shows blank or one
colour. So `src/ui/emoji.rs` draws the pictures at the text size. Offline, no new dependency (the `image` crate was already there).
A label that starts with the emoji character is drawn as picture + words (`model::button`, top bar buttons and switches,
select boxes, Home pills).

**Put in:** Home pills (CSV/Parquet, Excel, HTML table, PDF publication, Paste clipboard, Append folder, direct convert), Save,
Burst PDF, Frozen, Tidy / Format, key in Model cards, Visuals types Column / Combo / Donut / Waterfall, the Bookmarks select and
its menu list, the bolt in the Quick Analytics drawer title, the type badge of grid columns, the warning mark in the PDF import's check lines and flagged cells.

**Not matched (told to the owner):**
- The menu and list helper is not the limit: the Dashboard menu lines are painted by the app, so they take the picture. Other lists that use egui's own menu widgets (ribbon menus) use Phosphor icons, but the prototype has no emoji in them, so nothing is missing there.
- Type badges: added to the Data grid column headings (prototype `badge`: 1.2 decimals, 123 whole numbers, calendar picture for Date/Datetime, T/F, else ABC). Time and Duration columns show a clock picture (owner choice; the prototype has no badge for them). Columns are wider by 34 px (`table_layout::TYPE_BADGE_WIDTH`).
- Sun / moon switch: the prototype's ☀ and ☾ are plain text symbols, not colour emojis (no emoji form is drawn there), so they stay Phosphor sun and moon.
- The pictures are Noto's, so they look like Android's, not Windows Segoe emoji.
- Emoji typed by the user in cell values are not drawn as pictures.
