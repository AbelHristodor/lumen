//! Messages of the editor window.

use iced::widget::text_editor;
use sda_core::theme::Rgba;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum EditorMsg {
    /// Open the editor for the hymn at `path`, scrolled to `slide`.
    OpenHymn(PathBuf, usize),
    /// A text box changed.
    Edit(usize, text_editor::Action),
    /// A letter button.
    Letter(char),
    Save,
    Saved(Result<(), String>),
    Cancel,
    /// The window asked to close: its close button or the close key.
    CloseAsked,
    /// The answer to a question in the footer.
    Keep,
    Discard,
    SaveAndClose,
    ResetAsk,
    Reset,
    ResetDone(Result<(), String>),
    /// Tab and Shift Tab.
    Focus(bool),
    /// Open the editor for a new text slide with this title.
    NewText(String),
    /// Open the editor for the text point with this item id.
    OpenText(u64),
    TitleEdit(text_editor::Action),
    BodyEdit(text_editor::Action),
    /// Bold the selection, or the whole box with the cursor.
    Bold,
    Color(Rgba),
    /// Remove bold and color.
    Plain,
    LookLive,
    LookTheme(String),
    /// Choose a picture for the background.
    LookPicture,
    PictureChosen(Option<PathBuf>),
}
