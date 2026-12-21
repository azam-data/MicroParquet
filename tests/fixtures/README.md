# Old-macro fixtures

v6 E2: macros are now recipe files. Each JSON macro below was converted once to a `.pivlog` recipe (the step
language), checked to read back to exactly the same saved steps; the history below is of the JSON originals.

Made by the code of the Phase 1 merge commit `c6e780d` (PR #2) and the Phase 2 merge commit
`4278ef5` (PR #4), each checked out in a temporary git worktree, with a throw-away test that
built a `MacroRecipe` holding one step of every type that version had (15 types), saved it
with that version's `save_macro_to_file`, replayed it on the synthetic loan book
(`fixture_frame` in `tests/phase3/fixes.rs`) and wrote the result as CSV:

- `phase1_every_step.pivlog`, `phase1_every_step.expected.csv`
- `phase2_every_step.pivlog`, `phase2_every_step.expected.csv`

`fix13_genuine_old_macros_load_and_replay_to_the_results_their_code_gave` loads each file with
today's code and checks that it replays to the same CSV. Do not edit these files by hand.

## Phase 4 fixtures

Made the same way from the code of `main` at `c01b78b` (the end of Phase 3), in a temporary worktree
that shared this repository's build cache, with a throw-away test that saved a `MacroRecipe`
with that code's `save_macro_to_file` and wrote the result of replaying it on the same synthetic
loan book:

- `phase4_pivot_main.*`: a filter and a `GroupByPivot` step (Sum, Count, Mean, WeightedAvg, PctOfTotal), before the pivot builder (V1).
- `phase4_rate_shock_main.*`: a `RateShockSim` step without a side column, before V5.
- `phase4_rate_shock_side_main.*`: a `RateShockSim` step with a side column and a −200 bp shock, before V5.

`v1_an_old_group_by_pivot_macro_replays_to_what_main_gave` and the V5 tests replay them.
Do not edit these files by hand.

## Phase 6 fixture

`phase6_sort_pivot_unset.pivlog` holds a Sort step and a Pivot table step in the form `main`
(9aadb59, Phase 5) saved them, without the Phase 6 `order` and `field_orders` fields. Those fields did
not exist then, so the file was written by hand in that form (not by a worktree of the old code);
`phase6_sort_pivot_unset.expected.csv` is the Phase 3 and 4 result worked out from the data: the rows
in natural branch order with each branch's balance (CTG 173,000,000, DHK 375,000,000, SYL 0, XXX 1) and
the grand total.

## Phase 7 baseline (Phase 8 goal 3)

`phase7_replay/` was made by the code of `main` at `f3e6f91` (the end of Phase 7), in a temporary worktree that
shared this repository's build cache, with a throw-away test that used `tests/phase8/p7_baseline.rs` (Phase 7 APIs
only): three macros saved with `save_macro_to_file`, a pack saved with `save_pack`, a chart saved with `save_chart`,
and `phase7_replay.hashes.json`, the blake3 of what that code gave for them and for the seven older macro fixtures
above. `w0_the_phase7_samples_replay_to_the_hashes_the_phase7_code_gave` replays them. Do not edit these files by hand.

## Phase 8 baseline (Phase 9 goal 3)

`phase8_replay/` was made by the code of the tag `v1.8.0` (the end of Phase 8), in a temporary git worktree that shared
this repository's build cache, with a throw-away integration test that called `generate` of `tests/phase9/p8_baseline.rs`
(Phase 8 APIs only): three macros saved with `save_macro_to_file` (Split date, a filter by a date part with ≥, an unnumbered
rate band), a pack with a pivot by a date field and a chart (`save_pack`), two saved charts (`save_chart`; "Deposits drill"
has drill levels, its own filter, a colour pick, segment labels and the data table), a project of 7 tabs (`write_project`:
a file, a file with steps, the branch file, a join, a pivot tab, a gap ladder run and a chart tab at drill level 2), the two
data files (`data/`) and `phase8_replay.hashes.json`, the blake3 of what that code gave: the rows of the macros, of the
pack's sheets and of the 7 tabs, the numbers and layout of the charts in both themes, and the project's text after
save → open → save (without `saved_at`, `app_version` and the files' modified times, and with the folder written as
`<ROOT>`). `b0_the_phase8_samples_replay_to_the_hashes_the_phase8_code_gave` replays them on a copy. The `.mpproj` holds the
absolute path of the machine that made it next to the path relative to its folder; the test reads the copies of the data
files through relinks, so it does not depend on where the repository is. Do not edit these files by hand.

## Phase 9 baseline (Phase 10 goal 3)

`phase9_replay/` was made by the code of the Phase 9 merge commit `a3271e6` of `main` (version 1.9.0, no tag), with the dashboard
files of Phase 10 stashed away, by the ignored test `d0_write_the_phase9_replay_fixture` of `tests/phase10/d0.rs`, which calls
`generate` of `tests/phase10/p9_baseline.rs` (Phase 9 APIs only): a project of 9 tabs (the five tabs of the worked example, the Calendar,
a model pivot with measures, a Nested pivot and a chart tab) with the model of the worked example, a saved chart, a pack with a pivot
and a chart, and `phase9_replay.hashes.json`, the blake3 of what that code gave: the rows of every tab as the headless export writes
them, the Nested view, the numbers and layout of the charts in both themes, the pack's sheets and the project's text after
save → open → save. `d0_the_phase9_samples_replay_to_the_hashes_the_phase9_code_gave` replays them on a copy. Do not edit these files by hand.
