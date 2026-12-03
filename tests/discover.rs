use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use inspector_model::discover::{discover, is_step, is_stl, is_supported};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let path = std::env::temp_dir().join(format!("sfi-{name}-{nanos}"));
    fs::create_dir_all(&path).expect("create temp dir");
    path
}

#[test]
fn extension_helpers_are_case_insensitive() {
    assert!(is_step(Path::new("a.STEP")));
    assert!(is_step(Path::new("a.stp")));
    assert!(is_stl(Path::new("a.STL")));
    assert!(!is_step(Path::new("a.stl")));
    assert!(is_supported(Path::new("a.stp")));
    assert!(!is_supported(Path::new("a.png")));
}

#[test]
fn discovery_walks_a_tree_and_skips_unsupported_files() {
    let root = temp_dir("discover");
    let nested = root.join("nested");
    fs::create_dir_all(&nested).expect("create nested dir");
    for name in ["one.STEP", "two.stp", "three.stl"] {
        fs::write(root.join(name), b"").expect("write model file");
    }
    fs::write(nested.join("four.step"), b"").expect("write nested model");
    fs::write(root.join("notes.txt"), b"").expect("write ignored file");

    let files = discover(&root).expect("discover files");
    assert_eq!(files.len(), 4);
    assert!(files.iter().all(|p| is_supported(p)));
    assert_eq!(files, {
        let mut sorted = files.clone();
        sorted.sort();
        sorted
    });

    fs::remove_dir_all(root).expect("clean temp dir");
}

#[test]
fn discovery_rejects_unsupported_single_file() {
    let root = temp_dir("single");
    let path = root.join("notes.txt");
    fs::write(&path, b"").expect("write file");
    assert!(discover(&path).is_err());
    fs::remove_dir_all(root).expect("clean temp dir");
}

#[test]
fn discovery_reports_empty_directory() {
    let root = temp_dir("empty");
    assert!(discover(&root).is_err());
    fs::remove_dir_all(root).expect("clean temp dir");
}
