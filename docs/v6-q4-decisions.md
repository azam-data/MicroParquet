# v6 Q4: New Project, "Columns and types", Home (owner's test findings, 23 Dec)

The owner's requests here win over the prototype where they differ.

- **Project name box**: egui ignores `TextEdit::margin` beside `frame(NONE)` (since the egui upgrade), so the typed text sat at the top. The padding is now in the frame and the text is centred mid-height.
- **New Project**: asks about unsaved changes first (as before), then the file window names the new project and writes it at once. Cancel, the open project's own file, or a file that cannot be written leave everything as it was. A saved, unchanged project is not asked about (it is already on disk). In Viewer mode nothing can be saved, so no file is asked for.
- **Columns and types** (prototype has one options row and a "Keep" heading):
  - Separator, Title lines, Encoding and Re-read are on a second row.
  - Separator has "Other (type it)": one plain keyboard character, not the double quote. An empty or unusable one stops Lock, Convert and Save template with the reason. No format change: the separator was already one character in the file; an older build refuses a custom one with a message.
  - The Keep heading is a "Keep all" tick box.
  - The preview is centred (headings and values), in one text size.
- **Home** (differs from the prototype on purpose): "Bring data in" buttons and Auto-Explore are taller with 12.5 px text, the page is up to 1420 wide (was 1140) so the ten buttons stand on one row at 1920, and the whole block is centred up and down. A small window wraps the buttons and scrolls.
