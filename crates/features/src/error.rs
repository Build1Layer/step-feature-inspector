#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("B-rep kernel error: {0}")]
    Kernel(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
