# U6: the window opens maximised (decisions)

Scope: the owner's point 1 of 12 Dec 2026 (U3 / PR 62 did not fix it on the Windows 11 laptop at 125% scaling). Both editions.

## Cause (best reading; not reproducible on Linux)
- U3 asked for maximised twice, but both times before the window was visible: once in the window options and once from the
  creation closure. Windows ignores or undoes a maximise asked for on a hidden window, and eframe also sets the restore size
  (1320x740) at that moment. At 125% scaling the size is re-applied when the window lands on its screen.

## Fix
- `keep_maximised` (app.rs) runs every frame. While the window should be maximised it sends `Maximized(true)` every 10 frames
  until the window reports `maximized == true`, for at most 300 frames (about 5 s at 60 fps, longer when idle), so a manual
  restore within that time is not fought for long and never afterwards.
- No Win32 call and no new dependency: egui's viewport command ends in winit's `set_maximized`, which is `ShowWindow`
  with `SW_MAXIMIZE`, and it works once the window is shown.
- Remembered: `window_maximized` in settings.json (new field, `serde(default)`, so old files load). Written on exit from the
  last frame's state, ignoring frames while minimised. No record means maximised. Close it restored and it opens restored.

## Check
- Unit test for the setting; `cargo check` passes. Opening on Windows is for the owner to check in the Windows build.
