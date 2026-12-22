# v6 G5: full-colour emojis

**Chosen:** Noto Emoji (Google, Apache 2.0) as 64 px pictures in `assets/emoji/`, compiled in. 18 emojis: every one the prototype
uses in its buttons and labels (globe, doughnut, floppy disk, page, calendar, two charts, clipboard, tabs, key, bookmark, printer,
card dividers, ladder, sparkles, bolt, snowflake, warning).

**Why pictures, not a font:** egui 0.29 draws text from outline fonts only; a colour emoji font (COLR/CBDT) shows blank or one
colour. So `src/ui/emoji.rs` draws the pictures at the text size. Offline, no new dependency (the `image` crate was already there).
A label that starts with the emoji character is drawn as picture + words (`model::button`, top bar buttons and switches,
select boxes, Home pills).

**Put in:** Home pills (CSV/Parquet, Excel, HTML table, PDF publication, Paste clipboard, Append folder, direct convert), Save,
Burst PDF, Frozen, Tidy / Format, key in Model cards, Visuals types Column / Combo / Donut / Waterfall, the Bookmarks select.

**Not matched (told to the owner):**
- Pop-up menu lines and list rows still use Phosphor icons (the Bookmarks menu list, Auto-Explore sparkle, Quick Analytics bolt in menus, ribbon buttons); egui menus take text only.
- Date type badge (calendar), warning marks in text ("Unique ✓ / Duplicates ⚠") and the sun/moon switch stay as they were.
- The pictures are Noto's, so they look like Android's, not the owner's Windows Segoe emoji the prototype shows on Windows.
- Emoji typed by the user in cell values are not drawn as pictures.
