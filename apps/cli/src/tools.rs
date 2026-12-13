use super::OutputFormat;
use anyhow::Result;
use clap::{Subcommand, ValueEnum};
use fdownly_core::dependencies::{Manager, Tool};
use indicatif::{ProgressBar, ProgressStyle};

#[derive(Clone, Copy, ValueEnum)]
pub enum Name {
    #[value(name = "yt-dlp")]
    YtDlp,
    Ffmpeg,
}
impl From<Name> for Tool {
    fn from(n: Name) -> Self {
        match n {
            Name::YtDlp => Self::YtDlp,
            Name::Ffmpeg => Self::Ffmpeg,
        }
    }
}
#[derive(Subcommand)]
pub enum Action {
    /// Show managed and system tools without network access
    List,
    /// Download and verify a private copy
    Install { tool: Name },
    /// Refresh managed tools only
    Update { tool: Option<Name> },
    /// Switch back to the previous managed version
    Rollback { tool: Name },
    /// Remove managed copies only
    Remove { tool: Name },
}
pub async fn run(action: Action, format: OutputFormat) -> Result<()> {
    let manager = Manager::new()?;
    let tools = match action {
        Action::List | Action::Update { tool: None } => vec![Tool::YtDlp, Tool::Ffmpeg],
        Action::Install { tool }
        | Action::Update { tool: Some(tool) }
        | Action::Remove { tool }
        | Action::Rollback { tool } => vec![tool.into()],
    };
    let mut statuses = Vec::new();
    for t in tools {
        let status = match action {
            Action::List => manager.status(t)?,
            Action::Install { .. } | Action::Update { .. } => {
                let bar = ProgressBar::no_length().with_style(ProgressStyle::with_template(
                    "{prefix} [{bar:28.cyan/blue}] {bytes}/{total_bytes} {msg}",
                )?);
                bar.set_prefix(t.name());
                let result = manager
                    .install(
                        t,
                        matches!(action, Action::Update { .. }),
                        |bytes, total| {
                            if bytes == 0 {
                                bar.set_length(total);
                            }
                            bar.set_position(bytes);
                            if bytes == total {
                                bar.set_message("Verifying package");
                            }
                        },
                    )
                    .await;
                bar.finish_and_clear();
                result?
            }
            Action::Rollback { .. } => manager.rollback(t)?,
            Action::Remove { .. } => manager.remove(t)?,
        };
        statuses.push(status);
    }
    if matches!(format, OutputFormat::Json) {
        println!("{}", serde_json::to_string(&statuses)?)
    } else {
        for s in statuses {
            println!(
                "{}  {}  {}  {}",
                s.tool,
                s.source,
                s.version.unwrap_or_default(),
                s.path.unwrap_or_default().display()
            )
        }
    }
    Ok(())
}
