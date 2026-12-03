use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("engine error: {0}")]
    Engine(String),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("spreadsheet error: {0}")]
    Spreadsheet(String),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("no STEP or STL file found in {0}")]
    NoModelFiles(PathBuf),
}

pub type Result<T> = std::result::Result<T, Error>;
