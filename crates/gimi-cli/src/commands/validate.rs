use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

/// Validate a pipeline YAML file.
pub fn execute(file: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let pipeline_path = file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.pipeline_file));

    let pipeline = gimi_engine::parser::load_pipeline(&pipeline_path)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    let warnings = gimi_engine::validator::validate(&pipeline)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    // Also verify the DAG builds successfully
    gimi_engine::dag::build_dag(&pipeline)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    println!(
        "{} Pipeline '{}' is valid",
        "✓".green().bold(),
        pipeline.name.bold()
    );
    println!("  {} stages, {} triggers",
        pipeline.stages.len().to_string().cyan(),
        pipeline.triggers.len().to_string().cyan(),
    );

    if !warnings.is_empty() {
        println!();
        println!("{}", "Warnings:".yellow().bold());
        for w in &warnings {
            println!("  {} {}", "⚠".yellow(), w.message);
        }
    }

    Ok(())
}
