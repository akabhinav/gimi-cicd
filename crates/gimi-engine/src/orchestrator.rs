use chrono::Utc;
use gimi_core::{
    ExecutionContext, ExecutionRecord, ExecutionStatus, FailureAction, GimiError, Pipeline, Result,
    RunCondition, Stage, StageResult, StageType, Step, StepResult,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::retry;

/// Execute a full pipeline according to its DAG-resolved execution order.
///
/// Stages within the same batch run concurrently via `tokio::spawn`.
/// Steps within a stage run sequentially. Failure strategies, run conditions,
/// and approval gates are all handled inline.
pub async fn execute(
    pipeline: &Pipeline,
    ctx: &ExecutionContext,
    batches: &[Vec<String>],
) -> Result<ExecutionRecord> {
    let started_at = Utc::now();
    let stage_map: HashMap<&str, &Stage> =
        pipeline.stages.iter().map(|s| (s.name.as_str(), s)).collect();

    let stage_results: Arc<Mutex<Vec<StageResult>>> = Arc::new(Mutex::new(Vec::new()));
    let pipeline_failed: Arc<Mutex<bool>> = Arc::new(Mutex::new(false));

    for batch in batches {
        let is_failed = *pipeline_failed.lock().await;

        // Filter stages based on run conditions
        let stages_to_run: Vec<&str> = batch
            .iter()
            .filter_map(|name| {
                let stage = stage_map.get(name.as_str())?;
                match stage.run_on {
                    RunCondition::Always => Some(name.as_str()),
                    RunCondition::OnSuccess => {
                        if !is_failed {
                            Some(name.as_str())
                        } else {
                            None
                        }
                    }
                    RunCondition::OnFailure => {
                        if is_failed {
                            Some(name.as_str())
                        } else {
                            None
                        }
                    }
                }
            })
            .collect();

        if stages_to_run.is_empty() {
            // Record skipped stages
            for name in batch {
                let mut results = stage_results.lock().await;
                results.push(StageResult {
                    name: name.clone(),
                    status: ExecutionStatus::Skipped,
                    started_at: Utc::now(),
                    finished_at: Some(Utc::now()),
                    steps: Vec::new(),
                });
            }
            continue;
        }

        // Spawn concurrent tasks for each stage in this batch
        let mut handles = Vec::new();
        for stage_name in stages_to_run {
            let stage = stage_map[stage_name].clone();
            let ctx = ctx.clone();
            let failed = Arc::clone(&pipeline_failed);
            let results = Arc::clone(&stage_results);

            let handle = tokio::spawn(async move {
                let stage_result = execute_stage(&stage, &ctx).await;

                match &stage_result {
                    Ok(result) => {
                        if result.status == ExecutionStatus::Failed {
                            let mut f = failed.lock().await;
                            *f = true;
                        }
                        let mut r = results.lock().await;
                        r.push(result.clone());
                    }
                    Err(_) => {
                        let mut f = failed.lock().await;
                        *f = true;
                        let mut r = results.lock().await;
                        r.push(StageResult {
                            name: stage.name.clone(),
                            status: ExecutionStatus::Failed,
                            started_at: Utc::now(),
                            finished_at: Some(Utc::now()),
                            steps: Vec::new(),
                        });
                    }
                }
            });
            handles.push(handle);
        }

        // Wait for all stages in this batch to complete
        for handle in handles {
            let _ = handle.await;
        }

        // If pipeline failed and we should abort, check if remaining stages are run_on: always
        let is_failed = *pipeline_failed.lock().await;
        if is_failed {
            // Continue — remaining batches will be filtered by run condition
        }
    }

    let final_results = stage_results.lock().await;
    let all_passed = final_results
        .iter()
        .all(|r| r.status == ExecutionStatus::Passed || r.status == ExecutionStatus::Skipped);

    Ok(ExecutionRecord {
        run_id: ctx.run_id.clone(),
        pipeline_name: pipeline.name.clone(),
        status: if all_passed {
            ExecutionStatus::Passed
        } else {
            ExecutionStatus::Failed
        },
        started_at,
        finished_at: Some(Utc::now()),
        stages: final_results.clone(),
        trigger: None,
        environment: ctx.target_env.clone(),
    })
}

/// Execute a single stage: run all steps sequentially, handling failure actions.
async fn execute_stage(stage: &Stage, ctx: &ExecutionContext) -> Result<StageResult> {
    let started_at = Utc::now();
    let mut step_results: Vec<StepResult> = Vec::new();
    let mut stage_status = ExecutionStatus::Passed;

    // Handle approval stages
    if stage.stage_type == StageType::Approval {
        if let Some(ref config) = stage.approvers {
            let timeout_str = stage.timeout.as_deref().unwrap_or("1h");
            let timeout = parse_duration(timeout_str);

            if ctx.dry_run {
                tracing::info!(stage = %stage.name, "DRY RUN: Would wait for approval");
                return Ok(StageResult {
                    name: stage.name.clone(),
                    status: ExecutionStatus::Passed,
                    started_at,
                    finished_at: Some(Utc::now()),
                    steps: Vec::new(),
                });
            }

            match crate::executors::approval::wait_for_approval(&stage.name, config, timeout).await
            {
                Ok(true) => {
                    tracing::info!(stage = %stage.name, "Approval granted");
                }
                Ok(false) | Err(_) => {
                    return Ok(StageResult {
                        name: stage.name.clone(),
                        status: ExecutionStatus::Failed,
                        started_at,
                        finished_at: Some(Utc::now()),
                        steps: Vec::new(),
                    });
                }
            }
        }

        return Ok(StageResult {
            name: stage.name.clone(),
            status: ExecutionStatus::Passed,
            started_at,
            finished_at: Some(Utc::now()),
            steps: Vec::new(),
        });
    }

    // Execute steps sequentially
    for step in &stage.steps {
        if ctx.dry_run {
            tracing::info!(
                stage = %stage.name,
                step = %step.name(),
                "DRY RUN: Would execute step"
            );
            step_results.push(StepResult {
                name: step.name().to_string(),
                status: ExecutionStatus::Skipped,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                duration_ms: 0,
            });
            continue;
        }

        let step_result = execute_step(step, ctx, &stage.name).await;

        match step_result {
            Ok(result) => {
                step_results.push(result);
            }
            Err(e) => {
                // Record failed step
                step_results.push(StepResult {
                    name: step.name().to_string(),
                    status: ExecutionStatus::Failed,
                    exit_code: match &e {
                        GimiError::StepFailed { exit_code, .. } => Some(*exit_code),
                        _ => None,
                    },
                    stdout: String::new(),
                    stderr: e.to_string(),
                    duration_ms: 0,
                });

                // Apply failure action
                match &stage.on_failure {
                    FailureAction::Abort => {
                        stage_status = ExecutionStatus::Failed;
                        break;
                    }
                    FailureAction::Retry { count, delay } => {
                        let step_clone = step.clone();
                        let ctx_clone = ctx.clone();
                        let stage_name = stage.name.clone();
                        let count = *count;
                        let delay = delay.clone();

                        let retry_result = retry::with_retry(count, &delay, || {
                            let s = step_clone.clone();
                            let c = ctx_clone.clone();
                            let sn = stage_name.clone();
                            async move { execute_step(&s, &c, &sn).await }
                        })
                        .await;

                        match retry_result {
                            Ok(result) => {
                                // Replace the failed result with the successful retry
                                step_results.pop();
                                step_results.push(result);
                            }
                            Err(_) => {
                                stage_status = ExecutionStatus::Failed;
                                break;
                            }
                        }
                    }
                    FailureAction::Skip => {
                        tracing::warn!(
                            stage = %stage.name,
                            step = %step.name(),
                            "Step failed but on_failure is skip — continuing"
                        );
                        // Mark step as skipped and continue
                        if let Some(last) = step_results.last_mut() {
                            last.status = ExecutionStatus::Skipped;
                        }
                    }
                }
            }
        }
    }

    Ok(StageResult {
        name: stage.name.clone(),
        status: stage_status,
        started_at,
        finished_at: Some(Utc::now()),
        steps: step_results,
    })
}

/// Execute a single step by dispatching to the appropriate executor.
async fn execute_step(step: &Step, ctx: &ExecutionContext, stage_name: &str) -> Result<StepResult> {
    match step {
        Step::Shell {
            name,
            run,
            timeout,
            working_dir,
            env,
        } => {
            crate::executors::shell::execute_shell(
                name,
                run,
                timeout.as_deref(),
                working_dir.as_deref(),
                env,
                ctx,
                stage_name,
            )
            .await
        }
        Step::Docker {
            name,
            dockerfile,
            image,
            tags,
            build_args,
        } => {
            crate::executors::docker::execute_docker(
                name, dockerfile, image, tags, build_args, ctx, stage_name,
            )
            .await
        }
    }
}

/// Parse a human-readable duration string.
fn parse_duration(s: &str) -> std::time::Duration {
    let s = s.trim();
    if let Some(hours) = s.strip_suffix('h') {
        std::time::Duration::from_secs(hours.parse::<u64>().unwrap_or(1) * 3600)
    } else if let Some(minutes) = s.strip_suffix('m') {
        std::time::Duration::from_secs(minutes.parse::<u64>().unwrap_or(5) * 60)
    } else if let Some(seconds) = s.strip_suffix('s') {
        std::time::Duration::from_secs(seconds.parse::<u64>().unwrap_or(30))
    } else {
        std::time::Duration::from_secs(s.parse::<u64>().unwrap_or(300))
    }
}
