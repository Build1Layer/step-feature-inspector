#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

//! File discovery and the lightweight document model used by the desktop viewer.

pub mod discover;
pub mod document;
pub mod error;

pub use discover::{DEFAULT_MAX_DEPTH, DEFAULT_MAX_FILES, discover, is_step, is_stl, is_supported};
pub use document::{Document, analyse_all, analyse_batch, load_batch};
pub use error::{Error, Result};
