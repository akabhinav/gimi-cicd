//! # gimi-core
//!
//! Shared types, configuration, and error definitions for the gimi-cicd
//! pipeline engine. This crate contains zero business logic — only data
//! models that flow between `gimi-engine`, `gimi-cli`, and `gimi-notify`.

pub mod config;
pub mod context;
pub mod error;
pub mod models;

// Re-export commonly used types at crate root for convenience.
pub use config::GimiConfig;
pub use context::ExecutionContext;
pub use error::{GimiError, Result};
pub use models::*;
