//! The Hymnals dialog and the current library of the Present tab.

use crate::app::App;
use crate::msg::{HymnalsMsg, Msg, Tab};
use crate::state::present;
use crate::workers;
use iced::Task;
use sda_core::hymnal::HymnalInfo;
use sda_core::library::{self, Library};
use sda_core::refresh;

/// The Hymnals dialog. The same fields the Bibles dialog keeps.
#[derive(Debug, Default)]
pub struct HymnalsState {
    pub open: bool,
    pub filter: String,
    /// The catalog, loaded when the dialog first opens.
    pub index: Vec<HymnalInfo>,
    /// Code of the hymnal that downloads, or `index` while the catalog loads.
    pub busy: Option<String>,
    pub error: Option<String>,
    /// The catalog has hymnals the dialog has not shown yet. Opening the
    /// dialog clears it.
    pub news: bool,
}

/// Save the library list and rebuild the index.
fn libraries_changed(app: &mut App) -> Task<Msg> {
    app.core.save_cfg();
    app.status.library = app.core.strings.status_indexing.clone();
    workers::reindex(&mut app.core)
}

/// Add a downloaded hymnal. One with the same code is replaced. Hymnals
/// stay ahead of the user folders. A user folder with the name of the
/// hymnal gets a new name, so every library name stays unique. A library
/// with no code is ignored.
fn add_library(app: &mut App, lib: Library) -> Task<Msg> {
    if lib.code.is_none() {
        return Task::none();
    }
    let cfg = &mut app.core.cfg;
    cfg.libraries.retain(|l| l.code != lib.code);
    for at in 0..cfg.libraries.len() {
        let folder = &cfg.libraries[at];
        if folder.code.is_some() || folder.name != lib.name {
            continue;
        }
        let renamed = library::unique_name(&cfg.libraries, &lib.name);
        if cfg.hymnal.as_deref() == Some(cfg.libraries[at].name.as_str()) {
            cfg.hymnal = Some(renamed.clone());
        }
        cfg.libraries[at].name = renamed;
    }
    let libraries = &mut cfg.libraries;
    let at = libraries
        .iter()
        .position(|l| l.code.is_none())
        .unwrap_or(libraries.len());
    libraries.insert(at, lib);
    libraries_changed(app)
}

pub fn update(app: &mut App, msg: HymnalsMsg) -> Task<Msg> {
    let dir = app.core.paths.hymnals_dir.clone();
    let base = app.core.cfg.hymnals_url.clone();
    match msg {
        HymnalsMsg::Pick(name) => {
            let known = app
                .core
                .cfg
                .libraries
                .iter()
                .any(|l| l.enabled && l.name == name);
            if !known {
                return Task::none();
            }
            app.core.cfg.hymnal = Some(name);
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Only(on) => {
            app.core.cfg.hymnal_only = on;
            app.core.save_cfg();
            present::run_search(app);
        }
        HymnalsMsg::Open => {
            app.hymnals.news = false;
            app.tab = Tab::Present;
            app.hymnals.open = true;
            app.hymnals.error = None;
            if app.hymnals.index.is_empty() && app.hymnals.busy.is_none() {
                app.hymnals.busy = Some("index".into());
                return workers::hymnal_index(base, dir);
            }
        }
        HymnalsMsg::Close => close(app),
        HymnalsMsg::News(news) => app.hymnals.news = news,
        HymnalsMsg::Filter(text) => app.hymnals.filter = text,
        HymnalsMsg::Download(code) => {
            // A running sync owns the hymnal folders.
            if app.status.sync_busy {
                return Task::none();
            }
            let info = app.hymnals.index.iter().find(|h| h.code == code).cloned();
            if let (Some(info), None) = (info, &app.hymnals.busy) {
                app.hymnals.error = None;
                app.hymnals.busy = Some(code);
                return workers::hymnal_download(base, info, dir);
            }
        }
        HymnalsMsg::Remove(code) => {
            if app.status.sync_busy || app.hymnals.busy.is_some() {
                return Task::none();
            }
            let libraries = &mut app.core.cfg.libraries;
            let found = libraries
                .iter()
                .position(|l| l.code.as_deref() == Some(code.as_str()));
            if let Some(at) = found {
                let lib = libraries.remove(at);
                refresh::remove(&lib);
                if app.core.cfg.hymnal.as_deref() == Some(lib.name.as_str()) {
                    app.core.cfg.hymnal = None;
                }
                return libraries_changed(app);
            }
        }
        HymnalsMsg::IndexLoaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(mut index) => {
                    // The dialog groups rows by runs of one language.
                    index.sort_by(|a, b| a.language.cmp(&b.language));
                    app.hymnals.index = index;
                }
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Downloaded(r) => {
            app.hymnals.busy = None;
            match r {
                Ok(lib) => return add_library(app, lib),
                Err(e) => app.hymnals.error = Some(e),
            }
        }
        HymnalsMsg::Seeded(r) => {
            // A first run ends here, so the boot sync is over.
            app.status.sync_busy = false;
            match r {
                Ok(Some(lib)) => return add_library(app, lib),
                Ok(None) => {}
                Err(e) => {
                    let reason = sda_core::sync::short_reason(&e);
                    app.status.library = app
                        .core
                        .strings
                        .status_sync_failed_fmt
                        .replace("{}", &reason);
                    app.status.library_error = true;
                    app.status.library_detail = Some(e);
                }
            }
        }
    }
    Task::none()
}

/// Close the dialog and forget its filter.
pub fn close(app: &mut App) {
    app.hymnals.open = false;
    app.hymnals.filter.clear();
}
