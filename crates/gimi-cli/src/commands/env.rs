use anyhow::Result;
use colored::Colorize;
use std::path::PathBuf;

/// List all environments defined in the pipeline.
pub fn list(file: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let pipeline_path = file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.pipeline_file));

    let pipeline = gimi_engine::parser::load_pipeline(&pipeline_path)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    if pipeline.environments.is_empty() {
        println!("No environments defined in pipeline.");
        return Ok(());
    }

    println!("{}", "Environments:".bold());
    for (name, env) in &pipeline.environments {
        let approval = if env.requires_approval {
            " (requires approval)".yellow().to_string()
        } else {
            String::new()
        };
        let freeze = if env.freeze_windows.is_empty() {
            String::new()
        } else {
            format!(
                " ({} freeze windows)",
                env.freeze_windows.len()
            )
            .dimmed()
            .to_string()
        };
        println!(
            "  {} — {} variables{}{}",
            name.cyan().bold(),
            env.variables.len(),
            approval,
            freeze
        );
    }

    Ok(())
}

/// Show details for a specific environment.
pub fn show(name: &str, file: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let pipeline_path = file
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(&config.pipeline_file));

    let pipeline = gimi_engine::parser::load_pipeline(&pipeline_path)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    let env = pipeline.environments.get(name).ok_or_else(|| {
        let available: Vec<&str> = pipeline.environments.keys().map(|k| k.as_str()).collect();
        anyhow::anyhow!(
            "Environment '{}' not found. Available: {}",
            name,
            available.join(", ")
        )
    })?;

    println!("{} {}", "Environment:".bold(), name.cyan().bold());
    println!(
        "  Requires approval: {}",
        if env.requires_approval {
            "yes".yellow()
        } else {
            "no".green()
        }
    );

    if !env.variables.is_empty() {
        println!("  {}", "Variables:".bold());
        for (k, v) in &env.variables {
            println!("    {} = {}", k.bold(), v);
        }
    }

    if !env.freeze_windows.is_empty() {
        println!("  {}", "Freeze windows:".bold());
        for fw in &env.freeze_windows {
            if let Some(ref cron) = fw.cron {
                println!("    cron: {}", cron);
            }
            if let (Some(ref start), Some(ref end)) = (&fw.start, &fw.end) {
                println!("    {} → {}", start, end);
            }
        }
    }

    Ok(())
}
