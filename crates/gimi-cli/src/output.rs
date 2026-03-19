use colored::Colorize;
use gimi_core::{ExecutionRecord, ExecutionStatus, StageResult, StepResult};

/// Print a step result with status icon and timing.
pub fn print_step_result(step: &StepResult) {
    let icon = status_icon(&step.status);
    let duration = format_duration(step.duration_ms);
    let name = &step.name;

    match step.status {
        ExecutionStatus::Passed => {
            println!("    {} {} ({})", icon, name.green(), duration.dimmed());
        }
        ExecutionStatus::Failed => {
            let exit_info = step
                .exit_code
                .map(|c| format!(" — exit code {}", c))
                .unwrap_or_default();
            println!(
                "    {} {} ({}){}",
                icon,
                name.red(),
                duration.dimmed(),
                exit_info.red()
            );
        }
        ExecutionStatus::Skipped => {
            println!("    {} {} {}", icon, name.yellow(), "(skipped)".dimmed());
        }
        _ => {
            println!("    {} {}", icon, name);
        }
    }
}

/// Print a stage result header.
pub fn print_stage_header(stage: &StageResult) {
    let icon = match stage.status {
        ExecutionStatus::Passed => "●".green().to_string(),
        ExecutionStatus::Failed => "●".red().to_string(),
        ExecutionStatus::Running => "●".blue().to_string(),
        ExecutionStatus::Skipped => "●".yellow().to_string(),
        _ => "●".dimmed().to_string(),
    };
    println!("  {} {}", icon, stage.name.bold());
}

/// Print a full execution summary.
pub fn print_execution_summary(record: &ExecutionRecord) {
    println!();
    for stage in &record.stages {
        print_stage_header(stage);
        for step in &stage.steps {
            print_step_result(step);
        }
    }

    let total_stages = record.stages.len();
    let passed_stages = record
        .stages
        .iter()
        .filter(|s| s.status == ExecutionStatus::Passed)
        .count();

    let duration_ms = record
        .finished_at
        .map(|f| (f - record.started_at).num_milliseconds() as u64)
        .unwrap_or(0);

    println!();
    let summary = format!(
        "Pipeline {} in {} ({}/{} stages passed)",
        record.status,
        format_duration(duration_ms),
        passed_stages,
        total_stages
    );

    match record.status {
        ExecutionStatus::Passed => println!("{}", summary.green().bold()),
        ExecutionStatus::Failed => println!("{}", summary.red().bold()),
        _ => println!("{}", summary),
    }
}

/// Print execution record details for `gimi logs`.
pub fn print_log_entry(record: &ExecutionRecord) {
    let status_colored = match record.status {
        ExecutionStatus::Passed => record.status.to_string().green(),
        ExecutionStatus::Failed => record.status.to_string().red(),
        _ => record.status.to_string().normal(),
    };

    println!(
        "  {} │ {} │ {} │ {}",
        &record.run_id[..8.min(record.run_id.len())].dimmed(),
        record.pipeline_name.bold(),
        status_colored,
        record.started_at.format("%Y-%m-%d %H:%M:%S").to_string().dimmed(),
    );
}

/// Print a dry-run execution plan.
pub fn print_dry_run(batches: &[Vec<String>]) {
    println!("{}", "Execution Plan (dry run):".bold());
    println!();
    for (i, batch) in batches.iter().enumerate() {
        if batch.len() > 1 {
            println!(
                "  Step {}: {} {}",
                i + 1,
                batch.join(", ").cyan(),
                "(parallel)".dimmed()
            );
        } else {
            println!("  Step {}: {}", i + 1, batch[0].cyan());
        }
    }
    println!();
}

fn status_icon(status: &ExecutionStatus) -> colored::ColoredString {
    match status {
        ExecutionStatus::Passed => "✓".green(),
        ExecutionStatus::Failed => "✗".red(),
        ExecutionStatus::Running => "⟳".blue(),
        ExecutionStatus::Skipped => "○".yellow(),
        ExecutionStatus::Pending => "·".dimmed(),
        ExecutionStatus::Cancelled => "✗".dimmed(),
    }
}

fn format_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{}ms", ms)
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else {
        let mins = ms / 60_000;
        let secs = (ms % 60_000) / 1000;
        format!("{}m{}s", mins, secs)
    }
}
