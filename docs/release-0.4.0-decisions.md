# Third release: Pivotry 0.4.0 and MicroParquet 1.17.0 (2 Jan 2027)

| Choice | Why |
|---|---|
| 0.4.0 and 1.17.0 | new features, so more than a correction; the owner can still change the numbers |
| No format step | the project format stays 32 and `FIRST_RELEASE` stays 29: nothing saved in a project changed since 0.3.0 / 1.16.0. Only the box of a project saved with its data has a format 2, when a web table is inside |
| The notes start with division by zero, SQL sums of blanks and small bin edges | these numbers change in old projects too, so a reader must see them first |
| "What's new in this version" names the Bangladesh Bank reports in MicroParquet only | Pivotry does not have them |
| Both README files say when the app goes online | they still said that it is fully offline and that nothing leaves the machine |
| The Python pack for testing stays that of Actions run 52883674098 | nothing in `tools/python_pack` changed since |

Not in this release (the owner, 2 Jan 2027): the web import line in the step editor.

## To publish, after the owner's yes
1. Merge the release pull request.
2. The owner makes the tags `v1.17.0` and `pivotry-v0.4.0` on that commit (Claude's sessions can't push tags). Each tag runs all tests, then builds Windows, macOS, the Python pack and the add-on.
3. Check both release pages: the notes, two app zips, the Python pack and the statistics add-on.
