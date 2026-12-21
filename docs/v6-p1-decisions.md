# v6 P1: Python pack

What was built and why. The plan line: "Python pack: build script that puts the embeddable Python and the wheels in one zip, in CI. The app finds it, checks the version and says plainly when it is missing."

## Chosen
- **Pack folder**: `<data folder>/python` (`pivotry_data/python` in Pivotry, `portable_data/python` in MicroParquet), found with `paths::data_dir()`, so tests and headless runs can point it elsewhere.
- **Check reads files, starts nothing**: `python::check()` reads `pack.json` and looks for `python.exe`. It is called only when a Python feature opens (a test pins that the start-up files never call it). Version = the manifest's Python version must start with `3.12.`; other versions are refused with their number in the message.
- **`probe_version(exe)`** is the one place that starts `python.exe` (for P2's first run). A blocked or crashing Python gives one plain message naming IT; nothing else stops.
- **Manifest** `pack.json` (format 1): Python version, platform `win_amd64`, the 11 libraries of the plan with versions, plus every installed package. A pack missing a library is refused, naming it. The format number is separate from the project format (still 10, unchanged).
- **Build script** `tools/python_pack/build_pack.py`: standard library only. Downloads the official embeddable zip from python.org, turns on `site-packages` in `python312._pth`, downloads Windows 64-bit wheels with `pip download --only-binary` (no source builds), unpacks them into `Lib/site-packages` (a wheel is a zip; `.dist-info` stays so P4 can list packages), writes `pack.json`, zips as `Pivotry-Python-Pack-win64.zip` with one top folder `python/`. `--wheels <folder>` builds offline.
- **CI** `.github/workflows/python-pack.yml` (manual, and on changes to `tools/python_pack`): builds the pack on Windows, unpacks it and imports all 11 libraries with the pack's own `python.exe`, uploads the zip as an artifact. The app's own zip is unchanged and stays small.
- **Plotly** is not in the list (kaleido is 80 MB); it is for the packages dialog (P4).

## Not done / for the owner
- **SHA-256 of the embeddable zip is not pinned.** python.org was not reachable from the build session. The script prints the hash and accepts `--sha256`; after the first CI run, put the printed hash in the workflow so a changed download stops the build.
- **Library versions are ranges** (`requirements.txt`), the manifest records what was installed. Pin exact versions when the first release is cut.
- **Pack size** is only known after the first CI run (plan estimate: about 120 MB zipped). If too big, drop scikit-learn and statsmodels (lines in `requirements.txt` and `REQUIRED_LIBRARIES`).
- **SmartScreen / IT**: whether the office laptop lets the pack's `python.exe` run is the owner's check (manual list). Nothing in the app screens uses the pack yet (P2 adds the runner and the Python editor), so there is no screen to match to the prototype in P1.
- The pack is Windows only; on macOS and Linux `check()` says plainly that Python is not available.
