# DS3 Speed & Smoothness — Before vs After

Measured in headless egui (`src/ui/ds0_bench.rs`) on branch `feat/pivotry-shared-core` (debug build, 2-core cloud VM — same environment and scenarios as [`docs/design/ds0-baseline.md`](ds0-baseline.md)). Release builds additionally compile `epaint`, `egui`, and `emath` at `opt-level = 3` (DS3.3) and should be re-measured on the target 8 GB Windows 11 laptop.

| Scenario | DS0 Median (ms) | DS3 Median (ms) | Speedup | DS0 p95 (ms) | DS3 p95 (ms) | DS0 Shapes | DS3 Shapes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100k-row table | 11.21 | 9.52 | 1.18× | 16.81 | 10.68 | 275 | 275 |
| 12-tile dashboard (idle) | 13.34 | 5.89 | 2.26× | 15.15 | 6.62 | 279 | 276 |
| 12-tile dashboard (hover + resize) | 14.44 | 6.03 | 2.39× | 19.88 | 7.18 | 279 | 276 |
| 5,000-mark chart | 215.48 | 4.99 | **43.18×** | 224.79 | 5.18 | 15,109 | **131** |
| Large pivot (200×8) | 17.12 | 17.57 | 0.97× | 17.57 | 19.98 | 399 | 399 |

## Deterministic Verification (`src/ui/ds3_tests.rs`)

- **0 idle chart layouts**: `ds3_idle_12_tile_dashboard_has_zero_layout_calls_and_zero_idle_repaints` confirms 0 `layout_chart` calls across 5 steady-state idle frames, `dashboard_tick` skipped every frame via zero-allocation fingerprinting, and `ctx.has_requested_repaint() == false` (0% idle CPU).
- **Complete cache invalidation**: `ds3_chart_layout_cache_misses_on_each_input_change` verifies a cache hit on identical frames and a miss on each changed input (data, `LayoutOpts`, size, dark mode, active theme).
- **Dense chart down-sampling & batching**: `ds3_dense_5000_point_line_chart_downsamples_and_batches_shapes` confirms a 5,000-point line chart renders in < 200 egui shapes (131 in bench, down 115× from 15,109) while retaining all 5,000 full-resolution crosshairs for tooltips.
- **Reduce motion & skeleton tiles**: `ds3_reduce_motion_and_skeleton_tile_behaviour` confirms `reduce_motion` snaps progress immediately to `1.0` and paints static skeleton tiles without scheduling repaints.
