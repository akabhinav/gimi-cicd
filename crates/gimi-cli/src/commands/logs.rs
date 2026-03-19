use anyhow::Result;
use colored::Colorize;
use gimi_core::GimiConfig;

use crate::output;

/// Show execution history.
pub async fn execute(
    run_id: Option<&str>,
    stage: Option<&str>,
    last: bool,
) -> Result<()> {
    let db_path = GimiConfig::history_db_path();
    let store = gimi_engine::history::HistoryStore::open(&db_path)
        .await
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    if last {
        let record = store
            .get_last()
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;
        print_record_detail(&record, stage);
        return Ok(());
    }

    if let Some(id) = run_id {
        let record = store
            .get_run(id)
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;
        print_record_detail(&record, stage);
        return Ok(());
    }

    // Show recent executions
    let records = store
        .get_recent(20)
        .await
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    if records.is_empty() {
        println!("No execution history found.");
        println!(
            "Run {} to execute a pipeline.",
            "gimi run".cyan()
        );
        return Ok(());
    }

    println!("{}", "Recent executions:".bold());
    println!(
        "  {} │ {} │ {} │ {}",
        "RUN ID".dimmed(),
        "PIPELINE".dimmed(),
        "STATUS".dimmed(),
        "STARTED".dimmed()
    );
    println!("  {}", "─".repeat(60).dimmed());

    for record in &records {
        output::print_log_entry(record);
    }

    Ok(())
}

fn print_record_detail(
    record: &gimi_core::ExecutionRecord,
    stage_filter: Option<&str>,
) {
    println!(
        "{} Run {} — {}",
        "▸".bold(),
        record.run_id[..8.min(record.run_id.len())].bold(),
        record.pipeline_name.cyan()
    );
    println!(
        "  Started: {}",
        record.started_at.format("%Y-%m-%d %H:%M:%S")
    );
    if let Some(finished) = record.finished_at {
        println!("  Finished: {}", finished.format("%Y-%m-%d %H:%M:%S"));
        let duration = (finished - record.started_at).num_seconds();
        println!("  Duration: {}s", duration);
    }
    if let Some(ref env) = record.environment {
        println!("  Environment: {}", env);
    }
    println!();

    for stage_result in &record.stages {
        if let Some(filter) = stage_filter {
            if stage_result.name != filter {
                continue;
            }
        }

        output::print_stage_header(stage_result);
        for step in &stage_result.steps {
            output::print_step_result(step);

            // Show stdout/stderr for detailed view
            if !step.stdout.is_empty() {
                for line in step.stdout.lines().take(20) {
                    println!("      {} {}", "│".dimmed(), line);
                }
            }
            if !step.stderr.is_empty() {
                for line in step.stderr.lines().take(10) {
                    println!("      {} {}", "│".red().dimmed(), line);
                }
            }
        }
    }
}
