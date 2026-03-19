use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{DeployStrategy, Environment, FailureAction, RunCondition, Trigger};

/// Top-level pipeline definition, deserialized directly from `gimi-pipeline.yaml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pipeline {
    /// Schema version (currently always `"1"`).
    pub version: String,

    /// Human-readable pipeline name.
    pub name: String,

    /// User-defined variables available via `${variable_name}`.
    #[serde(default)]
    pub variables: HashMap<String, String>,

    /// Secret references (never contain actual values in YAML).
    #[serde(default)]
    pub secrets: HashMap<String, SecretRef>,

    /// Named deployment environments with per-env variable overrides.
    #[serde(default)]
    pub environments: HashMap<String, Environment>,

    /// Trigger definitions (git, cron, webhook).
    #[serde(default)]
    pub triggers: Vec<Trigger>,

    /// Ordered list of pipeline stages.
    pub stages: Vec<Stage>,
}

/// A pipeline stage — a named group of sequential steps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stage {
    /// Unique stage name within the pipeline.
    pub name: String,

    /// Stages that must complete before this one starts.
    #[serde(default)]
    pub depends_on: Vec<String>,

    /// Run this stage in parallel with the named stage (syntactic sugar for shared deps).
    #[serde(default)]
    pub parallel_with: Option<String>,

    /// Target environment for this stage.
    #[serde(default)]
    pub environment: Option<String>,

    /// Deployment strategy (blue-green, canary, rolling).
    #[serde(default)]
    pub strategy: Option<DeployStrategy>,

    /// Steps to execute sequentially within this stage.
    #[serde(default)]
    pub steps: Vec<Step>,

    /// Whether this is a standard stage or an approval gate.
    #[serde(rename = "type", default)]
    pub stage_type: StageType,

    /// What to do when a step in this stage fails.
    #[serde(default)]
    pub on_failure: FailureAction,

    /// Condition for running this stage.
    #[serde(default)]
    pub run_on: RunCondition,

    /// Approval-specific configuration.
    #[serde(default)]
    pub approvers: Option<ApprovalConfig>,

    /// Maximum time to wait for this stage (approval timeout, etc.).
    #[serde(default)]
    pub timeout: Option<String>,
}

/// Discriminator for stage type.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StageType {
    #[default]
    Standard,
    Approval,
}

/// A single executable step within a stage.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// Execute a shell command.
    Shell {
        name: String,
        run: String,
        #[serde(default)]
        timeout: Option<String>,
        #[serde(default)]
        working_dir: Option<String>,
        #[serde(default)]
        env: HashMap<String, String>,
    },
    /// Build a Docker image.
    Docker {
        name: String,
        dockerfile: String,
        image: String,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        build_args: HashMap<String, String>,
    },
}

impl Step {
    /// Returns the step name regardless of variant.
    pub fn name(&self) -> &str {
        match self {
            Step::Shell { name, .. } | Step::Docker { name, .. } => name,
        }
    }
}

/// Where to read a secret value from at runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretRef {
    /// Source type: `"env"` or `"file"`.
    pub from: SecretSource,

    /// File path (required when `from` is `file`).
    #[serde(default)]
    pub path: Option<String>,
}

/// Source type for secret resolution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SecretSource {
    Env,
    File,
}

/// Configuration for approval gates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalConfig {
    /// Notification channels to alert when approval is needed.
    #[serde(default)]
    pub notify: Vec<NotifyChannel>,

    /// Message to display / send.
    #[serde(default)]
    pub message: Option<String>,
}

/// A notification channel for approval requests.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotifyChannel {
    /// Channel type (e.g., `"slack"`).
    pub channel: String,

    /// Webhook URL for the channel.
    #[serde(default)]
    pub webhook: Option<String>,

    /// Message to send.
    #[serde(default)]
    pub message: Option<String>,
}
