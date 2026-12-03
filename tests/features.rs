use std::path::Path;

use inspector_features::{Analysis, FileStatus, analyse, failure};

#[test]
fn empty_bodies_produce_a_warning_not_an_error() {
    let analysis = analyse(Path::new("empty.step"), &[]).expect("analyse empty bodies");
    assert_eq!(analysis.summary.status, FileStatus::Warning);
    assert_eq!(analysis.summary.warning_count, 1);
    assert_eq!(analysis.summary.feature_total, 0);
    assert!(analysis.groups.is_empty());
    assert!(analysis.details.is_empty());
}

#[test]
fn failure_keeps_the_path_and_message() {
    let analysis = failure(Path::new("broken.step"), "bad STEP");
    assert_eq!(analysis.summary.status, FileStatus::Failed);
    assert_eq!(analysis.summary.error.as_deref(), Some("bad STEP"));
    assert_eq!(analysis.summary.path, Path::new("broken.step"));
    assert_eq!(analysis.summary.feature_total, 0);
}

#[test]
fn analysis_is_serialisable_for_ui_state() {
    let analysis: Analysis = failure(Path::new("a.step"), "oops");
    let json = serde_json::to_string(&analysis).expect("serialize analysis");
    let back: Analysis = serde_json::from_str(&json).expect("deserialize analysis");
    assert_eq!(back.summary.status, FileStatus::Failed);
}
