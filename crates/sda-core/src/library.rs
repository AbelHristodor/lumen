use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn full_volume() -> f32 {
    1.0
}

/// Base address of the hymnal catalog. The index is `hymnals.json` under
/// it and a hymnal is `<code>.zip`.
pub const DEFAULT_HYMNALS_URL: &str =
    "https://github.com/AbelHristodor/lumen-assets/releases/download/catalog";

fn default_hymnals_url() -> String {
    DEFAULT_HYMNALS_URL.to_string()
}

/// Base address of the Bible library. The index is `index.json` under it
/// and a version is `<code>.zip`.
pub const DEFAULT_BIBLES_URL: &str =
    "https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles";

fn default_bibles_url() -> String {
    DEFAULT_BIBLES_URL.to_string()
}

/// Base address of the accompaniments. The files of one hymnal are under
/// `audio-<code>` with its `index.json`.
pub const DEFAULT_ACCOMPANIMENTS_URL: &str =
    "https://github.com/AbelHristodor/lumen-assets/releases/download";

fn default_accompaniments_url() -> String {
    DEFAULT_ACCOMPANIMENTS_URL.to_string()
}

/// The default of 2.4.0, when the catalog shipped with the app releases. A
/// config that saved it moves to the new default.
const OLD_HYMNALS_URL: &str = "https://github.com/AbelHristodor/lumen/releases/latest/download";

/// One library: a hymnal downloaded from the catalog or a folder the user
/// added.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Library {
    /// Unique among the libraries. A `Hymn` names its library by this.
    pub name: String,
    pub path: String,
    pub enabled: bool,
    /// True for a hymnal the app downloaded and keeps current.
    #[serde(default)]
    pub managed_by_git: bool,
    /// Catalog code of a downloaded hymnal such as `ro_ic`. A user folder
    /// has none.
    #[serde(default)]
    pub code: Option<String>,
    /// Language name for people, from the catalog.
    #[serde(default)]
    pub language: Option<String>,
    /// Short label for a result row, from the catalog.
    #[serde(default)]
    pub abbreviation: Option<String>,
}

/// One screen of an output preset, found again by name and place.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ScreenRef {
    pub name: String,
    /// X, y, width and height in logical points.
    pub rect: (i32, i32, u32, u32),
}

/// A saved set of screens the projector shows on together.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OutputPreset {
    pub name: String,
    pub screens: Vec<ScreenRef>,
}

/// Persisted application configuration.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Config {
    /// Base address of the hymnal catalog. Keys that older versions wrote
    /// are ignored when a config loads.
    #[serde(default = "default_hymnals_url")]
    pub hymnals_url: String,
    /// Base address of the Bible library.
    #[serde(default = "default_bibles_url")]
    pub bibles_url: String,
    /// Base address of the accompaniments.
    #[serde(default = "default_accompaniments_url")]
    pub accompaniments_url: String,
    pub libraries: Vec<Library>,
    /// Name of the current library. `None` means the first hymnal.
    #[serde(default)]
    pub hymnal: Option<String>,
    /// True limits search to the current library.
    #[serde(default)]
    pub hymnal_only: bool,
    /// User's chosen download folder. `None` => OS Downloads directory.
    #[serde(default)]
    pub download_dir: Option<String>,
    /// Selected UI language code ("en"/"it"/"ro"). `None` => not yet chosen
    /// (detect from OS locale on first run).
    #[serde(default)]
    pub language: Option<String>,
    /// Name of the active projection theme. `None` => built-in Default.
    #[serde(default)]
    pub active_theme: Option<String>,
    /// Index of the last-used output display. `None` => auto-pick.
    #[serde(default)]
    pub output_display: Option<i32>,
    /// Saved output presets.
    #[serde(default)]
    pub output_presets: Vec<OutputPreset>,
    /// Index into `output_presets` of the chosen preset. `None` => no preset.
    #[serde(default)]
    pub output_preset: Option<usize>,
    /// Id of the chosen Bible translation. `None` => none picked yet.
    #[serde(default)]
    pub bible_version: Option<String>,
    /// Codes of the extra Bible versions shown with the main one, at most two.
    #[serde(default)]
    pub bible_extra: Vec<String>,
    /// The separator between versions on one slide. `None` => a new line.
    #[serde(default)]
    pub bible_separator: Option<String>,
    /// Folder the Videos tab lists. `None` => the download folder.
    #[serde(default)]
    pub video_dir: Option<String>,
    /// Playback volume, 0.0 to 1.0.
    #[serde(default = "full_volume")]
    pub video_volume: f32,
    /// Code of the operator window palette. `None` => the app default.
    #[serde(default)]
    pub app_theme: Option<String>,
    /// Id of the open program. `None` => no program open.
    #[serde(default)]
    pub program: Option<String>,
    /// Last folder of the media explorer. `None` => the home folder.
    #[serde(default)]
    pub media_dir: Option<String>,
    /// True once the tour opened on its own at a first start.
    #[serde(default)]
    pub tour_seen: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            hymnals_url: default_hymnals_url(),
            bibles_url: default_bibles_url(),
            accompaniments_url: default_accompaniments_url(),
            libraries: Vec::new(),
            hymnal: None,
            hymnal_only: false,
            download_dir: None,
            language: None,
            active_theme: None,
            output_display: None,
            output_presets: Vec::new(),
            output_preset: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            program: None,
            media_dir: None,
            tour_seen: false,
        }
    }
}

impl Config {
    pub fn to_toml(&self) -> anyhow::Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    pub fn from_toml(text: &str) -> anyhow::Result<Config> {
        let mut cfg: Config = toml::from_str(text)?;
        if cfg.hymnals_url == OLD_HYMNALS_URL {
            cfg.hymnals_url = default_hymnals_url();
        }
        // A hand edited index past the list would turn active once presets are added.
        if cfg
            .output_preset
            .is_some_and(|i| i >= cfg.output_presets.len())
        {
            cfg.output_preset = None;
        }
        Ok(cfg)
    }

    /// Load config from `path`, or return the default if it doesn't exist.
    pub fn load(path: &Path) -> anyhow::Result<Config> {
        match std::fs::read_to_string(path) {
            Ok(text) => Config::from_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, self.to_toml()?)?;
        Ok(())
    }
}

fn dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("org", "hymnal", "HymnFinder")
}

pub fn config_path() -> Option<PathBuf> {
    dirs().map(|d| d.config_dir().join("config.toml"))
}

/// Folder that holds one sub folder per downloaded hymnal.
pub fn hymnals_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("hymnals"))
}

/// Folder of the local fixes of hymn texts. Sync never touches it.
pub fn edits_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("edits"))
}

/// Folder of the accompaniments, one sub folder per hymnal code. It is not
/// under the hymnals folder, so a sync never touches it.
pub fn accompaniments_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("accompaniments"))
}

pub fn index_cache_path() -> Option<PathBuf> {
    dirs().map(|d| d.cache_dir().join("index.bin"))
}

pub fn tools_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("tools"))
}

pub fn themes_dir() -> Option<PathBuf> {
    dirs().map(|d| d.config_dir().join("themes"))
}

/// Folder holding downloaded Bible translations.
pub fn bibles_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("bibles"))
}

/// One JSON file per saved program.
pub fn programs_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("programs"))
}

/// Recently opened hymns.
pub fn history_path() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("history.json"))
}

pub fn verse_history_path() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("verse_history.json"))
}

/// Record of finished video downloads.
pub fn downloads_path() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("downloads.json"))
}

/// Per hymn user overrides.
pub fn overrides_path() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("overrides.json"))
}

/// Saved main window geometry.
pub fn window_path() -> Option<PathBuf> {
    dirs().map(|d| d.data_dir().join("window.json"))
}

/// Rendered slide images for hymns shown as is.
pub fn asis_cache_dir() -> Option<PathBuf> {
    dirs().map(|d| d.cache_dir().join("asis"))
}

/// Rotating application log files. Local data, so Windows does not roam it.
pub fn log_dir() -> Option<PathBuf> {
    dirs().map(|d| d.data_local_dir().join("logs"))
}

/// The home folder of the user, else the current folder.
pub fn home_dir() -> PathBuf {
    directories::UserDirs::new()
        .map(|u| u.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The configured download directory, else the OS Downloads folder, else home.
pub fn downloads_dir(cfg: &Config) -> PathBuf {
    if let Some(d) = &cfg.download_dir {
        return PathBuf::from(d);
    }
    directories::UserDirs::new()
        .and_then(|u| {
            u.download_dir()
                .map(Path::to_path_buf)
                .or_else(|| Some(u.home_dir().to_path_buf()))
        })
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Whether a library folder is currently reachable on disk. Used for the
/// Settings "unavailable" marker; an unreachable folder is simply skipped at
/// index time (the crawl yields nothing) rather than being an error.
pub fn library_available(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// Set the `enabled` flag of the library whose `path` matches. Works on any
/// library, a downloaded hymnal too. Does nothing if no library has that
/// path.
pub fn set_library_enabled(cfg: &mut Config, path: &str, enabled: bool) {
    for lib in cfg.libraries.iter_mut() {
        if lib.path == path {
            lib.enabled = enabled;
        }
    }
}

/// The library the Present tab browses: the enabled one named by
/// `cfg.hymnal`, else the first enabled hymnal, else the first enabled
/// folder.
pub fn current(cfg: &Config) -> Option<&Library> {
    let enabled = || cfg.libraries.iter().filter(|l| l.enabled);
    let picked = cfg
        .hymnal
        .as_deref()
        .and_then(|name| enabled().find(|l| l.name == name));
    picked
        .or_else(|| enabled().find(|l| l.code.is_some()))
        .or_else(|| enabled().next())
}

/// Canonicalize `path` to an absolute, symlink-resolved form for stable
/// comparison; falls back to the input as-is if canonicalization fails (e.g.
/// the folder is on an unmounted drive).
fn canonical_string(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

/// Add a user folder as a `Library`. The display name is the folder's last
/// path component (falling back to the full path). `managed_by_git = false`,
/// `enabled = true`. The stored path is the canonicalized form. Returns `Err`
/// if the folder is already present (compared canonically) or does not exist.
pub fn add_user_library(cfg: &mut Config, path: &Path) -> anyhow::Result<()> {
    if !path.is_dir() {
        anyhow::bail!("not a folder: {}", path.display());
    }
    let canon = canonical_string(path);
    let exists = cfg
        .libraries
        .iter()
        .any(|l| canonical_string(Path::new(&l.path)) == canon);
    if exists {
        anyhow::bail!("folder already added");
    }
    // Derive the display name from the canonical path so a messy input (e.g.
    // ".../Dup/./..") or a Windows `\\?\`-prefixed path doesn't yield a weird
    // name like "." or the verbatim prefix.
    let name = Path::new(&canon)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| canon.clone());
    let name = unique_name(&cfg.libraries, &name);
    cfg.libraries.push(Library {
        name,
        path: canon,
        enabled: true,
        managed_by_git: false,
        ..Library::default()
    });
    Ok(())
}

/// `name`, or `name 2`, `name 3` and so on when a library already has it.
pub fn unique_name(libraries: &[Library], name: &str) -> String {
    let taken = |n: &str| libraries.iter().any(|l| l.name == n);
    if !taken(name) {
        return name.to_string();
    }
    (2..)
        .map(|i| format!("{name} {i}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_string())
}

/// Remove the library whose `path` matches. Refuses to remove a
/// `managed_by_git` entry. A downloaded hymnal goes through the Hymnals
/// dialog. Does nothing if no matching removable library is found.
pub fn remove_user_library(cfg: &mut Config, path: &str) {
    cfg.libraries.retain(|l| l.managed_by_git || l.path != path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_persists_output_presets() {
        let cfg = Config {
            output_presets: vec![OutputPreset {
                name: "Both walls".into(),
                screens: vec![
                    ScreenRef {
                        name: "BenQ".into(),
                        rect: (1440, 0, 1920, 1080),
                    },
                    ScreenRef {
                        name: "BenQ".into(),
                        rect: (-1920, -40, 1920, 1080),
                    },
                ],
            }],
            output_preset: Some(0),
            output_display: Some(1),
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn config_drops_a_preset_index_past_the_list() {
        let back = Config::from_toml("libraries = []\noutput_preset = 3\n").unwrap();
        assert_eq!(back.output_preset, None);
        let cfg = Config {
            output_presets: vec![OutputPreset {
                name: "Hall".into(),
                screens: vec![],
            }],
            output_preset: Some(0),
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back.output_preset, Some(0));
    }

    #[test]
    fn config_without_output_presets_loads_empty() {
        let back = Config::from_toml("libraries = []\noutput_display = 1\n").unwrap();
        assert!(back.output_presets.is_empty());
        assert_eq!(back.output_preset, None);
        assert_eq!(back.output_display, Some(1));
    }

    #[test]
    fn config_toml_round_trips() {
        let cfg = Config {
            libraries: vec![
                Library {
                    name: "Imnuri".into(),
                    path: "/data/imnuri".into(),
                    enabled: true,
                    managed_by_git: true,
                    ..Library::default()
                },
                Library {
                    name: "MyHymns".into(),
                    path: "/tmp/myhymns".into(),
                    enabled: true,
                    managed_by_git: false,
                    ..Library::default()
                },
            ],
            download_dir: None,
            language: None,
            active_theme: None,
            output_display: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        let text = cfg.to_toml().unwrap();
        let back = Config::from_toml(&text).unwrap();
        assert_eq!(back.libraries.len(), 2);
        assert_eq!(back.libraries[0].name, "Imnuri");
        assert!(back.libraries[0].managed_by_git);
        assert!(back
            .libraries
            .iter()
            .any(|l| !l.managed_by_git && l.name == "MyHymns"));
    }

    #[test]
    fn old_config_with_git_url_still_parses() {
        let cfg =
            Config::from_toml("default_repo_url = \"https://example.com/x.git\"\nlibraries = []\n")
                .unwrap();
        assert_eq!(cfg.hymnals_url, DEFAULT_HYMNALS_URL);
    }

    #[test]
    fn config_persists_download_dir() {
        let cfg = Config {
            libraries: vec![],
            download_dir: Some("/home/user/Videos".into()),
            language: None,
            active_theme: None,
            output_display: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back.download_dir, Some("/home/user/Videos".into()));
    }

    #[test]
    fn config_persists_language() {
        let cfg = Config {
            libraries: vec![],
            download_dir: None,
            language: Some("ro".into()),
            active_theme: Some("Sunset".into()),
            output_display: Some(2),
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back.language, Some("ro".into()));
        assert_eq!(back.active_theme, Some("Sunset".into()));
        assert_eq!(back.output_display, Some(2));
    }

    #[test]
    fn config_download_dir_defaults_to_none() {
        let cfg = Config::default();
        assert_eq!(cfg.download_dir, None);
    }

    #[test]
    fn library_available_true_for_existing_dir() {
        let dir = tempfile::tempdir().unwrap();
        assert!(library_available(&dir.path().to_string_lossy()));
    }

    #[test]
    fn library_available_false_for_missing_dir() {
        assert!(!library_available("/no/such/path/hopefully/12345"));
    }

    #[test]
    fn set_library_enabled_flips_flag() {
        let mut cfg = Config {
            libraries: vec![Library {
                name: "U".into(),
                path: "/tmp/u".into(),
                enabled: true,
                managed_by_git: false,
                ..Library::default()
            }],
            download_dir: None,
            language: None,
            active_theme: None,
            output_display: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        set_library_enabled(&mut cfg, "/tmp/u", false);
        assert!(!cfg.libraries[0].enabled);
        set_library_enabled(&mut cfg, "/tmp/u", true);
        assert!(cfg.libraries[0].enabled);
    }

    #[test]
    fn set_library_enabled_can_disable_default() {
        let mut cfg = Config {
            libraries: vec![Library {
                name: "Default".into(),
                path: "/data/default".into(),
                enabled: true,
                managed_by_git: true,
                ..Library::default()
            }],
            download_dir: None,
            language: None,
            active_theme: None,
            output_display: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        set_library_enabled(&mut cfg, "/data/default", false);
        assert!(!cfg.libraries[0].enabled);
    }

    #[test]
    fn add_user_library_uses_folder_name_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("MyHymns");
        std::fs::create_dir(&sub).unwrap();
        let mut cfg = Config::default();
        add_user_library(&mut cfg, &sub).unwrap();
        assert_eq!(cfg.libraries.len(), 1);
        let lib = &cfg.libraries[0];
        assert_eq!(lib.name, "MyHymns");
        assert!(lib.enabled);
        assert!(!lib.managed_by_git);
    }

    #[test]
    fn add_user_library_rejects_duplicate_path() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("Dup");
        std::fs::create_dir(&sub).unwrap();
        let mut cfg = Config::default();
        add_user_library(&mut cfg, &sub).unwrap();
        let messy = sub.join(".").join("..").join("Dup");
        assert!(add_user_library(&mut cfg, &messy).is_err());
        assert_eq!(cfg.libraries.len(), 1);
    }

    #[test]
    fn add_user_library_rejects_non_directory() {
        let mut cfg = Config::default();
        assert!(add_user_library(&mut cfg, Path::new("/no/such/dir/xyz")).is_err());
        assert!(cfg.libraries.is_empty());
    }

    #[test]
    fn config_without_bible_version_parses() {
        let cfg = Config::from_toml("libraries = []\n").unwrap();
        assert_eq!(cfg.bible_version, None);
    }

    #[test]
    fn bible_version_round_trips() {
        let cfg = Config {
            bible_version: Some("kjv".into()),
            video_dir: None,
            video_volume: 1.0,
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back.bible_version, Some("kjv".into()));
    }

    #[test]
    fn fresh_config_separates_versions_by_a_new_line() {
        let cfg = Config::default();
        assert!(cfg.bible_extra.is_empty());
        assert_eq!(cfg.bible_separator, None);
    }

    #[test]
    fn config_without_bible_extras_parses() {
        let cfg = Config::from_toml("libraries = []\nbible_version = \"kjv\"\n").unwrap();
        assert!(cfg.bible_extra.is_empty());
        assert_eq!(cfg.bible_separator, None);
    }

    #[test]
    fn bible_extras_round_trip() {
        let cfg = Config {
            bible_extra: vec!["ro_cornilescu".into(), "it_diodati".into()],
            bible_separator: Some("~".into()),
            ..Config::default()
        };
        let back = Config::from_toml(&cfg.to_toml().unwrap()).unwrap();
        assert_eq!(back.bible_extra, ["ro_cornilescu", "it_diodati"]);
        assert_eq!(back.bible_separator, Some("~".into()));
    }

    #[test]
    fn remove_user_library_removes_user_but_not_default() {
        let mut cfg = Config {
            libraries: vec![
                Library {
                    name: "Default".into(),
                    path: "/data/default".into(),
                    enabled: true,
                    managed_by_git: true,
                    ..Library::default()
                },
                Library {
                    name: "Mine".into(),
                    path: "/tmp/mine".into(),
                    enabled: true,
                    managed_by_git: false,
                    ..Library::default()
                },
            ],
            download_dir: None,
            language: None,
            active_theme: None,
            output_display: None,
            bible_version: None,
            bible_extra: Vec::new(),
            bible_separator: None,
            video_dir: None,
            video_volume: 1.0,
            app_theme: None,
            ..Config::default()
        };
        remove_user_library(&mut cfg, "/tmp/mine");
        assert_eq!(cfg.libraries.len(), 1);
        remove_user_library(&mut cfg, "/data/default");
        assert_eq!(cfg.libraries.len(), 1);
        assert!(cfg.libraries[0].managed_by_git);
    }

    fn lib(name: &str, code: Option<&str>, enabled: bool) -> Library {
        Library {
            name: name.into(),
            path: format!("/x/{name}"),
            enabled,
            code: code.map(str::to_string),
            ..Library::default()
        }
    }

    #[test]
    fn current_follows_the_pick_then_falls_back() {
        let mut cfg = Config {
            libraries: vec![
                lib("Folder", None, true),
                lib("Off", Some("xx_off"), false),
                lib("Hymnal", Some("ro_ic"), true),
            ],
            ..Config::default()
        };
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.hymnal = Some("Folder".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Folder"));
        cfg.hymnal = Some("Off".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.hymnal = Some("Gone".into());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Hymnal"));
        cfg.libraries.retain(|l| l.code.is_none());
        assert_eq!(current(&cfg).map(|l| l.name.as_str()), Some("Folder"));
        cfg.libraries.clear();
        assert_eq!(current(&cfg), None);
    }

    #[test]
    fn a_second_folder_of_the_same_name_gets_a_new_name() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b, c) = (
            tmp.path().join("a/Songs"),
            tmp.path().join("b/Songs"),
            tmp.path().join("c/Songs"),
        );
        for dir in [&a, &b, &c] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let mut cfg = Config::default();
        add_user_library(&mut cfg, &a).unwrap();
        add_user_library(&mut cfg, &b).unwrap();
        add_user_library(&mut cfg, &c).unwrap();
        let names: Vec<&str> = cfg.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["Songs", "Songs 2", "Songs 3"]);
    }

    #[test]
    fn an_old_config_loads_and_new_fields_round_trip() {
        let old = "hymns_url = \"https://example.com/hymns.zip\"\n\n[[libraries]]\nname = \"Imnuri\"\npath = \"/data/hymns\"\nenabled = true\nmanaged_by_git = true\n";
        let cfg = Config::from_toml(old).unwrap();
        assert_eq!(cfg.hymnals_url, DEFAULT_HYMNALS_URL);
        assert_eq!(cfg.hymnal, None);
        assert!(!cfg.hymnal_only);
        assert_eq!(cfg.libraries[0].code, None);

        let new = Config {
            hymnal: Some("Imnuri".into()),
            hymnal_only: true,
            libraries: vec![lib("Imnuri", Some("ro_ic"), true)],
            ..Config::default()
        };
        assert_eq!(Config::from_toml(&new.to_toml().unwrap()).unwrap(), new);
    }

    #[test]
    fn default_config_points_at_the_release_catalog() {
        assert_eq!(
            crate::hymnal::index_url(&Config::default().hymnals_url),
            "https://github.com/AbelHristodor/lumen-assets/releases/download/catalog/hymnals.json"
        );
    }

    #[test]
    fn a_config_that_saved_the_2_4_0_address_moves_to_the_new_one() {
        let old = "hymnals_url = \"https://github.com/AbelHristodor/lumen/releases/latest/download\"\nlibraries = []\n";
        assert_eq!(
            Config::from_toml(old).unwrap().hymnals_url,
            DEFAULT_HYMNALS_URL
        );
        let own = "hymnals_url = \"https://example.com/hymnals\"\nlibraries = []\n";
        assert_eq!(
            Config::from_toml(own).unwrap().hymnals_url,
            "https://example.com/hymnals"
        );
    }
}
