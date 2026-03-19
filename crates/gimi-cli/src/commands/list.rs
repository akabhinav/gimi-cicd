use anyhow::Result;
use colored::Colorize;

/// List all pipeline YAML files in the current directory.
pub fn execute() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let mut found = Vec::new();

    for entry in std::fs::read_dir(&cwd)? {
        let entry = entry?;
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if (name.ends_with(".yaml") || name.ends_with(".yml"))
                && (name.contains("pipeline") || name.starts_with("gimi"))
            {
                // Try to parse and see if it's a valid pipeline
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Ok(pipeline) = gimi_engine::parser::parse_pipeline(&content) {
                        found.push((name.to_string(), pipeline.name, pipeline.stages.len()));
                    }
                }
            }
        }
    }

    if found.is_empty() {
        println!("No pipeline files found in current directory.");
        println!(
            "Run {} to create one.",
            "gimi init".cyan()
        );
        return Ok(());
    }

    println!("{}", "Pipelines:".bold());
    for (file, name, stages) in &found {
        println!(
            "  {} {} ({} stages)",
            file.cyan(),
            format!("→ {}", name).dimmed(),
            stages
        );
    }

    Ok(())
}
