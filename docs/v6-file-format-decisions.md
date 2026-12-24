# Older projects keep opening: decisions

- **One upgrade path.** Each format since the first release has one `Upgrade` that works on the JSON before the structs read it. The
  structs only know the newest shape. Rejected: `#[serde(default)]` and aliases, which can fill in a wrong value without a word.
- **The build checks it**, not only a test: `CURRENT` can't be raised past `FIRST_RELEASE` without its upgrade.
- **`FIRST_RELEASE` is `None` today**, so today's behaviour is unchanged: only format 21 opens. The release sets it; a tag is refused
  until then.
- **Sample files** hold every step, chart form, card, report block, measure and tool run, in both editions. The test compares every value, so
  a renamed or dropped field fails even when the format number was not raised. Not covered: a changed meaning of a value that keeps its
  name; `small.mpproj` checks real totals and a weighted rate for the common case.
- **Blueprints, saved charts, runs and packs** now carry the project's format number and use the same upgrades. They were read with defaults, so
  a file from a newer version could lose a setting in silence; now it is refused. A chart, run or pack saved before this still opens.
- A **blueprint** from an earlier test build is refused (its number was 2 of its own).
- **A copy of the old project** is kept at the first save after an update, because colleagues with the older app can't open the new one.

## Stub proofs
- `FIRST_RELEASE` 21 and `CURRENT` 22 with no upgrade: the build stops with "CURRENT was raised without an upgrade step".
- A rehearsal of a release and the change after it (a project field renamed in format 22, one upgrade): all format 21 samples opened with
  every value and the same numbers.
- A chart field renamed with the format left alone: `a_saved_project_and_its_recipe_open_with_nothing_lost` fails and names the field.
