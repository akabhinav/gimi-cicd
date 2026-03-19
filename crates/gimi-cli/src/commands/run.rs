use anyhow::Result;
use colored::Colorize;
use gimi_core::{ExecutionContext, GimiConfig, SecretSource};
use std::path::PathBuf;

use crate::output;

/// Execute a pipeline.
pub async fn execute(
    file: Option<&str>,
    stage: Option<&str>,
    no_deps: bool,
    env: Option<&str>,
    vars: &[String],
    dry_run: bool,
) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let pipeline_path = file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.pipeline_file));

    // Parse and validate
    let pipeline = gimi_engine::parser::load_pipeline(&pipeline_path)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    gimi_engine::validator::validate(&pipeline)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    // Build DAG
    let graph = gimi_engine::dag::build_dag(&pipeline)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    // Determine execution batches
    let batches = if let Some(stage_name) = stage {
        if no_deps {
            vec![vec![stage_name.to_string()]]
        } else {
            gimi_engine::dag::resolve_stage_with_deps(&graph, stage_name)
                .map_err(|e| anyhow::anyhow!("{}", e))?
        }
    } else {
        gimi_engine::dag::execution_order(&graph)
            .map_err(|e| anyhow::anyhow!("{}", e))?
    };

    // Build execution context
    let run_id = uuid::Uuid::new_v4().to_string();
    let mut ctx = ExecutionContext::new(run_id, cwd.clone());
    ctx.dry_run = dry_run;
    ctx.target_env = env
        .map(String::from)
        .or_else(|| config.default_env.clone());

    // Load pipeline variables
    ctx.variables = pipeline.variables.clone();

    // Apply environment-specific variable overrides
    if let Some(ref env_name) = ctx.target_env {
        if let Some(environment) = pipeline.environments.get(env_name) {
            for (k, v) in &environment.variables {
                ctx.variables.insert(k.clone(), v.clone());
            }
        }
    }

    // Apply CLI --var overrides
    for var in vars {
        if let Some((key, value)) = var.split_once('=') {
            ctx.variables.insert(key.to_string(), value.to_string());
        } else {
            anyhow::bail!("Invalid variable format '{}'. Expected KEY=VALUE", var);
        }
    }

    // Resolve secrets
    for (name, secret_ref) in &pipeline.secrets {
        let value = match secret_ref.from {
            SecretSource::Env => std::env::var(name).ok(),
            SecretSource::File => {
                secret_ref
                    .path
                    .as_ref()
                    .and_then(|p| std::fs::read_to_string(p).ok())
                    .map(|s| s.trim().to_string())
            }
        };
        if let Some(v) = value {
            ctx.secrets.insert(name.clone(), v);
        }
    }

    // Capture host env vars
    for (k, v) in std::env::vars() {
        ctx.env_vars.insert(k, v);
    }

    // Populate built-in variables
    ctx.populate_builtins(&pipeline.name);

    if dry_run {
        output::print_dry_run(&batches);
        return Ok(());
    }

    println!(
        "{} Running pipeline '{}' (run: {})",
        "▸".bold(),
        pipeline.name.bold().cyan(),
        &ctx.run_id[..8].dimmed()
    );
    println!();

    // Execute
    let record = gimi_engine::orchestrator::execute(&pipeline, &ctx, &batches)
        .await
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    // Print results
    output::print_execution_summary(&record);

    // Save to history
    let db_path = GimiConfig::history_db_path();
    match gimi_engine::history::HistoryStore::open(&db_path).await {
        Ok(store) => {
            if let Err(e) = store.save_run(&record).await {
                tracing::warn!("Failed to save execution history: {}", e);
            }
        }
        Err(e) => {
            tracing::warn!("Failed to open history database: {}", e);
        }
    }

    // Exit with non-zero if pipeline failed
    if record.status == gimi_core::ExecutionStatus::Failed {
        std::process::exit(1);
    }

    Ok(())
}
