//! # gimi-engine
//!
//! Pipeline execution engine for gimi-cicd. Handles YAML parsing, validation,
//! DAG construction, variable interpolation, and stage/step orchestration.
//!
//! This is the core runtime — it takes a `Pipeline` model and executes it.

pub mod dag;
pub mod executors;
pub mod history;
pub mod orchestrator;
pub mod parser;
pub mod retry;
pub mod templates;
pub mod triggers;
pub mod validator;
pub mod variables;
