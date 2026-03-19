use gimi_core::{ExecutionContext, GimiError, Result, StepResult};
use std::collections::HashMap;
use std::time::Instant;

use crate::variables::interpolate;

/// Execute a Docker build step using the bollard Docker API client.
///
/// Builds an image from a Dockerfile, tags it, and streams build output
/// to tracing. Does NOT push — that's handled by a separate shell step.
pub async fn execute_docker(
    name: &str,
    dockerfile: &str,
    image: &str,
    tags: &[String],
    build_args: &HashMap<String, String>,
    ctx: &ExecutionContext,
    stage_name: &str,
) -> Result<StepResult> {
    let start = Instant::now();

    let resolved_image = interpolate(image, ctx);
    let resolved_dockerfile = interpolate(dockerfile, ctx);
    let resolved_tags: Vec<String> = tags.iter().map(|t| interpolate(t, ctx)).collect();
    let resolved_args: HashMap<String, String> = build_args
        .iter()
        .map(|(k, v)| (k.clone(), interpolate(v, ctx)))
        .collect();

    // Try to connect to Docker daemon
    let docker = bollard::Docker::connect_with_local_defaults()
        .map_err(|_| GimiError::DockerNotAvailable)?;

    // Verify connection
    docker
        .ping()
        .await
        .map_err(|_| GimiError::DockerNotAvailable)?;

    // Build the full image tag(s)
    let primary_tag = if resolved_tags.is_empty() {
        format!("{}:latest", resolved_image)
    } else {
        format!("{}:{}", resolved_image, resolved_tags[0])
    };

    let mut all_tags: Vec<String> = vec![primary_tag.clone()];
    for tag in resolved_tags.iter().skip(1) {
        all_tags.push(format!("{}:{}", resolved_image, tag));
    }

    tracing::info!(
        image = %resolved_image,
        dockerfile = %resolved_dockerfile,
        "Building Docker image"
    );

    // Build using shell command fallback (more portable than tar streaming)
    let mut build_cmd = format!(
        "docker build -f {} -t {}",
        resolved_dockerfile, primary_tag
    );

    for (key, value) in &resolved_args {
        build_cmd.push_str(&format!(" --build-arg {}={}", key, value));
    }

    // Add additional tags
    for tag in all_tags.iter().skip(1) {
        build_cmd.push_str(&format!(" -t {}", tag));
    }

    build_cmd.push_str(" .");

    // Use shell executor for the build command
    let result = super::shell::execute_shell(
        name,
        &build_cmd,
        Some("30m"),
        None,
        &HashMap::new(),
        ctx,
        stage_name,
    )
    .await;

    match result {
        Ok(mut step_result) => {
            step_result.duration_ms = start.elapsed().as_millis() as u64;
            Ok(step_result)
        }
        Err(GimiError::StepFailed { .. }) => {
            Err(GimiError::DockerBuildFailed {
                image: resolved_image,
                reason: "Docker build command failed. Check the output above for details."
                    .to_string(),
            })
        }
        Err(e) => Err(e),
    }
}

/// Check if Docker is available on the system.
pub async fn check_docker_available() -> bool {
    match bollard::Docker::connect_with_local_defaults() {
        Ok(docker) => docker.ping().await.is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn docker_availability_check() {
        // This test just verifies the function doesn't panic
        let _available = check_docker_available().await;
    }
}
