use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid model file {path}: {message}")]
    Invalid { path: PathBuf, message: String },
    #[error("B-rep kernel error: {0}")]
    Kernel(String),
}

pub type Result<T> = std::result::Result<T, Error>;
