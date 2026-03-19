use clap::{Parser, Subcommand};

mod commands;
mod output;

/// gimi — A fast, correct CI/CD pipeline engine.
///
/// Define pipelines in YAML, validate, and execute them.
/// CLI-first. No UI. No AI. Just pipelines.
#[derive(Parser)]
#[command(name = "gimi", version, about, long_about = None)]
struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new gimi project in the current directory
    Init {
        /// Use a built-in template (basic-ci, docker-build-push, blue-green-deploy, db-migration)
        #[arg(short, long)]
        template: Option<String>,
    },

    /// Validate a pipeline YAML file
    Validate {
        /// Path to pipeline file (default: gimi-pipeline.yaml)
        #[arg(short, long)]
        file: Option<String>,
    },

    /// Execute a pipeline
    Run {
        /// Path to pipeline file (default: gimi-pipeline.yaml)
        #[arg(short, long)]
        file: Option<String>,

        /// Run a specific stage (and its dependencies)
        #[arg(short, long)]
        stage: Option<String>,

        /// Skip dependencies when --stage is used
        #[arg(long)]
        no_deps: bool,

        /// Override target environment
        #[arg(short, long)]
        env: Option<String>,

        /// Inject runtime variables (KEY=VALUE, repeatable)
        #[arg(long = "var", num_args = 1)]
        vars: Vec<String>,

        /// Print execution plan without executing
        #[arg(long)]
        dry_run: bool,
    },

    /// Print the pipeline stage DAG as ASCII art
    Graph {
        /// Path to pipeline file
        #[arg(short, long)]
        file: Option<String>,
    },

    /// List all pipeline files in the current directory
    List,

    /// Show execution history
    Logs {
        /// Show a specific run by ID
        #[arg(long)]
        run_id: Option<String>,

        /// Filter to a specific stage
        #[arg(long)]
        stage: Option<String>,

        /// Show the last execution
        #[arg(long)]
        last: bool,
    },

    /// Manage environments
    Env {
        #[command(subcommand)]
        command: EnvCommands,
    },

    /// Manage configuration
    Config {
        #[command(subcommand)]
        command: ConfigCommands,
    },
}

#[derive(Subcommand)]
enum EnvCommands {
    /// List all environments
    List {
        /// Path to pipeline file
        #[arg(short, long)]
        file: Option<String>,
    },
    /// Show environment details
    Show {
        /// Environment name
        name: String,
        /// Path to pipeline file
        #[arg(short, long)]
        file: Option<String>,
    },
}

#[derive(Subcommand)]
enum ConfigCommands {
    /// Set a configuration value
    Set {
        /// Configuration key
        key: String,
        /// Configuration value
        value: String,
    },
    /// Get a configuration value
    Get {
        /// Configuration key
        key: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // Initialize tracing
    let log_level = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(log_level)),
        )
        .with_target(false)
        .without_time()
        .init();

    let result = match cli.command {
        Commands::Init { template } => commands::init::execute(template.as_deref()),

        Commands::Validate { file } => commands::validate::execute(file.as_deref()),

        Commands::Run {
            file,
            stage,
            no_deps,
            env,
            vars,
            dry_run,
        } => {
            commands::run::execute(
                file.as_deref(),
                stage.as_deref(),
                no_deps,
                env.as_deref(),
                &vars,
                dry_run,
            )
            .await
        }

        Commands::Graph { file } => commands::graph::execute(file.as_deref()),

        Commands::List => commands::list::execute(),

        Commands::Logs {
            run_id,
            stage,
            last,
        } => {
            commands::logs::execute(run_id.as_deref(), stage.as_deref(), last).await
        }

        Commands::Env { command } => match command {
            EnvCommands::List { file } => commands::env::list(file.as_deref()),
            EnvCommands::Show { name, file } => {
                commands::env::show(&name, file.as_deref())
            }
        },

        Commands::Config { command } => match command {
            ConfigCommands::Set { key, value } => commands::config::set(&key, &value),
            ConfigCommands::Get { key } => commands::config::get(&key),
        },
    };

    if let Err(e) = result {
        eprintln!("{}: {}", colored::Colorize::red("error"), e);
        std::process::exit(1);
    }
}
