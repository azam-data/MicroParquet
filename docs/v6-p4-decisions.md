# v6 P4: Python packages dialog

The plan line: "Python packages dialog: list, Add from files (offline wheels), Remove, plain errors that name missing wheels." The prototype has no such dialog, so it is built from the About dialog's own sizes.

## Chosen
- **Where**: Settings (gear) menu, "Python packages…". Python is looked for (files only, nothing started) when it is opened; a missing or broken pack shows the same plain message as the Python editor, and nothing else changes.
- **Engine** (`src/python/packages.rs`, inside `src/python/`): the pack has no pip, so a wheel is unpacked into `Lib/site-packages` exactly as `build_pack.py` does it (zip crate already in the project; no new dependency). `.data/purelib|platlib` goes to site-packages, other `.data` parts are skipped, unsafe paths are refused.
- **Which wheels fit**: the dialog says Python 3.12, Windows 64-bit. A file name for another Python, `win32` or Linux is refused naming what it is and what to download (`cp312 win_amd64`, `py3-none-any`, or `abi3` up to 3.12 are accepted).
- **Add from files / Add from folder**: files, or every `.whl` directly in a folder. All or none: wheels are checked first; a `Requires-Dist` that is neither installed nor among the picked wheels stops the install and each missing wheel is named with who needs it, with the `pip download` line to run on a PC with internet. Extras are ignored; markers are read for python_version, sys_platform, platform_system, os_name and implementation (a marker not understood counts as needed, so a missing wheel is never passed silently).
- **Remove**: only packages that were added (the pack's own `pack.json` `all_packages`/`libraries` are never removable or replaceable), and not while another installed package needs them (they are named). Files are deleted from the package's `RECORD`, then empty folders and the dist-info.
- Adding a name already added replaces it (old files removed first).

## Not matched with the prototype (tell the owner)
- No prototype dialog: the whole dialog, its wording and the Settings menu entry are new.
- The file and folder pickers are the system's (rfd).

## For later sessions
- Plotly is not in the pack; it can now be added here as wheels (plotly, kaleido and what they need). `pivotry.show` still takes matplotlib figures only.
- No "Packages" button in the Python editor yet; the Settings entry is the one way in.
