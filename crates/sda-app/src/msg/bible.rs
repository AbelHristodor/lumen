//! Bible tab messages. Owned by the Bible tab task.

use sda_core::bible::{Bible, Reference, VersionInfo};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub enum BibleMsg {
    /// The tab body came into view. Loads the saved version once.
    Opened,
    /// Typed into the one bar. A reference in Ref mode, a query in Text mode.
    Input(String),
    /// Enter in the bar. In Text mode jumps to the first result.
    Submit,
    TextMode(bool),
    /// Which packed slide the preview pane shows.
    PreviewSlide(usize),
    /// Move the preview one slide back or forward, clamped.
    PreviewStep(i32),
    /// Typed into the filter of the Bibles dialog.
    ManageFilter(String),
    /// A search result was picked.
    Jump(Reference),
    Version(String),
    Book(usize),
    Chapter(u32),
    /// Mouse down on a verse row. Toggles it, or with Shift selects from
    /// the anchor to it. A plain press in the live chapter waits for its release.
    Press(u32),
    /// The pointer entered a verse row. Extends a drag.
    Enter(u32),
    /// The pointer left a verse row.
    Exit(u32),
    /// Mouse up anywhere on the list. Ends a drag. Ends a plain press in the
    /// live chapter by showing its verse.
    Release,
    ClearSelection,
    Present,
    /// A verse history row was picked, by index into `core.verse_history`.
    OpenHistory(usize),
    /// The trash button of the History card. Asks before the clear.
    HistoryClearAsk,
    /// Empty the verse history and its file.
    HistoryClearConfirm,
    HistoryClearCancel,
    ManageOpen,
    ManageClose,
    Download(String),
    Remove(String),
    IndexLoaded(Result<Vec<VersionInfo>, String>),
    /// The code of the version that finished downloading.
    Downloaded(Result<String, String>),
    /// The code the load was started for and its result. Dropped when the
    /// user picked another version while it loaded.
    Loaded(String, Result<Arc<Bible>, String>),
    /// Show one more installed version next to the main one.
    AddVersion(String),
    /// An extra version finished loading. Dropped when it was removed
    /// meanwhile.
    ExtraLoaded(String, Result<Arc<Bible>, String>),
    RemoveVersion(String),
    /// What joins the versions of one verse. `None` is a new line.
    Separator(Option<String>),
}
