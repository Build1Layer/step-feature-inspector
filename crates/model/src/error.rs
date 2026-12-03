use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("model load error: {0}")]
    Brep(#[from] inspector_brep::Error),
    #[error("feature analysis error: {0}")]
    Analysis(#[from] inspector_features::Error),
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("no STEP or STL file found in {0}")]
    NoModelFiles(PathBuf),
}

pub type Result<T> = std::result::Result<T, Error>;
