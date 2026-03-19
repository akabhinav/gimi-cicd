use gimi_core::{GimiError, Pipeline, Result};
use std::path::Path;

/// Parse a pipeline YAML string into a [`Pipeline`] model.
///
/// This is a thin wrapper around `serde_yaml::from_str` that maps
/// deserialization errors to [`GimiError::PipelineParse`] with actionable hints.
pub fn parse_pipeline(yaml: &str) -> Result<Pipeline> {
    serde_yaml::from_str(yaml).map_err(|e| GimiError::PipelineParse { source: e })
}

/// Load and parse a pipeline from a file path.
pub fn load_pipeline(path: &Path) -> Result<Pipeline> {
    if !path.exists() {
        return Err(GimiError::PipelineNotFound {
            path: path.to_path_buf(),
        });
    }
    let content = std::fs::read_to_string(path)?;
    parse_pipeline(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_minimal_pipeline() {
        let yaml = r#"
version: "1"
name: test-pipeline
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "hello"
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        assert_eq!(pipeline.name, "test-pipeline");
        assert_eq!(pipeline.version, "1");
        assert_eq!(pipeline.stages.len(), 1);
        assert_eq!(pipeline.stages[0].name, "build");
        assert_eq!(pipeline.stages[0].steps.len(), 1);
    }

    #[test]
    fn parse_invalid_yaml_returns_error() {
        let yaml = "not: [valid: yaml: {{";
        let err = parse_pipeline(yaml);
        assert!(err.is_err());
    }

    #[test]
    fn parse_full_pipeline() {
        let yaml = r#"
version: "1"
name: full-pipeline
variables:
  app_name: myapp
  docker_tag: latest
secrets:
  DOCKER_PASSWORD:
    from: env
  DB_PASSWORD:
    from: file
    path: /run/secrets/db
environments:
  staging:
    variables:
      cluster: staging-cluster
    requires_approval: false
  prod:
    variables:
      cluster: prod-cluster
    requires_approval: true
    freeze_windows:
      - cron: "* * * * 0,6"
triggers:
  - type: git
    events: [push]
    branches: [main]
    paths:
      include: ["src/**"]
      exclude: ["docs/**"]
  - type: cron
    schedule: "0 2 * * 1-5"
  - type: webhook
    secret: "${secrets.WEBHOOK_SECRET}"
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: cargo build --release
        timeout: 10m
  - name: check
    parallel_with: build
    steps:
      - name: fmt
        type: shell
        run: cargo fmt -- --check
  - name: docker
    depends_on: [build, check]
    steps:
      - name: build-image
        type: docker
        dockerfile: Dockerfile
        image: ghcr.io/myorg/myapp
        tags: [latest]
        build_args:
          PROFILE: release
  - name: approval
    depends_on: [docker]
    type: approval
    approvers:
      notify:
        - channel: slack
          webhook: https://hooks.slack.com/test
          message: "Approve deploy?"
    timeout: 24h
  - name: deploy
    depends_on: [approval]
    environment: prod
    strategy:
      type: blue-green
      swap_on_success: true
    steps:
      - name: deploy
        type: shell
        run: kubectl apply -f k8s/
  - name: notify
    depends_on: [deploy]
    run_on: always
    steps:
      - name: slack
        type: shell
        run: echo "done"
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        assert_eq!(pipeline.name, "full-pipeline");
        assert_eq!(pipeline.variables.len(), 2);
        assert_eq!(pipeline.secrets.len(), 2);
        assert_eq!(pipeline.environments.len(), 2);
        assert_eq!(pipeline.triggers.len(), 3);
        assert_eq!(pipeline.stages.len(), 6);
    }
}
