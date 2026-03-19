use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::error::{GimiError, Result};

/// Project-level configuration stored in `.gimi/config.toml`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GimiConfig {
    /// Default target environment (used when `--env` is not specified).
    #[serde(default)]
    pub default_env: Option<String>,

    /// Log level: trace, debug, info, warn, error.
    #[serde(default = "default_log_level")]
    pub log_level: String,

    /// Default pipeline file name.
    #[serde(default = "default_pipeline_file")]
    pub pipeline_file: String,
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_pipeline_file() -> String {
    "gimi-pipeline.yaml".to_string()
}

impl GimiConfig {
    /// Load configuration from `.gimi/config.toml` in the given directory.
    /// Returns default config if the file doesn't exist.
    pub fn load(project_dir: &Path) -> Result<Self> {
        let config_path = project_dir.join(".gimi").join("config.toml");
        if !config_path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&config_path)?;
        toml::from_str(&content).map_err(|e| GimiError::ConfigParse {
            path: config_path,
            source: e,
        })
    }

    /// Save configuration to `.gimi/config.toml` in the given directory.
    pub fn save(&self, project_dir: &Path) -> Result<()> {
        let gimi_dir = project_dir.join(".gimi");
        std::fs::create_dir_all(&gimi_dir)?;
        let config_path = gimi_dir.join("config.toml");
        let content =
            toml::to_string_pretty(self).map_err(|e| GimiError::ConfigInvalid {
                key: "config".to_string(),
                reason: e.to_string(),
            })?;
        std::fs::write(&config_path, content)?;
        Ok(())
    }

    /// Get the path to the history database.
    pub fn history_db_path() -> PathBuf {
        if let Some(dirs) = directories::ProjectDirs::from("dev", "gimi", "gimi") {
            let data_dir = dirs.data_local_dir();
            std::fs::create_dir_all(data_dir).ok();
            data_dir.join("history.db")
        } else {
            // Fallback to current directory
            PathBuf::from(".gimi").join("history.db")
        }
    }

    /// Set a configuration value by key.
    pub fn set(&mut self, key: &str, value: &str) -> Result<()> {
        match key {
            "default_env" => self.default_env = Some(value.to_string()),
            "log_level" => {
                match value {
                    "trace" | "debug" | "info" | "warn" | "error" => {
                        self.log_level = value.to_string();
                    }
                    _ => {
                        return Err(GimiError::ConfigInvalid {
                            key: key.to_string(),
                            reason: format!(
                                "Invalid log level '{}'. Valid: trace, debug, info, warn, error",
                                value
                            ),
                        });
                    }
                }
            }
            "pipeline_file" => self.pipeline_file = value.to_string(),
            _ => {
                return Err(GimiError::ConfigInvalid {
                    key: key.to_string(),
                    reason: format!(
                        "Unknown config key '{}'. Valid keys: default_env, log_level, pipeline_file",
                        key
                    ),
                });
            }
        }
        Ok(())
    }

    /// Get a configuration value by key.
    pub fn get(&self, key: &str) -> Result<String> {
        match key {
            "default_env" => Ok(self
                .default_env
                .clone()
                .unwrap_or_else(|| "(not set)".to_string())),
            "log_level" => Ok(self.log_level.clone()),
            "pipeline_file" => Ok(self.pipeline_file.clone()),
            _ => Err(GimiError::ConfigInvalid {
                key: key.to_string(),
                reason: format!(
                    "Unknown config key '{}'. Valid keys: default_env, log_level, pipeline_file",
                    key
                ),
            }),
        }
    }
}
