//! Every message the app handles. Workers send one of these when they
//! finish. Tab specific messages live in sub enums owned by the tab files.

pub mod bible;
pub mod downloads;
pub mod editor;
pub mod explorer;
pub mod hymnals;
pub mod present;
pub mod program;
pub mod settings;
pub mod share;
pub mod themes;
pub mod tour;

pub use bible::BibleMsg;
pub use downloads::DownloadsMsg;
pub use editor::EditorMsg;
pub use explorer::ExplorerMsg;
pub use hymnals::HymnalsMsg;
pub use present::PresentMsg;
pub use program::ProgramMsg;
pub use settings::SettingsMsg;
pub use share::ShareMsg;
pub use themes::ThemesMsg;
pub use tour::TourMsg;

use crate::displays::Display;
use iced::{Point, Size, window};
use image::RgbaImage;
use sda_core::i18n::Strings;
use sda_core::search::Searcher;
use sda_core::theme::Background;
use sda_render::FrameSource;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Which `LiveState` a background worker was started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgTarget {
    /// `app.live`, what the projector shows.
    Live,
    /// `app.themes.preview`, the Themes tab player.
    ThemePreview,
}

/// A theme background that needed disk work, ready to install.
#[derive(Debug, Clone)]
pub enum BackgroundAsset {
    /// A running ffmpeg decoder for a video background.
    Video(Arc<FrameSource>),
    /// A decoded image, for image backgrounds and the video fallback.
    Still(PathBuf, Arc<RgbaImage>),
}

/// Carries a value that is not `Clone` through a `Clone` message. Iced
/// buttons require `Message: Clone`, so a worker puts its result in here and
/// `update` takes it out once.
pub struct Handoff<T>(Arc<Mutex<Option<T>>>);

impl<T> Handoff<T> {
    pub fn new(value: T) -> Self {
        Handoff(Arc::new(Mutex::new(Some(value))))
    }

    /// The value, or `None` if it was already taken.
    pub fn take(&self) -> Option<T> {
        self.0.lock().ok().and_then(|mut v| v.take())
    }
}

impl<T> Clone for Handoff<T> {
    fn clone(&self) -> Self {
        Handoff(self.0.clone())
    }
}

impl<T> fmt::Debug for Handoff<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Handoff")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Program,
    Hymns,
    Bible,
    Themes,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [
        Tab::Program,
        Tab::Hymns,
        Tab::Bible,
        Tab::Themes,
        Tab::Settings,
    ];

    /// The tab at position `i`, clamped to the last one.
    pub fn nth(i: usize) -> Tab {
        Tab::ALL[i.min(Tab::ALL.len() - 1)]
    }

    pub fn label(self, s: &Strings) -> &str {
        match self {
            Tab::Program => &s.tab_program,
            Tab::Hymns => &s.tab_hymns,
            Tab::Bible => &s.tab_bible,
            Tab::Themes => &s.tab_themes,
            Tab::Settings => &s.tab_settings,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Msg {
    Tab(Tab),
    Search(String),
    Select(usize),
    MoveSelection(i32),
    PreviewSlide(usize),
    GoLive,
    GoLiveAt(usize),
    /// Open the editor on the selected hymn at this slide. The right click
    /// on a thumbnail and the Edit button.
    EditHymn(usize),
    /// Add what the current tab previews to the program.
    AddToProgram,
    FocusSearch,
    /// Shift, Ctrl, Alt, Cmd state. Updated on every change, captured or not.
    Modifiers(iced::keyboard::Modifiers),
    LiveNext,
    /// Space. Pauses a live video, else the next slide.
    LiveSpace,
    LivePrev,
    LiveBlank,
    LiveJump(usize),
    LiveStop,
    /// The player for the live video slide at this path, or why it failed.
    LiveVideoOpened(PathBuf, Result<Arc<sda_media::Player>, String>),
    /// Esc. Clears the search or selection of the current tab, or closes
    /// its dialog.
    Clear,
    /// Show or hide the shortcut sheet.
    ToggleShortcuts,
    ProjectorToggle,
    ProjectorDisplay(usize),
    /// Make the output preset at this index active.
    ProjectorPreset(usize),
    ProjectorClosed(window::Id),
    /// The close button of a window that has `exit_on_close_request` off.
    CloseRequested(window::Id),
    Tick(Instant),
    /// The index generation the worker was started with, then its result.
    /// A result below `core.index_gen` lost to a newer start and is dropped.
    Indexed(u64, Result<Handoff<Searcher>, String>),
    /// `Ok(None)` means the hymns zip was already current.
    Synced(u64, Result<Option<Handoff<Searcher>>, String>),
    Reindexed(u64, Result<Handoff<Searcher>, String>),
    /// Translated update text, whether a new version was found, and restart,
    /// true when it was installed and a restart starts it.
    UpdateChecked(String, bool, bool),
    /// Start the installed update in place of this process.
    RestartForUpdate,
    ForceSync,
    /// The headless device probe finished. False means no wgpu adapter.
    GpuProbed(bool),
    /// A background worker finished for the theme background it was given.
    BackgroundReady(BgTarget, Background, Result<BackgroundAsset, String>),
    Present(PresentMsg),
    Hymnals(HymnalsMsg),
    Bible(BibleMsg),
    Program(ProgramMsg),
    Downloads(DownloadsMsg),
    Editor(EditorMsg),
    Explorer(ExplorerMsg),
    Themes(ThemesMsg),
    Settings(SettingsMsg),
    Share(ShareMsg),
    Tour(TourMsg),
    DisplaysListed(Vec<Display>),
    FontsListed(Vec<String>),
    WindowMoved(window::Id, Point),
    WindowResized(window::Id, Size),
    /// A file was dropped on this window.
    FileDropped(window::Id, PathBuf),
    /// Files hover over this window, or left it.
    FilesHover(window::Id, bool),
    /// Write the window geometry when `seq` is still the latest change.
    SaveWindow(u64),
    OpenReleases,
    Identify,
    /// Close the Identify windows when `seq` is still the latest Identify.
    IdentifyDone(u64),
}
