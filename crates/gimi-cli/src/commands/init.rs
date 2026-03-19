use anyhow::{Context, Result};
use colored::Colorize;
use std::path::Path;

/// Scaffold a new gimi project in the current directory.
pub fn execute(template: Option<&str>) -> Result<()> {
    let cwd = std::env::current_dir()?;

    // Create .gimi directory
    let gimi_dir = cwd.join(".gimi");
    std::fs::create_dir_all(&gimi_dir)
        .context("Failed to create .gimi directory")?;

    // Write default config
    let config = gimi_core::GimiConfig::default();
    config.save(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    // Write pipeline file from template or default
    let pipeline_content = if let Some(template_name) = template {
        gimi_engine::templates::get_template(template_name)
            .ok_or_else(|| {
                let available = gimi_engine::templates::list_templates().join(", ");
                anyhow::anyhow!(
                    "Template '{}' not found.\nAvailable templates: {}",
                    template_name,
                    available
                )
            })?
            .to_string()
    } else {
        gimi_engine::templates::get_template("basic-ci")
            .unwrap()
            .to_string()
    };

    let pipeline_path = cwd.join("gimi-pipeline.yaml");
    if pipeline_path.exists() {
        println!(
            "{} gimi-pipeline.yaml already exists, skipping",
            "⚠".yellow()
        );
    } else {
        std::fs::write(&pipeline_path, &pipeline_content)
            .context("Failed to write gimi-pipeline.yaml")?;
    }

    // Write .gitignore for gimi
    let gitignore_path = gimi_dir.join(".gitignore");
    if !gitignore_path.exists() {
        std::fs::write(&gitignore_path, "config.toml\n")
            .context("Failed to write .gimi/.gitignore")?;
    }

    println!("{} Initialized gimi project", "✓".green().bold());
    println!("  {} .gimi/config.toml", "created".dimmed());

    if !Path::new("gimi-pipeline.yaml").exists() || template.is_none() {
        println!("  {} gimi-pipeline.yaml", "created".dimmed());
    }

    println!();
    println!("Next steps:");
    println!("  {} Edit gimi-pipeline.yaml", "1.".bold());
    println!("  {} Run {} to check your pipeline", "2.".bold(), "gimi validate".cyan());
    println!("  {} Run {} to execute", "3.".bold(), "gimi run".cyan());

    Ok(())
}
