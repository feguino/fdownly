//! FDownly CLI - Command-line download manager
//!
//! A powerful CLI tool for managing downloads with multi-segment acceleration.

mod commands;
mod config_backup;
mod output;
mod progress;
mod transfer;
mod tools;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

/// FDownly - Modern Download Manager
#[derive(Parser)]
#[command(name = "fdownly")]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
struct Cli {
    /// Data directory for FDownly
    #[arg(long, env = "FDOWNLY_DATA_DIR")]
    data_dir: Option<PathBuf>,

    /// Output format
    #[arg(long, default_value = "human")]
    output: OutputFormat,

    /// Verbose output
    #[arg(short, long)]
    verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum OutputFormat {
    Human,
    Json,
    Table,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage optional video tools independently of the download database
    Tools {
        #[command(subcommand)]
        action: tools::Action,
    },
    /// Add a download to the list, or download it at once with --now
    Add {
        /// URL to download
        url: String,

        /// Folder to save into (default: the current folder)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Queue ID to add to
        #[arg(short, long)]
        queue: Option<String>,

        /// Connections for this download, 1 to 16 (with --now)
        #[arg(short, long, requires = "now", value_parser = clap::value_parser!(u32).range(1..=16))]
        segments: Option<u32>,

        /// Download now and wait until it ends
        #[arg(short = 'n', long)]
        now: bool,
    },

    /// List downloads
    List {
        /// Filter by status
        #[arg(short, long)]
        status: Option<String>,

        /// Filter by queue
        #[arg(short, long)]
        queue: Option<String>,

        /// Show all details
        #[arg(short, long)]
        all: bool,
    },

    /// Show download info
    Info {
        /// Download ID
        id: String,
    },

    /// Mark a waiting download as paused
    Pause {
        /// Download ID
        id: String,
    },

    /// Start or resume a download and wait until it ends
    Resume {
        /// Download ID
        id: String,
    },

    /// Cancel a download
    Cancel {
        /// Download ID
        id: String,
    },

    /// Delete a download
    Delete {
        /// Download ID
        id: String,

        /// Also delete the downloaded file
        #[arg(long)]
        with_file: bool,
    },

    /// Queue management
    Queue {
        #[command(subcommand)]
        action: QueueAction,
    },

    /// Probe a URL for information
    Probe {
        /// URLs to probe
        urls: Vec<String>,
    },

    /// Import data from JSON
    Import {
        /// Path to JSON file
        file: PathBuf,

        /// Keep the commands that queues in the file run when they are done
        #[arg(long)]
        allow_commands: bool,
    },

    /// Export data to JSON
    Export {
        /// Output path
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Show/update settings
    Config {
        #[command(subcommand)]
        action: Option<ConfigAction>,
    },

    /// Generate shell completions
    Completions {
        /// Shell to generate completions for
        shell: clap_complete::Shell,
    },
}

#[derive(Subcommand)]
enum QueueAction {
    /// List all queues
    List,

    /// Create a new queue
    Create {
        /// Queue name
        name: String,

        /// Color (hex)
        #[arg(long)]
        color: Option<String>,

        /// Max concurrent downloads
        #[arg(long)]
        max_concurrent: Option<u32>,

        /// Speed limit in bytes/sec
        #[arg(long)]
        speed_limit: Option<u64>,
    },

    /// Delete a queue
    Delete {
        /// Queue ID
        id: String,
    },

    /// Download everything in a queue and wait until it ends
    Start {
        /// Queue ID
        id: String,
    },

    /// Stop a queue
    Stop {
        /// Queue ID
        id: String,
    },
}

#[derive(Subcommand)]
enum ConfigAction {
    /// Get a config value
    Get {
        /// Config key
        key: String,
    },

    /// Set a config value
    Set {
        /// Config key
        key: String,

        /// Config value
        value: String,
    },

    /// Show all config
    Show,

    /// Back up settings to a new JSON file, excluding secrets
    Backup { file: PathBuf },

    /// Restore settings from a FDownly backup
    Restore { file: PathBuf },

    /// Reset to defaults
    Reset,
}

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let cli = Cli::parse();

    if let Commands::Tools { action } = cli.command {
        tools::run(action, cli.output).await?;
        return Ok(ExitCode::SUCCESS);
    }

    // Determine data directory
    let data_dir = cli.data_dir
        .or_else(|| std::env::var_os("DLMAN_DATA_DIR").map(PathBuf::from))
        .unwrap_or_else(|| {
            dirs::data_dir()
                .map(|d| d.join("fdownly"))
                .unwrap_or_else(|| PathBuf::from(".fdownly"))
        });

    // Initialize core
    let core = fdownly_core::FDownlyCore::new(data_dir.clone()).await?;
    let mut code = 0;

    // Execute command
    match cli.command {
        Commands::Tools { .. } => unreachable!(),
        Commands::Add {
            url,
            output,
            queue,
            segments,
            now,
        } => {
            let options = commands::AddOptions { output, queue, segments, now };
            code = commands::add_download(&core, &data_dir, &url, options, cli.output).await?
        }

        Commands::List { status, queue, all } => {
            commands::list_downloads(&core, status, queue, all, cli.output).await?
        }

        Commands::Info { id } => commands::show_info(&core, &id, cli.output).await?,

        Commands::Pause { id } => commands::pause_download(&core, &data_dir, &id).await?,

        Commands::Resume { id } => {
            code = commands::resume_download(&core, &data_dir, &id, cli.output).await?
        }

        Commands::Cancel { id } => commands::cancel_download(&core, &data_dir, &id).await?,

        Commands::Delete { id, with_file } => {
            commands::delete_download(&core, &data_dir, &id, with_file).await?
        }

        Commands::Queue { action } => {
            code = commands::queue_action(&core, &data_dir, action, cli.output).await?
        }

        Commands::Probe { urls } => commands::probe_urls(&core, urls, cli.output).await?,

        Commands::Import { file, allow_commands } => commands::import_data(&core, file, allow_commands, cli.output).await?,

        Commands::Export { output } => commands::export_data(&core, output, cli.output).await?,

        Commands::Config { action } => commands::config_action(&core, action, cli.output).await?,

        Commands::Completions { shell } => {
            use clap::CommandFactory;
            clap_complete::generate(shell, &mut Cli::command(), "fdownly", &mut std::io::stdout());
        }
    }

    core.save_statistics().await;
    Ok(ExitCode::from(code))
}
