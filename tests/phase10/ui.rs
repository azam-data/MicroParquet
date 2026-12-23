//! UI revamp: a list of sent tabs is saved and read back (an empty list is written too: one file format, v6 F1).

use micro_parquet::project::Project;

#[test]
fn ui_a_project_without_sent_tabs_writes_an_empty_list() {
    let p = Project::default();
    let text = p.to_json().expect("json");
    assert!(text.contains("\"report_tabs\": []"), "{text}");
    assert!(text.contains("\"project_version\": 16"), "{text}");
}

#[test]
fn ui_sent_tabs_are_written_and_read_back_in_the_same_order() {
    let p = Project { report_tabs: vec!["t2".into(), "t5".into()], ..Project::default() };
    let text = p.to_json().expect("json");
    assert!(text.contains("report_tabs"), "{text}");
    let back: Project = serde_json::from_str(&text).expect("read back");
    assert_eq!(back.report_tabs, vec!["t2".to_string(), "t5".to_string()]);
    // saving what was read gives the same bytes
    assert_eq!(back.to_json().expect("again"), text);
}

#[test]
fn ui_the_settings_file_keeps_working_without_a_last_view() {
    let s: micro_parquet::settings::Settings = serde_json::from_str("{\"right_panel_width\": 400.0}").expect("settings");
    assert_eq!(s.last_view, None);
    let with = micro_parquet::settings::Settings { last_view: Some("Report".into()), ..s.clone() };
    let text = serde_json::to_string(&with).expect("json");
    let back: micro_parquet::settings::Settings = serde_json::from_str(&text).expect("back");
    assert_eq!(back.last_view.as_deref().and_then(micro_parquet::workspace::View::from_name), Some(micro_parquet::workspace::View::Report));
    assert!(!serde_json::to_string(&s).expect("json").contains("last_view"), "an unset view is not written");
}
