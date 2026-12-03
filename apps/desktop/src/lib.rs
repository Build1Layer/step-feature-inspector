#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod analysis;
pub mod app;
pub mod discover;
pub mod error;
pub mod features;
pub mod report;
pub mod style;

pub use error::{Error, Result};
