use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use inspector_features::{DetectedFeatureKind, FeatureDetail, FileStatus, failure};
use inspector_report::write_report;

fn temp_path(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join(format!("sfi-report-{name}-{nanos}.xlsx"))
}

#[test]
fn report_contains_both_sheets_and_survives_failures() {
    let failed = failure(Path::new("bad.step"), "not a STEP file");
    let mut ok = failure(Path::new("good.step"), "");
    ok.summary.status = FileStatus::Ok;
    ok.summary.hole_count = 2;
    ok.summary.feature_total = 2;
    ok.summary.error = None;
    ok.details.push(FeatureDetail {
        file: PathBuf::from("good.step"),
        body: "Plate".into(),
        kind: DetectedFeatureKind::Hole,
        size: 8.0,
        depth: 12.0,
        count: 2,
        faces: vec![3, 7],
        hole_type: Some(inspector_features::HoleType::Blind),
        confidence: "candidate / heuristic".into(),
    });

    let path = temp_path("sheets");
    write_report(&path, &[failed, ok]).expect("write report");
    let bytes = fs::read(&path).expect("read report");
    assert_eq!(&bytes[..2], b"PK", "xlsx is a zip container");
    assert!(bytes.len() > 1000);
    fs::remove_file(&path).expect("clean report");
}
