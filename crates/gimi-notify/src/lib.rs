//! # gimi-notify
//!
//! Notification dispatch for the gimi-cicd pipeline engine.
//! Supports Slack incoming webhooks, generic webhook POST, and terminal output.

pub mod slack;
pub mod stdout;
pub mod webhook;

use serde::Serialize;

/// Notification payload sent to all channels.
#[derive(Debug, Clone, Serialize)]
pub struct Notification {
    pub pipeline: String,
    pub stage: String,
    pub status: String,
    pub message: String,
}

/// Unified error type for notification failures.
#[derive(Debug, thiserror::Error)]
pub enum NotifyError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("Notification failed: {0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, NotifyError>;
