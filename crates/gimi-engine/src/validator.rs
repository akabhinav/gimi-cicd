use gimi_core::{GimiError, Pipeline, Result, SecretSource, StageType};
use std::collections::HashSet;

/// A non-fatal validation warning.
#[derive(Debug, Clone)]
pub struct Warning {
    pub message: String,
}

/// Validate a parsed pipeline for semantic correctness.
///
/// Returns a list of warnings (non-blocking) on success, or a
/// [`GimiError::ValidationFailed`] containing all errors found.
pub fn validate(pipeline: &Pipeline) -> Result<Vec<Warning>> {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<Warning> = Vec::new();

    let stage_names: HashSet<&str> = pipeline.stages.iter().map(|s| s.name.as_str()).collect();

    // Check for duplicate stage names
    {
        let mut seen = HashSet::new();
        for stage in &pipeline.stages {
            if !seen.insert(&stage.name) {
                errors.push(format!("Duplicate stage name: '{}'", stage.name));
            }
        }
    }

    for stage in &pipeline.stages {
        // Validate depends_on references
        for dep in &stage.depends_on {
            if !stage_names.contains(dep.as_str()) {
                errors.push(format!(
                    "Stage '{}' depends on '{}' which does not exist. Available stages: {}",
                    stage.name,
                    dep,
                    format_available(&stage_names)
                ));
            }
        }

        // Validate parallel_with reference
        if let Some(ref parallel) = stage.parallel_with {
            if !stage_names.contains(parallel.as_str()) {
                errors.push(format!(
                    "Stage '{}' has parallel_with '{}' which does not exist. Available stages: {}",
                    stage.name,
                    parallel,
                    format_available(&stage_names)
                ));
            }
            if parallel == &stage.name {
                errors.push(format!(
                    "Stage '{}' cannot be parallel with itself",
                    stage.name
                ));
            }
        }

        // Approval stages must have approvers config
        if stage.stage_type == StageType::Approval && stage.approvers.is_none() {
            errors.push(format!(
                "Approval stage '{}' must have an 'approvers' configuration",
                stage.name
            ));
        }

        // Validate environment reference
        if let Some(ref env_name) = stage.environment {
            // Allow variable references like ${GIMI_TARGET_ENV}
            if !env_name.starts_with("${") && !pipeline.environments.contains_key(env_name) {
                let available: Vec<&str> =
                    pipeline.environments.keys().map(|k| k.as_str()).collect();
                errors.push(format!(
                    "Stage '{}' references environment '{}' which is not defined. Available: {}",
                    stage.name,
                    env_name,
                    available.join(", ")
                ));
            }
        }

        // Validate steps have names
        for step in &stage.steps {
            if step.name().is_empty() {
                errors.push(format!(
                    "Stage '{}' has a step with an empty name",
                    stage.name
                ));
            }
        }
    }

    // Validate canary increments end at 100
    for stage in &pipeline.stages {
        if let Some(gimi_core::DeployStrategy::Canary { ref increments, .. }) = stage.strategy {
            if let Some(&last) = increments.last() {
                if last != 100 {
                    warnings.push(Warning {
                        message: format!(
                            "Stage '{}': Canary increments should end at 100 (currently ends at {})",
                            stage.name, last
                        ),
                    });
                }
            }
            if increments.is_empty() {
                errors.push(format!(
                    "Stage '{}': Canary strategy must have at least one increment",
                    stage.name
                ));
            }
            // Check increments are sorted
            for window in increments.windows(2) {
                if window[0] >= window[1] {
                    errors.push(format!(
                        "Stage '{}': Canary increments must be strictly increasing (found {} >= {})",
                        stage.name, window[0], window[1]
                    ));
                }
            }
        }
    }

    // Validate secrets
    for (name, secret) in &pipeline.secrets {
        if secret.from == SecretSource::File && secret.path.is_none() {
            errors.push(format!(
                "Secret '{}' uses file source but no 'path' is specified",
                name
            ));
        }
    }

    // Check version
    if pipeline.version != "1" {
        warnings.push(Warning {
            message: format!(
                "Unknown pipeline version '{}'. Only version '1' is supported.",
                pipeline.version
            ),
        });
    }

    // Check for stages with no steps (that aren't approval stages)
    for stage in &pipeline.stages {
        if stage.steps.is_empty() && stage.stage_type != StageType::Approval {
            warnings.push(Warning {
                message: format!("Stage '{}' has no steps defined", stage.name),
            });
        }
    }

    if errors.is_empty() {
        Ok(warnings)
    } else {
        Err(GimiError::ValidationFailed { errors })
    }
}

fn format_available(names: &HashSet<&str>) -> String {
    let mut sorted: Vec<&str> = names.iter().copied().collect();
    sorted.sort();
    sorted.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_pipeline;

    #[test]
    fn valid_pipeline_passes() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "build"
  - name: test
    depends_on: [build]
    steps:
      - name: test
        type: shell
        run: echo "test"
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let result = validate(&pipeline);
        assert!(result.is_ok());
    }

    #[test]
    fn missing_dependency_fails() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: deploy
    depends_on: [nonexistent]
    steps:
      - name: deploy
        type: shell
        run: echo "deploy"
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let result = validate(&pipeline);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("nonexistent"));
    }

    #[test]
    fn duplicate_stage_names_fail() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "1"
  - name: build
    steps:
      - name: compile
        type: shell
        run: echo "2"
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let result = validate(&pipeline);
        assert!(result.is_err());
    }

    #[test]
    fn approval_without_approvers_fails() {
        let yaml = r#"
version: "1"
name: test
stages:
  - name: approve
    type: approval
"#;
        let pipeline = parse_pipeline(yaml).unwrap();
        let result = validate(&pipeline);
        assert!(result.is_err());
    }
}
