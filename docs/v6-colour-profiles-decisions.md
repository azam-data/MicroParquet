# Hot pink and colour profiles of your own: decisions (29 Dec 2026)

The owner asked for a hot pink profile in both apps, and could not make one: "Edit colours" sets the colour of one name (a house
colour), not of the app. Both were under one heading in Settings ▸ House colours.

- **Two headings.** Settings ▸ House colours now has "Colour profile" (the whole app) first, then "House colours" (one name). "Colour theme" is called "Colour profile", the owner's word.
- **Hot pink.** Dark theme: #FF69B4. Light theme: #DB1A7A, the same hue but deeper, because words on #FF69B4 are too pale on white (2.6:1; 4.5:1 is needed).
- **Warnings.** Beside a pink main colour close to the warning red, errors are brick red (light) or orange red (dark). This applies to hot pink and to any pink profile; the others keep the usual red.
- **A profile of your own.** "+ New profile…": start from a copy of any profile, a name, five colours, a preview in light and dark, "Save and use". A colour is picked in the square or typed (#FF69B4, ff69b4 or #F6B). The app keeps its colours until it is saved.
- **What the five do.** Colour 1 is the main one: buttons, links and the first chart colour. 2 to 5 are the next chart colours; slots 6 to 8 are filled with the usual ones that don't look like them.
- **Readable, never refused.** Charts draw the colours as chosen (below 2:1 against the card a shade is used). Buttons and links use a deeper or lighter shade when words would be hard to read. Lines under the preview say so, and say which colours look alike.
- **One place for chart colours.** The first chart colour now comes from the profile's chart colours. Only imported Power BI themes change: their first data colour is used, as the preview always showed.
- **Fault fixed: the choice was forgotten.** The chosen colours were saved but never read, so the app always started in its usual colours. They are now applied at start. A profile that can't be found is said in the status line.
- **Files.** One file each in `themes` in the data folder, in the theme format that was already there. No project format change (30). An imported Power BI theme is kept there too, so it can be chosen again. A ready-made profile can't be changed, deleted or replaced.
- **Not in the prototype.** It has no profiles; the Settings dialog's own sizes and buttons are used. The square opens egui's own colour picker.
- Proofs by stub: `hot_pink_is_readable_and_its_warnings_stand_apart`, `profile_hot_pink_is_one_click_and_is_still_there_after_a_restart`.
