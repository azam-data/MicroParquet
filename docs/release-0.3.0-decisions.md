# Second release: Pivotry 0.3.0 and MicroParquet 1.16.0 (1 Jan 2027)

| Choice | Why |
|---|---|
| 0.3.0 and 1.16.0 | new features and a new file format (32), so more than a correction; the owner can still change the numbers |
| No format step | `FIRST_RELEASE` stays 29. The upgrades 30 to 31 and 31 to 32 are in since PR 181 and 184 |
| The notes start with the closing balances of 0.2.0 / 1.15.0 | those versions could show a balance of the wrong date; a reader must see that first |
| "What's new in this version" on Home names this release's changes | it still described the first release |
| The Python pack is that of PR 180 (Actions run 52883674098) for testing | nothing in `tools/python_pack` changed since; the tag builds it again for the release pages |

## To publish, after the owner's yes
1. Merge the release pull request.
2. The owner makes the tags `v1.16.0` and `pivotry-v0.3.0` on that commit (Claude's sessions can't push tags). Each tag runs all tests, then builds Windows, macOS, the Python pack and the add-on.
3. Check both release pages: the notes, two app zips, the Python pack and the statistics add-on.
