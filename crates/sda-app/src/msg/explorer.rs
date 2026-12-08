//! Media explorer messages. The explorer lives in the Program tab.

use image::RgbaImage;
use sda_core::media::Listing;
use sda_core::model::Slide;
use std::path::PathBuf;
use std::sync::Arc;

/// The picture of a file tile.
#[derive(Debug, Clone)]
pub enum Picture {
    Image(Arc<RgbaImage>),
    Slide(Box<Slide>),
}

#[derive(Debug, Clone)]
pub enum ExplorerMsg {
    /// Open this folder.
    Open(PathBuf),
    Up,
    Refresh,
    /// The listing of the folder request `seq`.
    Listed(u64, Result<Listing, String>),
    /// A click on a file tile.
    Add(PathBuf),
    /// The picture of a tile. Task 7.
    Pictured(PathBuf, Result<Picture, String>),
}
