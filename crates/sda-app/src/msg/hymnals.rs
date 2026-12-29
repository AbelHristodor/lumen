//! Hymnal messages: the current library, the scope switch and the Hymnals
//! dialog.

use sda_core::accompaniment;
use sda_core::hymnal::HymnalInfo;
use sda_core::library::Library;

#[derive(Debug, Clone)]
pub enum HymnalsMsg {
    /// The current library, by name.
    Pick(String),
    /// The scope switch. True limits search to the current library.
    Only(bool),
    Open,
    Close,
    /// Typed into the filter of the dialog.
    Filter(String),
    /// Download the hymnal with this code.
    Download(String),
    /// Remove the downloaded hymnal with this code.
    Remove(String),
    IndexLoaded(Result<Vec<HymnalInfo>, String>),
    /// The library of the hymnal that finished downloading.
    Downloaded(Result<Library, String>),
    /// What a first run installed. `None` when the catalog has no default
    /// for the app language.
    Seeded(Result<Option<Library>, String>),
    /// True when the catalog lists a hymnal the saved index does not.
    News(bool),
    /// The accompaniments of every hymnal that has them. Replaces the old ones.
    Accompaniments(Vec<accompaniment::Set>),
    /// Bytes written so far by the accompaniment fetch with this number.
    AccompanimentProgress(u64, u64),
    /// The fetch with this number of the file `name` of hymnal `code` ended.
    AccompanimentFetched(u64, String, String, Result<(), String>),
}
