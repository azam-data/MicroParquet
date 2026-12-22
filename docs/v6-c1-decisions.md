# C1: remove old screens and unused code: decisions

## Removed
- The page toolbar row of the old shell: `render_panel_toolbar`, `panel_toolbar_items`, `plan_panel_toolbar`,
  `workspace::shell_panel_bar`, `theme::PANEL_TOOLBAR_H`. Since V1 no page had one (the function always returned
  nothing), and the tests that pinned "no toolbar row" went with it.
- 21 public helpers that nothing called, in the app or in any test (found by counting every use of every function
  name in `src`, `tests` and `tools`): `next_redo_label`, `beta_pairs`, `templates::list_folder`, `eval_lazy_str`,
  `frame_for_all`, `unmapped_frame`, `link_between`, `amounts_of`, `side_label`, `Panel6::to_legacy_view` /
  `from_legacy_view`, `column_keys`, `product_key`, `month_at`, `kind_of_command`, `open_model_dialog`,
  `would_change_stored_curve`, `band_tint`, `xlsx_argb`, `css_rgba`, `status_hex`, `is_grey`, `is_native`, and the two
  `#[allow(dead_code)]` placeholders `_design_is_used` and `_kpi_is_next`.
- The imports those left unused. Both editions build with 0 warnings.

## Kept, on purpose
- **Classic layout** (Settings, MicroParquet only: "Switch to Classic layout"): the old menu bar, rail and side panel.
  It is still reachable and `test_app` in most screen tests runs on it, so removing it means rewriting several hundred
  tests. Left for the owner to decide (see the report).
- Test-only report structs marked `cfg_attr(not(test), allow(dead_code))` (they are read by the screen tests).
