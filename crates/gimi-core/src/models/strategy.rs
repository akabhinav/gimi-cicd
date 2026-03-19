use serde::{Deserialize, Serialize};

use super::Step;

/// Deployment strategy for a stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum DeployStrategy {
    /// Deploy to inactive slot, swap traffic on success.
    BlueGreen {
        #[serde(default)]
        swap_on_success: bool,
    },
    /// Gradually shift traffic in increments with validation between each.
    Canary {
        /// Traffic percentage increments (e.g., `[10, 25, 50, 100]`).
        increments: Vec<u8>,
        /// Time to wait between increments.
        interval: String,
        /// Validation step to run between increments.
        #[serde(default)]
        validation: Option<Step>,
        /// Whether to rollback automatically on validation failure.
        #[serde(default)]
        rollback_on_failure: bool,
    },
    /// Rolling update with controlled unavailability.
    Rolling {
        max_unavailable: u32,
    },
}

/// What to do when a step fails.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FailureAction {
    #[default]
    Abort,
    Retry {
        count: u32,
        delay: String,
    },
    Skip,
}

/// Condition for running a stage.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunCondition {
    #[default]
    OnSuccess,
    OnFailure,
    Always,
}
