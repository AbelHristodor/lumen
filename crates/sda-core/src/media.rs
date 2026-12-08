//! Pure helpers for the media files of the deck: images, videos, sound and pptx.
//! No process, no I/O beyond a directory read. The player itself lives in
//! the `sda-media` crate.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How far the bracket keys and the step buttons seek.
pub const STEP: Duration = Duration::from_secs(10);

/// What a deck file is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Image,
    Video,
    Audio,
    /// A pptx, ppsx, ppt, pps or odp file.
    Pptx,
}

const VIDEO_EXTENSIONS: [&str; 13] = [
    "mp4", "mkv", "mov", "webm", "avi", "m4v", "mpg", "mpeg", "wmv", "flv", "ts", "3gp", "ogv",
];
const AUDIO_EXTENSIONS: [&str; 7] = ["mp3", "wav", "m4a", "flac", "ogg", "aac", "opus"];
const IMAGE_EXTENSIONS: [&str; 8] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff"];
const SLIDES_EXTENSIONS: [&str; 5] = ["pptx", "ppsx", "ppt", "pps", "odp"];
/// Slide files the pptx reader cannot open. Only a converter shows them.
const CONVERTER_ONLY: [&str; 3] = ["ppt", "pps", "odp"];

/// The kind of `path` by extension, any case. `None` for anything else.
pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let ext = ext.as_str();
    if VIDEO_EXTENSIONS.contains(&ext) {
        Some(Kind::Video)
    } else if AUDIO_EXTENSIONS.contains(&ext) {
        Some(Kind::Audio)
    } else if IMAGE_EXTENSIONS.contains(&ext) {
        Some(Kind::Image)
    } else if SLIDES_EXTENSIONS.contains(&ext) {
        Some(Kind::Pptx)
    } else {
        None
    }
}

/// True for a ppt, pps or odp file in any case.
pub fn needs_converter(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| CONVERTER_ONLY.contains(&e.to_ascii_lowercase().as_str()))
}

/// True for the container extensions ffmpeg is asked to play.
pub fn is_video_file(path: &Path) -> bool {
    kind_of(path) == Some(Kind::Video)
}

/// Media files directly in `dir`, sorted by name without case. A missing
/// or unreadable dir gives an empty list.
pub fn list_media(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && kind_of(p).is_some())
        .collect();
    out.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    });
    out
}

/// `m:ss`, or `h:mm:ss` from one hour. Whole seconds, rounded down.
pub fn format_time(d: Duration) -> String {
    let s = d.as_secs();
    let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m}:{sec:02}")
    }
}

/// The `Duration: hh:mm:ss.cc` line ffmpeg prints for an input.
pub fn parse_duration(stderr: &str) -> Option<Duration> {
    let line = stderr
        .lines()
        .find(|l| l.trim_start().starts_with("Duration:"))?;
    let value = line.trim_start().strip_prefix("Duration:")?.trim();
    let value = value.split(',').next()?.trim();
    let mut parts = value.split(':');
    let h: u64 = parts.next()?.parse().ok()?;
    let m: u64 = parts.next()?.parse().ok()?;
    let s: f64 = parts.next()?.parse().ok()?;
    Some(Duration::from_secs_f64((h * 3600 + m * 60) as f64 + s))
}

/// The first `WxH` of the first video stream line, the coded picture size.
pub fn parse_size(stderr: &str) -> Option<(u32, u32)> {
    let line = stderr.lines().find(|l| l.contains("Video:"))?;
    line.split([' ', ','])
        .filter_map(|tok| {
            let (w, h) = tok.split_once('x')?;
            Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?))
        })
        .find(|(w, h)| *w >= 16 && *h >= 16)
}
