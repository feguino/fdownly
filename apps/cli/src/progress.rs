//! Progress bars for running downloads, drawn on stderr so that stdout holds
//! only the command's result. Without a terminal, one line per start.

use crate::output::{format_eta, format_speed, shorten};
use fdownly_core::FDownlyCore;
use fdownly_types::{CoreEvent, DownloadStatus};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::collections::HashMap;
use std::io::IsTerminal;
use uuid::Uuid;

pub struct Progress {
    multi: MultiProgress,
    bars: HashMap<Uuid, ProgressBar>,
    terminal: bool,
}

impl Progress {
    pub fn new() -> Self {
        Self { multi: MultiProgress::new(), bars: HashMap::new(), terminal: std::io::stderr().is_terminal() }
    }

    pub async fn start(&mut self, core: &FDownlyCore, id: Uuid) {
        if self.bars.contains_key(&id) {
            return;
        }
        let Ok(download) = core.get_download(id).await else { return };
        if !self.terminal {
            eprintln!("Downloading {}", download.filename);
        }
        let bar = self.multi.add(ProgressBar::no_length());
        bar.set_style(
            ProgressStyle::with_template("{prefix:30} [{bar:30.cyan/blue}] {bytes}/{total_bytes} {msg}")
                .expect("valid template")
                .progress_chars("=> "),
        );
        bar.set_prefix(shorten(&download.filename, 30));
        if let Some(size) = download.size {
            bar.set_length(size);
        }
        bar.set_position(download.downloaded);
        self.bars.insert(id, bar);
    }

    pub fn handle(&self, event: &CoreEvent) {
        match event {
            CoreEvent::DownloadProgress { id, downloaded, total, speed, eta } => {
                let Some(bar) = self.bars.get(id) else { return };
                if let Some(total) = total {
                    bar.set_length(*total);
                }
                bar.set_position(*downloaded);
                bar.set_message(match eta {
                    Some(eta) if *eta > 0 => format!("{} {}", format_speed(*speed), format_eta(*eta)),
                    _ => format_speed(*speed),
                });
            }
            CoreEvent::DownloadStatusChanged { id, status, .. }
                if !matches!(status, DownloadStatus::Downloading | DownloadStatus::Queued) =>
            {
                if let Some(bar) = self.bars.get(id) {
                    bar.abandon_with_message(format!("{status:?}"));
                }
            }
            _ => {}
        }
    }

    /// Remove the bars; the command's result takes their place.
    pub fn clear(&self) {
        let _ = self.multi.clear();
    }
}
