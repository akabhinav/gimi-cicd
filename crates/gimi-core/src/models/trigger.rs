use serde::{Deserialize, Serialize};

/// A pipeline trigger definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Trigger {
    /// Trigger on git events (push, pull_request, tag).
    Git {
        events: Vec<GitEvent>,
        branches: Vec<String>,
        #[serde(default)]
        paths: Option<PathFilter>,
    },
    /// Trigger on a cron schedule.
    Cron {
        schedule: String,
        #[serde(default)]
        timezone: Option<String>,
    },
    /// Trigger via incoming webhook.
    Webhook {
        #[serde(default)]
        secret: Option<String>,
    },
}

/// Git events that can trigger a pipeline.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GitEvent {
    Push,
    PullRequest,
    Tag,
}

/// Path include/exclude filter for git triggers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathFilter {
    #[serde(default)]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}
