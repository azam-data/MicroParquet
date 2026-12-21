# G1: Paste button

- The Paste button (step log, SQL and Python editors) reads the clipboard with the `arboard` crate (3.x, `default-features = false`, text only). egui has no call to read the clipboard from a button. The crate was already in the build through eframe's window code, so Cargo.lock gains one dependency line and no new package. Owner approved the dependency.
- The text is inserted at the cursor (the same path as the snippets); with no cursor it goes at the end.
- Nothing readable on the clipboard, or Windows refuses: a plain message in the editor's message pane; the text is never changed.
- Same code in both editions.
