use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

/// Print the pipeline DAG as ASCII art.
pub fn execute(file: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let pipeline_path = file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.pipeline_file));

    let pipeline = gimi_engine::parser::load_pipeline(&pipeline_path)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    let graph = gimi_engine::dag::build_dag(&pipeline)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    println!(
        "{} Pipeline '{}' DAG:",
        "▸".bold(),
        pipeline.name.bold().cyan()
    );
    println!();

    let ascii = gimi_engine::dag::render_ascii(&graph)
        .map_err(|e| anyhow::anyhow!("{}", e))?;
    println!("{}", ascii);
    println!();

    Ok(())
}
