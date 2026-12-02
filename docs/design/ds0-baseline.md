# DS0.3 & DS0.6 Baseline — Speed & Spaciousness

Measured in headless egui (`src/ui/ds0_bench.rs`) on branch `feat/pivotry-shared-core` (debug build, 2-core cloud VM; numbers establish the deterministic before-baseline for DS3 and SP1–SP3).

## DS0.3 Speed Baseline (5 Scenarios)

| Scenario | Median Frame (ms) | p95 Frame (ms) | Egui Shapes | Tessellated Meshes | Stroked Rects |
| --- | ---: | ---: | ---: | ---: | ---: |
| 100k-row table | 11.21 | 16.81 | 275 | 100 | 20 |
| 12-tile dashboard (idle) | 13.34 | 15.15 | 279 | 46 | 39 |
| 12-tile dashboard (hover + resize) | 14.44 | 19.88 | 279 | 46 | 39 |
| 5,000-mark chart | 215.48 | 224.79 | 15109 | 17 | 8 |
| Large pivot (200×8) | 17.12 | 17.57 | 399 | 154 | 27 |

## DS0.6 Spaciousness Baseline (SP1–SP3)

- Fixed horizontal chrome heights: `TOP_BAR_H` = 44 pt, `TAB_STRIP_H` = 40 pt, `STATUS_BAR_H` = 32 pt → **total = 116 pt** (SP2 target: ≤ 84 pt in Compact).

| Window Size | Fixed Chrome (pt) | Canvas % (Right Panel Open) | Canvas % (Right Panel Collapsed) | Idle Stroked Rects |
| --- | ---: | ---: | ---: | ---: |
| Default baseline (1320×740) | 116 | 59.8% | 80.0% | 19 |
| Office laptop (1536×864) | 116 | 64.9% | 82.7% | 18 |
| Full HD (1920×1080) | 116 | 71.4% | 86.1% | 19 |
| Stress size (1280×720) | 116 | 58.7% | 79.4% | 18 |

- SP1 target: ≥ 60% canvas with right panel open, ≥ 75% with side panels collapsed.
- SP3 target: stroked-rect outline count down ≥ 40% vs this baseline.
