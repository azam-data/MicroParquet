# v6 C3: release check

## What was checked
- Full `cargo test` for both editions runs on CI for the merged main (workflow Tests); result in the PR/thread report.
- Real files (kept out of GitHub, read from a local folder): `synthetic_2000_rows.csv`, `synthetic_file.xlsx` (4 sheets open), `branch_master*.csv`, `31Jul2026.pdf`, `25_october_2026.pdf`.
  Run: `R19_FILES=<folder> R16_JUL_PDF=<pdf> R21_OCT_PDF=<pdf> cargo test --test r19_release_audit --test r16_pdf_wizard --test r16c_recipe_editor --test r22_pdf_cells` (and again with `--no-default-features`). All pass in both editions.
- Totals against the file, worked out separately in Python: Total Balance 2,099,558,191.4326 and the balance-weighted Crirte 8.0017 equal the app's cards.

## Found
- The R19 audit test computed the weighted rate with blank rates kept in the balance total (7.90); the app leaves rows without a rate out of both sums (8.00, 26 rows have no rate). The app is right (same as MicroParquet's rule); the test reference was changed.
- `m0_links…` and the other real-click screen tests (`m1_filters…`, `w6_…`) failed once each on CI and passed on rerun. Cause: `pump` / `wait_in` in `render_tests_p9.rs` waited at most about 3 s for the worker; on a busy CI runner that is not always enough. Limit raised to 3000 rounds (a passing test still returns at once).

## Not done
- No screen was driven by hand (no display here). Screens are covered by the render tests on CI; the laptop checks are in `docs/v6-manual-checks.md` (C3).
- The release notes carry no pictures. The guide pictures for Sources and the step editor were drawn in the MicroParquet edition (name and Crore shown); Pivotry has no own copy.
- SmartScreen on the office laptop was not solved (no signing in place); Unblock-before-unzip is the plan in the checks list.
- Version numbers and tags: left to the owner (Cargo.toml says 1.14.0; notes propose Pivotry 0.2.0 and MicroParquet 1.15.0).

## Follow-up: the rare `m1_filters…` failure (cause found)
- Cause: the note a join leaves when it finds repeated lookup keys (`model::BROKEN_AT_JOIN`) was one list for the whole process. Another app in the same process (the screen tests run in parallel, links are all called t1 and t2) could take it and mark its own t1→t2 link Broken. A chart calculated in that moment kept the error, and its key did not change, so it was never calculated again: the test waited until its limit.
- Fix: each note carries the temp folder of the app whose join made it, and an app takes only its own (`take_broken_at_join(&temp_dir)`). One app, as users run it, behaves as before.
- Checked: the m1 tests pass in both test binaries; the race itself cannot be made to repeat on demand, so only the rule is tested (another app takes nothing).
