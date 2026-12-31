//! Program tab messages.

use crate::msg::present::Bitmap;
use image::RgbaImage;
use sda_core::bible::Bible;
use sda_core::model::Slide;
use sda_core::program::{Point, Screen};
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
pub enum ProgramMsg {
    /// Open the picker for files to add to the deck.
    Add,
    /// Files and folders to add, from the picker or a drop.
    FilesChosen(Vec<PathBuf>),
    /// Add one point after the selected row.
    AddPoint(Point),
    /// A Bible version the points need, by code, or why it did not load.
    BibleLoaded(String, Result<Arc<Bible>, String>),
    /// Show this page of the selected point. On the live point the live slide follows.
    PreviewPage(usize),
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
    /// Put the last removed point back where it was.
    Undo,
    /// Hide the toast when `seq` is still the latest toast.
    ToastGone(u64),
    /// Empty the deck. The first press asks, the second clears.
    Clear,
    /// Put this item live as its own presentation.
    GoLiveAt(usize),
    /// Open the text point on this row in the editor.
    EditPoint(usize),
    /// The decoded image of the item with this id.
    ImageLoaded(u64, Result<LoadedImage, String>),
    /// The decoded picture of a text look, for the previews.
    PictureLoaded(PathBuf, Result<LoadedImage, String>),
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
    /// Play the accompaniment of the selected hymn point in the music slot.
    PlayAccompaniment,
    /// Put the selected item live.
    GoLive,
    /// What the projector shows while the selected sound point plays. Saved.
    Screen(Screen),
    /// Go live on the next point after the live point.
    NextPoint,
    /// Go live on the point before the live point.
    PrevPoint,
    /// Open or close the program menu.
    MenuToggle,
    /// The menu filter text.
    MenuFilter(String),
    /// Move the menu cursor by rows.
    MenuMove(i32),
    /// Open the program at this index of `programs`.
    Switch(usize),
    /// Create an empty program, open it and start its rename.
    New,
    RenameStart,
    RenameEdit(String),
    /// Keep the edited name. A blank one keeps the old name.
    RenameDone,
    /// Ask before the open program is deleted.
    DeleteAsk,
    DeleteConfirm,
    /// The add box text.
    Query(String),
    /// Add the add box result at this index.
    ResultPick(usize),
    /// A click outside the add box and its results. It closes them and keeps the text.
    ResultsClose,
    /// Make this library, by name, the current hymnal of the add box and the Hymns tab.
    AddHymnal(String),
    /// Move the current hymnal to the next library, wrapping at the end.
    NextHymnal,
    /// Point the missing row at a new file, or find a new hymn or reference for it.
    Locate(usize),
    /// The file picked for the item with this id, `None` when the dialog was closed.
    Located(u64, Option<PathBuf>),
}
