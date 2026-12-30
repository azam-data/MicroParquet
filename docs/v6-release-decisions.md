# The first release (27 Dec 2026): Pivotry 0.2.0 and MicroParquet 1.15.0

| Choice | Why |
|---|---|
| `FIRST_RELEASE` stays 29; the release itself writes 30 (descending orders), with an upgrade from 29, so projects of the last test builds open | the release step of `docs/file-format.md`; from now on a format change needs an upgrade step |
| Projects, saved runs, report packs and Python scripts carry the app's own name and version | Pivotry wrote MicroParquet's version number (and name) in them |
| Tag `v1.15.0` publishes MicroParquet, tag `pivotry-v0.2.0` publishes Pivotry | two release pages, each with its own notes. Before, a `v*` tag also put Pivotry on MicroParquet's page |
| A `pivotry-v*` tag must match `APP_VERSION` in `src/edition.rs`; the macOS bundle of Pivotry shows that version | the check that `v*` tags already had |
| The Python pack is built by the tag and put on both pages, after the apps | the pack of an Actions run is deleted after 90 days |
| Our own notes replace GitHub's list of pull requests | the list would hide the warning about versions 1.6.0 to 1.14.0 |
| "Python is not installed" names the data folder | the zip already holds a folder `python`; unpacked as the old words said, the app did not find it |

The small-model work (PR 152) is not in this release.

## To publish, after the owner's yes
1. Merge the release pull request.
2. Tag that commit `v1.15.0` and `pivotry-v0.2.0`, and push both. Each tag runs all tests of both apps first, then builds Windows and macOS.
3. Check both release pages: the notes, two app zips and the Python pack.
