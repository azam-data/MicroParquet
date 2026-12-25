//! OB1 shared-core split tests: `.mpproj` lossless round-trip of banking steps in Pivotry,
//! edition metadata, and feature-filtered embedded guide notes.

use micro_parquet::assistant;
use micro_parquet::edition;
use micro_parquet::engine::apply_steps_to;
use micro_parquet::models::TransformStep;
use micro_parquet::project::{load_project, write_project};
use polars::prelude::*;

fn sample_mpproj_json() -> serde_json::Value {
    serde_json::json!({
        "project_version": 24,
        "app_version": "1.14.0",
        "model": serde_json::to_value(micro_parquet::model::Model::default()).expect("empty model"),
        "dashboard": null,
        "report_tabs": [],
        "extended_charts": [],
        "report_design": null,
        "viewer_only": false,
        "visual_only_tabs": [],
        "step_log": [],
        "saved_code": [],
        "slides": { "decks": [], "next_id": 0, "open": 0 },
        "saved_at": "2026-12-01 00:00:00",
        "active_tab": "t1",
        "tabs": [
            {
                "key": "t1",
                "title": "Loan Book",
                "recipe": {
                    "kind": "file",
                    "source": {
                        "file": {
                            "name": "loans.csv",
                            "path": "/tmp/loans.csv",
                            "rel_path": "loans.csv",
                            "size": 123,
                            "modified": 0,
                            "blake3": ""
                        },
                        "columns": ["Branch", "Bal", "Rate", "MatDate"]
                    },
                    "is_parquet": false,
                    "config": serde_json::to_value(micro_parquet::models::IngestionConfig::default()).expect("default config")
                },
                "steps": [
                    {
                        "RenameColumn": {
                            "old_name": "Bal",
                            "new_name": "Balance"
                        }
                    },
                    {
                        "FilterRows": {
                            "column": "Branch",
                            "operator": "NotEq",
                            "value": "CLOSED",
                            "keep_matching": true
                        }
                    },
                    {
                        "MaturityBucket": {
                            "mat_col": "MatDate",
                            "cutoff_date": "2026-10-31",
                            "bucket_def": {
                                "name": "BB ALM",
                                "rules": [
                                    {"max_days": 30, "label": "0-30D"},
                                    {"max_days": 90, "label": "31-90D"}
                                ],
                                "overflow_label": "Over 90D",
                                "overdue_label": "Overdue",
                                "null_sight_label": "Sight",
                                "null_long_label": "No Maturity"
                            },
                            "null_as_sight": true,
                            "new_col": "Tenor"
                        }
                    },
                    {
                        "RateShockSim": {
                            "bal_col": "Balance",
                            "rate_col": "Rate",
                            "mat_col": "MatDate",
                            "cutoff_date": "2026-10-31",
                            "shock_bps": 100.0,
                            "side_col": null,
                            "reprice_col": null,
                            "beta_file": null,
                            "product_col": null,
                            "floor_pct": null
                        }
                    },
                    {
                        "LoanClassificationProvision": {
                            "bal_col": "Balance",
                            "cl_status_col": "CL",
                            "segment_col": null,
                            "suspense_col": null,
                            "security_col": null,
                            "cutoff_date": "2026-10-31",
                            "collateral_type_col": null
                        }
                    },
                    {
                        "Skipped": {
                            "step": {
                                "FtpCurveMap": {
                                    "opndat_col": "OpnDate",
                                    "matdat_col": "MatDate",
                                    "bal_col": "Balance",
                                    "rate_col": "Rate",
                                    "curve": [
                                        {"tenor_days": 30, "ftp_rate": 7.5},
                                        {"tenor_days": 365, "ftp_rate": 9.0}
                                    ],
                                    "is_liability": false,
                                    "interpolation": "Linear",
                                    "curve_mode": "Inline",
                                    "currency": "BDT"
                                }
                            }
                        }
                    }
                ],
                "exec_steps": 6,
                "col_formats": {},
                "summary": {},
                "control_col": null,
                "chart": null,
                "kept": null
            }
        ]
    })
}

#[test]
fn ob1_mpproj_with_banking_steps_round_trips_unchanged() {
    let dir = std::env::temp_dir().join(format!(
        "mp_ob1_roundtrip_{}_{}",
        std::process::id(),
        if edition::HAS_BANKING { "banking" } else { "pivotry" }
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let in_path = dir.join("banking_book.mpproj");
    let out_path = dir.join("banking_book_resaved.mpproj");
    let orig_val = sample_mpproj_json();
    std::fs::write(&in_path, serde_json::to_string_pretty(&orig_val).expect("serialize"))
        .expect("write input mpproj");

    let loaded = load_project(&in_path).expect("project with banking steps must load in both editions");
    assert_eq!(loaded.tabs.len(), 1);
    let steps = &loaded.tabs[0].steps;
    assert_eq!(steps.len(), 6);

    // First two steps are core generic steps in both editions.
    assert!(!steps[0].is_unavailable(), "RenameColumn must be available");
    assert!(!steps[1].is_unavailable(), "FilterRows must be available");

    #[cfg(not(feature = "banking"))]
    {
        for idx in [2, 3, 4, 5] {
            assert!(
                steps[idx].is_unavailable(),
                "banking step at index {idx} must deserialize as Unavailable in Pivotry"
            );
        }
        assert!(matches!(&steps[2], TransformStep::Unavailable { kind, .. } if kind == "MaturityBucket"));
        assert!(matches!(&steps[3], TransformStep::Unavailable { kind, .. } if kind == "RateShockSim"));
        assert!(matches!(&steps[4], TransformStep::Unavailable { kind, .. } if kind == "LoanClassificationProvision"));
        assert!(matches!(
            &steps[5],
            TransformStep::Skipped { step } if matches!(step.as_ref(), TransformStep::Unavailable { kind, .. } if kind == "FtpCurveMap")
        ));

        // Applying the mixed pipeline in Pivotry runs generic steps and passes through unavailable steps cleanly.
        let df = df!(
            "Branch" => &["DHAKA", "CLOSED", "CTG"],
            "Bal" => &[100.0_f64, 50.0, 200.0],
            "Rate" => &[9.5_f64, 8.0, 10.0],
            "MatDate" => &["2027-01-01", "2027-02-01", "2027-03-01"]
        )
        .expect("sample df");
        let out_df = apply_steps_to(df.lazy(), steps)
            .expect("apply_steps_to must succeed with Unavailable steps")
            .collect()
            .expect("collect");
        assert_eq!(out_df.height(), 2, "FilterRows still ran and dropped CLOSED");
        assert!(out_df.column("Balance").is_ok(), "RenameColumn still ran");
    }

    #[cfg(feature = "banking")]
    {
        for idx in [2, 3, 4, 5] {
            assert!(
                !steps[idx].is_unavailable(),
                "banking step at index {idx} must deserialize as typed variant in MicroParquet"
            );
        }
        let _ = apply_steps_to;
        let _ = df!("x" => &[1_i32]);
        let _ = TransformStep::Unavailable { kind: String::new(), raw: serde_json::Value::Null };
    }

    // Save back out and verify every banking step's JSON is preserved verbatim.
    write_project(&out_path, &loaded).expect("write project back out");
    let resaved_text = std::fs::read_to_string(&out_path).expect("read resaved");
    let resaved_val: serde_json::Value = serde_json::from_str(&resaved_text).expect("parse resaved");

    let orig_steps = orig_val["tabs"][0]["steps"].as_array().expect("orig steps");
    let resaved_steps = resaved_val["tabs"][0]["steps"].as_array().expect("resaved steps");
    assert_eq!(resaved_steps.len(), orig_steps.len(), "step count must be preserved");

    for idx in [2, 3, 4, 5] {
        assert_eq!(
            resaved_steps[idx], orig_steps[idx],
            "banking step at index {idx} must round-trip verbatim without losing any field"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ob1_edition_and_guide_filtering() {
    assert_eq!(edition::HAS_BANKING, cfg!(feature = "banking"));
    assert!(edition::is_project_extension("mpproj"));
    assert!(edition::is_project_extension(".MPPROJ"));

    let guide = assistant::embedded();
    assert!(!guide.note_sections("pivot.md").is_empty(), "general guide note pivot.md must be embedded");
    assert!(!guide.note_sections("dashboards.md").is_empty(), "general guide note dashboards.md must be embedded");

    #[cfg(not(feature = "banking"))]
    {
        assert_eq!(edition::APP_NAME, "Pivotry");
        assert_eq!(edition::PROJECT_EXT, "pvproj");
        assert!(edition::is_project_extension("pvproj"));
        for banking_note in ["gap-ladder.md", "ifrs9-ecl.md", "mudaraba-profit-distribution.md", "cl1-summary.md"] {
            assert!(
                guide.note_sections(banking_note).is_empty(),
                "banking guide note {banking_note} must NOT be embedded in Pivotry"
            );
        }
    }

    #[cfg(feature = "banking")]
    {
        assert_eq!(edition::APP_NAME, "MicroParquet");
        assert_eq!(edition::PROJECT_EXT, "mpproj");
        for banking_note in ["gap-ladder.md", "ifrs9-ecl.md", "mudaraba-profit-distribution.md", "cl1-summary.md"] {
            assert!(
                !guide.note_sections(banking_note).is_empty(),
                "banking guide note {banking_note} must be embedded in MicroParquet"
            );
        }
    }
}
