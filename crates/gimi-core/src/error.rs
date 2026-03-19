use std::path::PathBuf;

/// All error types for the gimi-cicd platform.
///
/// Every variant carries enough context to tell the user WHAT went wrong
/// and HOW to fix it. Library crates use this directly; the CLI crate
/// converts to `anyhow::Error` at the boundary.
#[derive(Debug, thiserror::Error)]
pub enum GimiError {
    // ── Configuration ──────────────────────────────────────────────
    #[error("Configuration file not found: {path}\nHint: Run `gimi init` to create a project, or check that you're in the right directory.")]
    ConfigNotFound { path: PathBuf },

    #[error("Failed to parse configuration file {path}: {source}\nHint: Ensure the file is valid TOML.")]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error("Invalid configuration value for '{key}': {reason}")]
    ConfigInvalid { key: String, reason: String },

    // ── Pipeline Parsing ───────────────────────────────────────────
    #[error("Failed to parse pipeline YAML: {source}\nHint: Validate your YAML syntax at https://yamllint.com or run `gimi validate`.")]
    PipelineParse { source: serde_yaml::Error },

    #[error("Pipeline file not found: {path}\nHint: Run `gimi init` to create a sample pipeline, or specify a file with `--file`.")]
    PipelineNotFound { path: PathBuf },

    // ── Validation ─────────────────────────────────────────────────
    #[error("Pipeline validation failed:\n{}", format_validation_errors(.errors))]
    ValidationFailed { errors: Vec<String> },

    // ── DAG ────────────────────────────────────────────────────────
    #[error("Circular dependency detected in pipeline stages.\nHint: Check `depends_on` and `parallel_with` fields for cycles. Run `gimi graph` to visualize.")]
    CyclicDependency,

    #[error("Stage '{stage}' depends on '{dependency}' which does not exist.\nHint: Check the `depends_on` field. Available stages: {available}")]
    MissingDependency {
        stage: String,
        dependency: String,
        available: String,
    },

    #[error("Stage '{name}' not found in pipeline.\nHint: Available stages: {available}")]
    StageNotFound { name: String, available: String },

    // ── Execution ──────────────────────────────────────────────────
    #[error("Step '{step}' in stage '{stage}' failed with exit code {exit_code}.\nHint: Check the command output above for details.")]
    StepFailed {
        stage: String,
        step: String,
        exit_code: i32,
    },

    #[error("Step '{step}' in stage '{stage}' timed out after {timeout}.\nHint: Increase the timeout value or optimize the command.")]
    StepTimeout {
        stage: String,
        step: String,
        timeout: String,
    },

    #[error("Command not found: '{command}'\nHint: Ensure '{command}' is installed and available in your PATH.")]
    CommandNotFound { command: String },

    #[error("Approval for stage '{stage}' was denied.")]
    ApprovalDenied { stage: String },

    #[error("Approval for stage '{stage}' timed out after {timeout}.")]
    ApprovalTimeout { stage: String, timeout: String },

    // ── Variables ──────────────────────────────────────────────────
    #[error("Undefined variable '{name}' in template.\nHint: Define it in the `variables` section of your pipeline, pass it with `--var {name}=value`, or set it as an environment variable.")]
    UndefinedVariable { name: String },

    #[error("Secret '{name}' could not be resolved: {reason}")]
    SecretResolutionFailed { name: String, reason: String },

    // ── Environment ────────────────────────────────────────────────
    #[error("Environment '{name}' not found in pipeline.\nHint: Available environments: {available}")]
    EnvironmentNotFound { name: String, available: String },

    #[error("Deployment to environment '{name}' is blocked by a freeze window.\nHint: The freeze window is active until {until}. Use --force to override (not recommended).")]
    FreezeWindowActive { name: String, until: String },

    // ── Docker ─────────────────────────────────────────────────────
    #[error("Docker daemon is not running or not accessible.\nHint: Start Docker Desktop or the Docker daemon, then retry.")]
    DockerNotAvailable,

    #[error("Docker build failed for image '{image}': {reason}")]
    DockerBuildFailed { image: String, reason: String },

    // ── History / Storage ──────────────────────────────────────────
    #[error("Database error: {source}")]
    Database { source: sqlx::Error },

    #[error("Execution run '{run_id}' not found.\nHint: Run `gimi logs` to see recent executions.")]
    RunNotFound { run_id: String },

    // ── Notification ───────────────────────────────────────────────
    #[error("Notification failed: {reason}")]
    NotificationFailed { reason: String },

    // ── I/O ────────────────────────────────────────────────────────
    #[error("I/O error: {source}")]
    Io {
        #[from]
        source: std::io::Error,
    },

    // ── Template ───────────────────────────────────────────────────
    #[error("Template '{name}' not found.\nHint: Available templates: {available}")]
    TemplateNotFound { name: String, available: String },

    #[error("Template rendering failed: {reason}")]
    TemplateRenderFailed { reason: String },
}

fn format_validation_errors(errors: &[String]) -> String {
    errors
        .iter()
        .enumerate()
        .map(|(i, e)| format!("  {}. {}", i + 1, e))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Type alias for Results using [`GimiError`].
pub type Result<T> = std::result::Result<T, GimiError>;
