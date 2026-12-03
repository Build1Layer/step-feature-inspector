use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

pub const DEFAULT_MAX_DEPTH: usize = 8;
pub const DEFAULT_MAX_FILES: usize = 2000;

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn is_step(path: &Path) -> bool {
    has_extension(path, &["step", "stp"])
}

pub fn is_stl(path: &Path) -> bool {
    has_extension(path, &["stl"])
}

pub fn is_supported(path: &Path) -> bool {
    is_step(path) || is_stl(path)
}

fn walk(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>, seen: &mut HashSet<PathBuf>) -> Result<()> {
    if depth > max_depth || out.len() >= DEFAULT_MAX_FILES {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(Error::Io)?;
    for entry in entries {
        let entry = entry.map_err(Error::Io)?;
        let path = entry.path();
        if path.is_dir() {
            walk(&path, depth + 1, max_depth, out, seen)?;
        } else if is_supported(&path) {
            let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.insert(canonical) && out.len() < DEFAULT_MAX_FILES {
                out.push(path);
            }
        }
        if out.len() >= DEFAULT_MAX_FILES {
            break;
        }
    }
    Ok(())
}

/// Discover supported files from a single path or a directory tree, bounded in depth and count.
pub fn discover(input: &Path) -> Result<Vec<PathBuf>> {
    if input.is_file() {
        if is_supported(input) {
            return Ok(vec![input.to_path_buf()]);
        }
        return Err(Error::Invalid(format!("不支持的文件类型：{}（仅支持 STEP / STL）", input.display())));
    }
    if !input.is_dir() {
        return Err(Error::Invalid(format!("path is neither a file nor a directory: {}", input.display())));
    }
    let mut files = Vec::new();
    let mut seen = HashSet::new();
    walk(input, 0, DEFAULT_MAX_DEPTH, &mut files, &mut seen)?;
    files.sort();
    if files.is_empty() {
        return Err(Error::NoModelFiles(input.to_path_buf()));
    }
    Ok(files)
}
