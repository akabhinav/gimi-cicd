use std::collections::HashMap;

/// Runtime execution context carrying all resolved variables, secrets,
/// environment overrides, and built-in GIMI_* values.
///
/// Built once before pipeline execution begins, then passed immutably
/// to every executor. Individual stages/steps read from this context
/// for variable interpolation.
#[derive(Debug, Clone)]
pub struct ExecutionContext {
    /// User-defined pipeline variables.
    pub variables: HashMap<String, String>,

    /// Resolved secret values (populated at runtime, never serialized).
    pub secrets: HashMap<String, String>,

    /// Environment variables from the host process.
    pub env_vars: HashMap<String, String>,

    /// Built-in GIMI_* variables.
    pub builtins: HashMap<String, String>,

    /// Target environment name (from `--env` flag).
    pub target_env: Option<String>,

    /// Unique run identifier.
    pub run_id: String,

    /// Whether this is a dry-run execution.
    pub dry_run: bool,

    /// Working directory for command execution.
    pub working_dir: std::path::PathBuf,
}

impl ExecutionContext {
    /// Create a new execution context with the given run ID.
    pub fn new(run_id: String, working_dir: std::path::PathBuf) -> Self {
        Self {
            variables: HashMap::new(),
            secrets: HashMap::new(),
            env_vars: HashMap::new(),
            builtins: HashMap::new(),
            target_env: None,
            run_id,
            dry_run: false,
            working_dir,
        }
    }

    /// Look up a variable by name, searching in order:
    /// 1. Built-in GIMI_* variables
    /// 2. User-defined variables
    /// 3. Secrets
    /// 4. Environment variables
    pub fn resolve(&self, name: &str) -> Option<&str> {
        self.builtins
            .get(name)
            .or_else(|| self.variables.get(name))
            .or_else(|| self.secrets.get(name))
            .or_else(|| self.env_vars.get(name))
            .map(|s| s.as_str())
    }

    /// Populate built-in GIMI_* variables from the current git state and runtime.
    pub fn populate_builtins(&mut self, pipeline_name: &str) {
        // Git info — best-effort, empty string if not in a git repo
        let git_sha = run_git(&["rev-parse", "HEAD"]).unwrap_or_default();
        let git_sha_short = run_git(&["rev-parse", "--short", "HEAD"]).unwrap_or_default();
        let git_branch = run_git(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
        let git_tag = run_git(&["describe", "--tags", "--exact-match"]).unwrap_or_default();
        let git_author = run_git(&["log", "-1", "--format=%an"]).unwrap_or_default();
        let git_message = run_git(&["log", "-1", "--format=%s"]).unwrap_or_default();

        self.builtins
            .insert("GIMI_GIT_SHA".to_string(), git_sha);
        self.builtins
            .insert("GIMI_GIT_SHA_SHORT".to_string(), git_sha_short);
        self.builtins
            .insert("GIMI_GIT_BRANCH".to_string(), git_branch);
        self.builtins
            .insert("GIMI_GIT_TAG".to_string(), git_tag);
        self.builtins
            .insert("GIMI_GIT_AUTHOR".to_string(), git_author);
        self.builtins
            .insert("GIMI_GIT_MESSAGE".to_string(), git_message);
        self.builtins
            .insert("GIMI_PIPELINE_NAME".to_string(), pipeline_name.to_string());
        self.builtins
            .insert("GIMI_PIPELINE_STATUS".to_string(), "running".to_string());
        self.builtins
            .insert("GIMI_RUN_ID".to_string(), self.run_id.clone());
        self.builtins.insert(
            "GIMI_TARGET_ENV".to_string(),
            self.target_env.clone().unwrap_or_default(),
        );
        self.builtins.insert(
            "GIMI_TIMESTAMP".to_string(),
            chrono::Utc::now().to_rfc3339(),
        );
    }
}

/// Run a git command and return trimmed stdout, or None on failure.
fn run_git(args: &[&str]) -> Option<String> {
    std::process::Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
