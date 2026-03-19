use anyhow::Result;
use colored::Colorize;

/// Set a configuration value.
pub fn set(key: &str, value: &str) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let mut config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    config
        .set(key, value)
        .map_err(|e| anyhow::anyhow!("{}", e))?;

    config.save(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    println!(
        "{} Set {} = {}",
        "✓".green().bold(),
        key.bold(),
        value.cyan()
    );

    Ok(())
}

/// Get a configuration value.
pub fn get(key: &str) -> Result<()> {
    let cwd = std::env::current_dir()?;
    let config = gimi_core::GimiConfig::load(&cwd).map_err(|e| anyhow::anyhow!("{}", e))?;

    let value = config.get(key).map_err(|e| anyhow::anyhow!("{}", e))?;
    println!("{}", value);

    Ok(())
}
