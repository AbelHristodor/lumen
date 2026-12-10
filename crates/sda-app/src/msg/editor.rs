//! Messages of the editor window.

use iced::widget::text_editor;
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
}
