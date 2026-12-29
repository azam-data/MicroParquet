# The SQL, Python and step editors: more room, and a window of their own (29 Dec 2026)

The owner's point on build 52537278144: all three editors can pop out and dock back, and every side panel can be shown or hidden,
so that the text normally has the most room. None of this is in the v6 prototype; it is made from its own parts.
Code: `src/ui/v6/editor_window.rs`. Tests: `src/ui/v6_ed_tests.rs`. No change to the project file format.

## Panels
- Buttons at the right of the bar, one for each panel: Saved code (Pages in the step editor), ? Helper, Result, and Python help. A
  button is blue while its panel shows. In a narrow window they are icons, with the name on hover.
- All panels are closed the first time. What the user opens or closes is remembered for each editor, in the app's settings (not in
  the project), and is the same after a restart.
- The result opens by itself when there is something to read (a run, a check, a message). That is not remembered: the next time the
  editor opens as the user left it.
- "? Helper" and "Python help" moved from the middle of the bar to this group.
- Python help was a drawer that dimmed the script. It is now a panel beside it, so the script can be typed while reading.
- While the list is hidden, the bar says which saved code or page is open.

## Own window
- Pop out moves the editor to a normal window; Dock back, or the window's own close button, brings it back with its text. The place
  and size are remembered. The X in the bar closes the editor (its code is kept, as before). Escape does nothing in the window.
- The app window stays usable meanwhile. So:
  - SQL and Python run on their own table as it is at that moment. If that table was closed, nothing runs and the message says so.
    They never move to another table.
  - The step editor's text follows the project until the user types in it. If the project was changed in the app window after that,
    Apply changes refuses (it would undo that change) and offers to load the project as it is now.
  - A project can't be opened, closed or started while steps are not applied or a chart's script is not saved.
  - One editor at a time: opening another takes over the window, and what was typed is kept. Asking for the same one brings it to
    the front.
  - In Viewer mode the window is hidden, and comes back in Author mode.
- Ctrl+S in the window saves the project. Dialogs opened from the window (nickname, Python packages) show in it.
