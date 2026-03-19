use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A complete record of a single pipeline execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRecord {
    /// Unique identifier for this run.
    pub run_id: String,

    /// Name of the pipeline that was executed.
    pub pipeline_name: String,

    /// Overall execution status.
    pub status: ExecutionStatus,

    /// When execution started.
    pub started_at: DateTime<Utc>,

    /// When execution finished (None if still running).
    pub finished_at: Option<DateTime<Utc>>,

    /// Results for each stage.
    pub stages: Vec<StageResult>,

    /// What triggered this execution.
    pub trigger: Option<String>,

    /// Target environment (from `--env` flag).
    pub environment: Option<String>,
}

/// Result of a single stage execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageResult {
    /// Stage name.
    pub name: String,

    /// Stage execution status.
    pub status: ExecutionStatus,

    /// When this stage started.
    pub started_at: DateTime<Utc>,

    /// When this stage finished.
    pub finished_at: Option<DateTime<Utc>>,

    /// Results for each step within the stage.
    pub steps: Vec<StepResult>,
}

/// Result of a single step execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepResult {
    /// Step name.
    pub name: String,

    /// Step execution status.
    pub status: ExecutionStatus,

    /// Process exit code (None for non-shell steps).
    pub exit_code: Option<i32>,

    /// Captured standard output.
    pub stdout: String,

    /// Captured standard error.
    pub stderr: String,

    /// Execution duration in milliseconds.
    pub duration_ms: u64,
}

/// Status of a pipeline, stage, or step execution.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Pending,
    Running,
    Passed,
    Failed,
    Skipped,
    Cancelled,
}

impl std::fmt::Display for ExecutionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending => write!(f, "pending"),
            Self::Running => write!(f, "running"),
            Self::Passed => write!(f, "passed"),
            Self::Failed => write!(f, "failed"),
            Self::Skipped => write!(f, "skipped"),
            Self::Cancelled => write!(f, "cancelled"),
        }
    }
}
