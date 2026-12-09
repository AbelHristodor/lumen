//! Media explorer messages. The explorer lives in the Program tab.

use image::RgbaImage;
use sda_core::media::Listing;
use sda_core::model::Slide;
use std::path::PathBuf;
use std::sync::Arc;

/// The picture of a file tile.
#[derive(Debug, Clone)]
pub enum Picture {
    /// A decoded picture, a video frame or a rendered first page.
    Image(Arc<RgbaImage>),
    /// The parsed first page of a slide file. Drawn as a scene.
    Slide(Box<Slide>),
    /// No picture. The tile keeps its kind icon.
    Icon,
}

/// The first opening as its worker found it.
#[derive(Debug, Clone)]
pub struct Start {
    /// The saved folder, else its nearest parent, else home.
    pub dir: PathBuf,
    pub home: PathBuf,
    /// The saved folder is gone.
    pub gone: bool,
    pub listing: Result<Listing, String>,
}

#[derive(Debug, Clone)]
pub enum ExplorerMsg {
    /// Open this folder.
    Open(PathBuf),
    Up,
    Refresh,
    /// The start folder and its listing for the folder request `seq`.
    Started(u64, Start),
    /// The listing of the folder request `seq`.
    Listed(u64, Result<Listing, String>),
    /// A click on a file tile.
    Add(PathBuf),
    /// The picture of a tile.
    Pictured(PathBuf, Result<Picture, String>),
}
