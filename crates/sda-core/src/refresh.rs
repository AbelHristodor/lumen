//! Library-loading pipeline shared by app boot, force sync and folder edits:
//! keep the built-in library current, index every enabled library, maintain
//! the on-disk cache.

use crate::hymnal::{self, HymnalInfo};
use crate::index::{load_cache, refresh_index, save_cache};
use crate::library::{
    default_library, default_library_dir, hymns_stamp_path, index_cache_path, legacy_clone_dir,
    Config, Library,
};
use crate::model::Hymn;
use crate::sync::{sync_file, sync_hymns, SyncOutcome};
use log::{debug, info, warn};
use std::path::{Path, PathBuf};

/// Delete the built-in library folder, its ETag stamp and the index cache.
/// Missing paths are not an error.
pub fn force_clean_paths(
    hymns_dir: Option<&Path>,
    stamp: Option<&Path>,
    cache_file: Option<&Path>,
) -> anyhow::Result<()> {
    if let Some(dir) = hymns_dir.filter(|d| d.exists()) {
        info!("force_clean: removing {}", dir.display());
        std::fs::remove_dir_all(dir)?;
    }
    for file in [stamp, cache_file]
        .into_iter()
        .flatten()
        .filter(|f| f.exists())
    {
        info!("force_clean: removing {}", file.display());
        std::fs::remove_file(file)?;
    }
    Ok(())
}

/// Force-clean using the standard app directories.
pub fn force_clean() -> anyhow::Result<()> {
    force_clean_paths(
        default_library_dir().as_deref(),
        hymns_stamp_path().as_deref(),
        index_cache_path().as_deref(),
    )
}

/// Make sure `cfg` carries the built-in library at its current location. Adds
/// the entry when absent and repairs the path of one left by an older version
/// that pointed into the git clone. Returns false if no data dir is available.
pub fn register_default_library(cfg: &mut Config) -> bool {
    let Some(default) = default_library() else {
        warn!("could not determine default library dir");
        return false;
    };
    match cfg.libraries.iter_mut().find(|l| l.managed_by_git) {
        Some(managed) => {
            if managed.path != default.path {
                debug!(
                    "repairing default library path {} -> {}",
                    managed.path, default.path
                );
                managed.path = default.path;
                managed.name = default.name;
            }
        }
        None => {
            debug!("registering default library at {}", default.path);
            cfg.libraries.push(default);
        }
    }
    true
}

/// Download the hymns zip if its ETag changed. Network step: keep it off the
/// UI thread. Returns `None` when no data dir exists and `Some(Err)` with the
/// failure text when the sync fails.
pub fn sync_default(cfg: &Config) -> Option<Result<SyncOutcome, String>> {
    let dir = default_library_dir()?;
    let stamp = hymns_stamp_path()?;
    info!("syncing hymns from {} -> {}", cfg.hymns_url, dir.display());
    match sync_hymns(&cfg.hymns_url, &dir, &stamp) {
        Ok(outcome) => {
            info!("sync ok: {outcome:?}");
            if outcome == SyncOutcome::Downloaded {
                if let Some(old) = legacy_clone_dir().filter(|p| p.exists()) {
                    info!("removing legacy clone {}", old.display());
                    let _ = std::fs::remove_dir_all(old);
                }
            }
            Some(Ok(outcome))
        }
        Err(e) => {
            warn!("hymns sync failed: {e:#}");
            Some(Err(format!("{e:#}")))
        }
    }
}

/// Index from disk only. Use on boot for instant search; follow with
/// [`sync_default`] and re-index when it reports a download.
pub fn load_local(mut cfg: Config) -> Vec<Hymn> {
    register_default_library(&mut cfg);
    index_enabled(&cfg, false)
}

/// True once the built-in library has been downloaded at least once.
pub fn default_library_present() -> bool {
    default_library_dir().is_some_and(|d| d.is_dir())
}

/// Sync, then index every enabled library. `force` ignores the cache. Use for
/// first run and force sync, not the fast boot path.
pub fn load_library(mut cfg: Config, force: bool) -> Vec<Hymn> {
    let _ = sync_default(&cfg);
    register_default_library(&mut cfg);
    index_enabled(&cfg, force)
}

/// Index every enabled library, with the standard cache file.
pub fn index_enabled(cfg: &Config, force: bool) -> Vec<Hymn> {
    index_with_cache(cfg, force, index_cache_path().as_deref())
}

/// Index every enabled library. `force` ignores the cache at `cache`.
pub fn index_with_cache(cfg: &Config, force: bool, cache: Option<&Path>) -> Vec<Hymn> {
    let cached = if force {
        Vec::new()
    } else {
        cache.and_then(load_cache).unwrap_or_default()
    };
    debug!("loaded {} cached entries (force={force})", cached.len());

    let mut entries = Vec::new();
    for lib in cfg.libraries.iter().filter(|l| l.enabled) {
        let before = entries.len();
        entries.extend(refresh_index(Path::new(&lib.path), &lib.name, &cached));
        info!(
            "indexed '{}' at {} -> {} hymns",
            lib.name,
            lib.path,
            entries.len() - before
        );
    }
    let any_enabled = cfg.libraries.iter().any(|l| l.enabled);
    if entries.is_empty() && !force && any_enabled {
        warn!(
            "no entries indexed; falling back to {} cached",
            cached.len()
        );
        entries = cached;
    }
    info!("total {} hymns indexed", entries.len());

    if let Some(p) = cache {
        if let Err(e) = save_cache(p, &entries) {
            warn!("failed to write index cache: {e}");
        }
    }
    entries
}

/// The folder of a downloaded hymnal. `None` for a user folder, and for
/// an entry whose code is not safe or whose path does not end in its
/// code. Such an entry was edited by hand and is never synced or deleted.
fn hymnal_dir(lib: &Library) -> Option<&Path> {
    let code = lib.code.as_deref().filter(|c| hymnal::safe_code(c))?;
    let dir = Path::new(&lib.path);
    (dir.file_name()? == code).then_some(dir)
}

/// The ETag stamp of a hymnal folder sits next to it.
fn stamp(dir: &Path) -> PathBuf {
    dir.with_extension("etag")
}

/// Download the catalog index when it changed and parse it. A copy stays
/// in `hymnals_dir`.
pub fn fetch_index(base: &str, hymnals_dir: &Path) -> anyhow::Result<Vec<HymnalInfo>> {
    let dest = hymnals_dir.join("index.json");
    sync_file(
        &hymnal::index_url(base),
        &dest,
        &hymnals_dir.join("index.json.etag"),
    )?;
    hymnal::parse_index(&std::fs::read_to_string(&dest)?)
}

/// Download one hymnal into `hymnals_dir` and return its library entry.
pub fn install(base: &str, info: &HymnalInfo, hymnals_dir: &Path) -> anyhow::Result<Library> {
    let lib = hymnal::library(info, hymnals_dir);
    let dir = Path::new(&lib.path);
    sync_hymns(&hymnal::zip_url(base, &info.code), dir, &stamp(dir))?;
    Ok(lib)
}

/// Delete the folder and the stamp of a downloaded hymnal. A library with
/// no code is a user folder and is left alone.
pub fn remove(lib: &Library) {
    let Some(dir) = hymnal_dir(lib) else {
        return;
    };
    if let Err(e) = std::fs::remove_dir_all(dir) {
        if e.kind() != std::io::ErrorKind::NotFound {
            warn!("could not remove {}: {e}", dir.display());
        }
    }
    let _ = std::fs::remove_file(stamp(dir));
}

/// Bring every downloaded hymnal up to date. One failure does not stop the
/// others. Returns whether any hymnal changed on disk, and the first error.
pub fn sync_installed(cfg: &Config) -> (SyncOutcome, Option<String>) {
    let mut outcome = SyncOutcome::Unchanged;
    let mut failed = None;
    for lib in &cfg.libraries {
        let Some(dir) = hymnal_dir(lib) else {
            if lib.code.is_some() {
                warn!(
                    "library {} is skipped, its path does not end in its code",
                    lib.name
                );
            }
            continue;
        };
        let code = lib.code.as_deref().unwrap_or_default();
        match sync_hymns(&hymnal::zip_url(&cfg.hymnals_url, code), dir, &stamp(dir)) {
            Ok(SyncOutcome::Downloaded) => outcome = SyncOutcome::Downloaded,
            Ok(SyncOutcome::Unchanged) => {}
            Err(e) => {
                warn!("sync of {code} failed: {e:#}");
                failed.get_or_insert(format!("{e:#}"));
            }
        }
    }
    (outcome, failed)
}

/// What a first run installs: the catalog default for the language code
/// `lang`, or nothing when there is none. On success `hymnals_dir` exists,
/// which marks the first run as over, with or without a default. On any
/// failure the index files and the empty folder are removed, so the next
/// boot tries again. A folder that existed before the call is left as it
/// was.
pub fn first_run(base: &str, lang: &str, hymnals_dir: &Path) -> anyhow::Result<Option<Library>> {
    let existed = hymnals_dir.exists();
    let result = first_run_step(base, lang, hymnals_dir);
    if result.is_err() && !existed {
        let _ = std::fs::remove_file(hymnals_dir.join("index.json"));
        let _ = std::fs::remove_file(hymnals_dir.join("index.json.etag"));
        let _ = std::fs::remove_dir(hymnals_dir);
    }
    result
}

fn first_run_step(base: &str, lang: &str, hymnals_dir: &Path) -> anyhow::Result<Option<Library>> {
    let index = fetch_index(base, hymnals_dir)?;
    match hymnal::default_for(&index, lang) {
        Some(info) => install(base, info, hymnals_dir).map(Some),
        None => Ok(None),
    }
}

/// Delete every downloaded hymnal and the search index cache. User folders
/// stay.
pub fn force_clean_installed(cfg: &Config, cache_file: Option<&Path>) {
    for lib in &cfg.libraries {
        remove(lib);
    }
    if let Some(cache) = cache_file {
        let _ = std::fs::remove_file(cache);
    }
}
