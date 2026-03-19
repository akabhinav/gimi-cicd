use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A deployment environment with variable overrides and access controls.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Environment {
    /// Environment-specific variable overrides.
    #[serde(default)]
    pub variables: HashMap<String, String>,

    /// Whether deploying to this environment requires manual approval.
    #[serde(default)]
    pub requires_approval: bool,

    /// Time windows during which deployments are blocked.
    #[serde(default)]
    pub freeze_windows: Vec<FreezeWindow>,
}

/// A time window during which deployments are frozen.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreezeWindow {
    /// Cron expression for recurring freeze (e.g., weekends).
    #[serde(default)]
    pub cron: Option<String>,

    /// Start date for a fixed freeze window (ISO 8601).
    #[serde(default)]
    pub start: Option<String>,

    /// End date for a fixed freeze window (ISO 8601).
    #[serde(default)]
    pub end: Option<String>,
}
