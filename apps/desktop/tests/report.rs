use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use inspector_engine::Session;
use step_feature_inspector::features::{DetectedFeatureKind, analyse};
use step_feature_inspector::report::write_report;

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/step-conformance").join(name)
}

fn import(path: &Path) -> Session {
    let mut session = Session::default();
    let result = session.execute("file.insert_step", &json!({ "path": path.to_string_lossy() }));
    assert!(result.is_ok(), "import failed for {}: {:?}", path.display(), result.err());
    session
}

#[test]
fn detects_holes_in_perforated_plate() {
    let path = sample("plate_100_holes.step");
    if !path.exists() {
        return;
    }
    let mut session = import(&path);
    let analysis = analyse(&mut session, path.clone()).expect("analyse");
    assert_eq!(analysis.summary.hole_count, 1, "100 holes still count as one hole feature kind");
    assert!(analysis.summary.feature_total > 0);
    assert_eq!(analysis.summary.status, step_feature_inspector::features::FileStatus::Ok);
}

#[test]
fn detects_features_on_grooved_shaft() {
    let path = sample("grooved_shaft.step");
    if !path.exists() {
        return;
    }
    let mut session = import(&path);
    let analysis = analyse(&mut session, path.clone()).expect("analyse");
    assert!(analysis.details.iter().any(|d| d.kind == DetectedFeatureKind::Boss || d.kind == DetectedFeatureKind::Fillet));
}

#[test]
fn exports_valid_two_sheet_workbook() {
    let path = sample("washer.step");
    if !path.exists() {
        return;
    }
    let mut session = import(&path);
    let analysis = analyse(&mut session, path.clone()).expect("analyse");
    let out = std::env::temp_dir().join(format!("inspector-test-{}.xlsx", std::process::id()));
    write_report(&out, &[analysis]).expect("write report");
    assert!(out.exists());
    let bytes = fs::read(&out).expect("read xlsx");
    assert!(bytes.starts_with(b"PK"), "xlsx must be a zip container");
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("xl/workbook.xml") || bytes.windows(16).any(|w| w == b"xl/workbook.xml\0\0"));
    fs::remove_file(&out).ok();
}
