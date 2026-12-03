//! Videos tab messages. Owned by the Videos tab task.

use crate::msg::present::Bitmap;
use image::RgbaImage;
use sda_core::downloader::{DownloadEvent, Probe};
use sda_core::model::Slide;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// A decoded deck image and its row thumbnail.
#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub full: Arc<RgbaImage>,
    pub thumb: Arc<RgbaImage>,
}

#[derive(Debug, Clone)]
pub enum VideosMsg {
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
    /// Open the picker for files to add to the deck.
    Add,
    /// Files and folders to add, from the picker or a drop.
    FilesChosen(Vec<PathBuf>),
    Select(usize),
    /// The left button went down on a row. Selects it and starts a drag.
    Press(usize),
    /// The pointer entered a row. Moves the dragged item there.
    Enter(usize),
    /// The left button came up anywhere. Ends a drag.
    Release,
    /// Esc. Ends a drag and restores the order from before the press.
    CancelDrag,
    /// Move the selection by rows, the Up and Down keys.
    MoveSelection(i32),
    /// Move the selected item by rows.
    MoveSelected(i32),
    Remove(usize),
    RemoveSelected,
    /// Empty the deck. The first press asks, the second clears.
    Clear,
    /// Send the deck live starting at this item.
    PresentFrom(usize),
    /// The decoded image of the item with this id.
    ImageLoaded(u64, Result<LoadedImage, String>),
    /// Duration and one frame of the video with this id. A sound has no frame.
    VideoProbed(u64, Result<(Duration, Option<Arc<RgbaImage>>), String>),
    /// The parsed pages of the pptx with this id.
    PptxParsed(u64, Result<Vec<Slide>, String>),
    /// The rendered pages of the pptx with this id, one bitmap per page.
    PptxRendered(u64, Result<Vec<Bitmap>, String>),
    /// The player for the picked file, or why it could not open.
    Opened(Result<Arc<sda_media::Player>, String>),
    /// The music player for the sound row with this id, or why it could not open.
    MusicOpened(u64, Result<Arc<sda_media::Player>, String>),
    /// Play or pause the preview player, which is the live one once presented.
    Toggle,
    /// The seek slider moved. Only stored, the seek waits for release.
    Scrub(f32),
    /// Seek to a position in seconds, on slider release.
    Seek(f32),
    /// Step by seconds, the arrows and the step buttons.
    Step(i64),
    Volume(f32),
    /// Play or pause the music. Play pauses a playing video.
    MusicToggle,
    /// The music seek bar moved. Only stored, the seek waits for release.
    MusicScrub(f32),
    /// Seek the music to a position in seconds, on release.
    MusicSeek(f32),
    /// The slow refresh while the music plays. Checks the end.
    MusicTick,
    /// Unload the music. The sound stops and its row stays in the deck.
    MusicClose,
    /// Send the deck live starting at the selected item.
    Present,
}
