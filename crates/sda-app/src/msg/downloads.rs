//! Downloader messages. The downloader lives in Settings.

use sda_core::downloader::{DownloadEvent, Probe};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum DownloadsMsg {
    Url(String),
    Fetch,
    Probed(Result<Probe, String>),
    /// Thumbnail bytes fetched after a probe. `None` when the fetch failed.
    Thumbnail(Option<Vec<u8>>),
    Quality(String),
    ChooseFolder,
    FolderChosen(Option<PathBuf>),
    Download,
    Event(DownloadEvent),
    /// The download event stream closed. Only meaningful while downloading.
    Ended,
    Reveal(PathBuf),
    /// Add this downloaded file to the open program.
    AddToProgram(PathBuf),
}
