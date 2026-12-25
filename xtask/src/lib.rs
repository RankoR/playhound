#![forbid(unsafe_code)]
//! Maintenance helpers that are intentionally excluded from the published crate.

pub mod live;
mod sanitize;

pub use sanitize::{FixtureKind, sanitize};
