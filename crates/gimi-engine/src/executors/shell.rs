use gimi_core::{ExecutionContext, ExecutionStatus, GimiError, Result, StepResult};
use std::collections::HashMap;
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::variables::interpolate;

/// Execute a shell command step.
///
/// Spawns the command via the platform shell (`sh -c` on Unix, `cmd /C` on Windows),
/// streams stdout/stderr line-by-line to tracing, captures full output, and enforces
/// an optional timeout.
pub async fn execute_shell(
    name: &str,
    run: &str,
    timeout: Option<&str>,
    working_dir: Option<&str>,
    env: &HashMap<String, String>,
    ctx: &ExecutionContext,
    stage_name: &str,
) -> Result<StepResult> {
    let interpolated_cmd = interpolate(run, ctx);
    let resolved_dir = working_dir
        .map(|d| interpolate(d, ctx))
        .unwrap_or_else(|| ctx.working_dir.to_string_lossy().to_string());

    // Interpolate env vars
    let resolved_env: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| (k.clone(), interpolate(v, ctx)))
        .collect();

    let start = Instant::now();

    // Build command — platform-aware
    let mut cmd = if cfg!(target_os = "windows") {
        let mut c = Command::new("cmd");
        c.args(["/C", &interpolated_cmd]);
        c
    } else {
        let mut c = Command::new("sh");
        c.args(["-c", &interpolated_cmd]);
        c
    };

    cmd.current_dir(&resolved_dir)
        .envs(&resolved_env)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    // Merge context variables into the process environment
    for (k, v) in &ctx.variables {
        cmd.env(k, v);
    }
    for (k, v) in &ctx.builtins {
        cmd.env(k, v);
    }
    // Secrets are injected as env vars too
    for (k, v) in &ctx.secrets {
        cmd.env(k, v);
    }

    let timeout_duration = parse_timeout(timeout);

    let execution = async {
        let mut child = cmd.spawn().map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                GimiError::CommandNotFound {
                    command: interpolated_cmd.clone(),
                }
            } else {
                GimiError::Io { source: e }
            }
        })?;

        let stdout_handle = child.stdout.take();
        let stderr_handle = child.stderr.take();

        let mut stdout_lines = Vec::new();
        let mut stderr_lines = Vec::new();

        // Stream stdout
        let stdout_task = tokio::spawn(async move {
            let mut lines = Vec::new();
            if let Some(stdout) = stdout_handle {
                let reader = BufReader::new(stdout);
                let mut line_reader = reader.lines();
                while let Ok(Some(line)) = line_reader.next_line().await {
                    tracing::info!(target: "step_output", "{}", line);
                    lines.push(line);
                }
            }
            lines
        });

        // Stream stderr
        let stderr_task = tokio::spawn(async move {
            let mut lines = Vec::new();
            if let Some(stderr) = stderr_handle {
                let reader = BufReader::new(stderr);
                let mut line_reader = reader.lines();
                while let Ok(Some(line)) = line_reader.next_line().await {
                    tracing::warn!(target: "step_output", "{}", line);
                    lines.push(line);
                }
            }
            lines
        });

        // Wait for process
        let status = child.wait().await?;

        if let Ok(lines) = stdout_task.await {
            stdout_lines = lines;
        }
        if let Ok(lines) = stderr_task.await {
            stderr_lines = lines;
        }

        let duration_ms = start.elapsed().as_millis() as u64;
        let exit_code = status.code().unwrap_or(-1);

        if status.success() {
            Ok(StepResult {
                name: name.to_string(),
                status: ExecutionStatus::Passed,
                exit_code: Some(exit_code),
                stdout: stdout_lines.join("\n"),
                stderr: stderr_lines.join("\n"),
                duration_ms,
            })
        } else {
            Err(GimiError::StepFailed {
                stage: stage_name.to_string(),
                step: name.to_string(),
                exit_code,
            })
        }
    };

    match timeout_duration {
        Some(dur) => match tokio::time::timeout(dur, execution).await {
            Ok(result) => result,
            Err(_) => Err(GimiError::StepTimeout {
                stage: stage_name.to_string(),
                step: name.to_string(),
                timeout: timeout.unwrap_or("unknown").to_string(),
            }),
        },
        None => execution.await,
    }
}

/// Parse a human-readable timeout string like "5m", "30s", "1h" into a Duration.
fn parse_timeout(timeout: Option<&str>) -> Option<std::time::Duration> {
    let s = timeout?;
    let s = s.trim();

    if let Some(minutes) = s.strip_suffix('m') {
        minutes
            .parse::<u64>()
            .ok()
            .map(|m| std::time::Duration::from_secs(m * 60))
    } else if let Some(seconds) = s.strip_suffix('s') {
        seconds
            .parse::<u64>()
            .ok()
            .map(std::time::Duration::from_secs)
    } else if let Some(hours) = s.strip_suffix('h') {
        hours
            .parse::<u64>()
            .ok()
            .map(|h| std::time::Duration::from_secs(h * 3600))
    } else {
        // Try parsing as seconds
        s.parse::<u64>()
            .ok()
            .map(std::time::Duration::from_secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_timeout_minutes() {
        assert_eq!(
            parse_timeout(Some("5m")),
            Some(std::time::Duration::from_secs(300))
        );
    }

    #[test]
    fn parse_timeout_seconds() {
        assert_eq!(
            parse_timeout(Some("30s")),
            Some(std::time::Duration::from_secs(30))
        );
    }

    #[test]
    fn parse_timeout_hours() {
        assert_eq!(
            parse_timeout(Some("1h")),
            Some(std::time::Duration::from_secs(3600))
        );
    }

    #[test]
    fn parse_timeout_none() {
        assert_eq!(parse_timeout(None), None);
    }

    #[tokio::test]
    async fn execute_echo_command() {
        let ctx = ExecutionContext::new(
            "test-123".to_string(),
            std::path::PathBuf::from("."),
        );
        let result = execute_shell(
            "test-echo",
            "echo hello",
            None,
            None,
            &HashMap::new(),
            &ctx,
            "test-stage",
        )
        .await;
        let result = result.unwrap();
        assert_eq!(result.status, ExecutionStatus::Passed);
        assert!(result.stdout.contains("hello"));
    }
}
