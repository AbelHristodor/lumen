//! The hymnal catalog. An index lists the hymnals that can be downloaded,
//! one zip of text songs each.

use crate::library::Library;
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

/// One hymnal of the catalog.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HymnalInfo {
    /// Folder name and zip name. The part before the first `_` is the
    /// language code.
    pub code: String,
    pub name: String,
    pub abbreviation: String,
    /// Language name for people.
    pub language: String,
    #[serde(default)]
    pub songs: u32,
    /// True for the hymnal a first run downloads for its language.
    #[serde(default)]
    pub default: bool,
    /// `None` when the catalog does not know.
    #[serde(default)]
    pub public_domain: Option<bool>,
}

/// Address of the catalog index under `base`.
pub fn index_url(base: &str) -> String {
    format!("{}/hymnals.json", base.trim_end_matches('/'))
}

/// Address of the zip of one hymnal under `base`.
pub fn zip_url(base: &str, code: &str) -> String {
    format!("{}/{code}.zip", base.trim_end_matches('/'))
}

/// Parse the index. An entry whose code is not safe as a folder name is
/// dropped.
pub fn parse_index(json: &str) -> Result<Vec<HymnalInfo>> {
    let all: Vec<HymnalInfo> =
        serde_json::from_str(json.trim_start_matches('\u{feff}')).context("hymnal index json")?;
    Ok(all.into_iter().filter(|h| safe_code(&h.code)).collect())
}

/// True when `code` is safe as a folder name: ASCII letters, digits and `_` only.
pub fn safe_code(code: &str) -> bool {
    !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The language code of a hymnal code. `ro_ic` gives `ro`.
pub fn language_code(code: &str) -> &str {
    code.split('_').next().unwrap_or(code)
}

/// The hymnal a first run downloads for the language code `lang`.
pub fn default_for<'a>(index: &'a [HymnalInfo], lang: &str) -> Option<&'a HymnalInfo> {
    index
        .iter()
        .find(|h| h.default && language_code(&h.code) == lang)
}

/// The library entry of a downloaded hymnal under `hymnals_dir`.
pub fn library(info: &HymnalInfo, hymnals_dir: &Path) -> Library {
    Library {
        name: info.name.clone(),
        path: hymnals_dir.join(&info.code).to_string_lossy().to_string(),
        enabled: true,
        managed_by_git: true,
        code: Some(info.code.clone()),
        language: Some(info.language.clone()),
        abbreviation: Some(info.abbreviation.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const INDEX: &str = r#"[
        {"code":"ro_ic","name":"Imnuri Creștine","abbreviation":"IC","language":"Română","songs":921,"default":true,"public_domain":null},
        {"code":"it_cl","name":"Canti di lode","abbreviation":"CL","language":"Italiano","songs":3},
        {"code":"../evil","name":"Bad","abbreviation":"B","language":"X"},
        {"code":"ro.x","name":"Bad dot","abbreviation":"B","language":"X"}
    ]"#;

    #[test]
    fn index_parses_and_drops_unsafe_codes() {
        let index = parse_index(INDEX).unwrap();
        let codes: Vec<&str> = index.iter().map(|h| h.code.as_str()).collect();
        assert_eq!(codes, ["ro_ic", "it_cl"]);
        assert_eq!(index[0].songs, 921);
        assert!(index[0].default);
        assert_eq!(index[0].public_domain, None);
        assert!(!index[1].default);
        assert_eq!(index[1].public_domain, None);
        assert!(parse_index("not json").is_err());
        assert!(parse_index("\u{feff}[]").unwrap().is_empty());
    }

    #[test]
    fn default_follows_the_language_of_the_code() {
        let index = parse_index(INDEX).unwrap();
        assert_eq!(language_code("ro_ic"), "ro");
        assert_eq!(language_code("plain"), "plain");
        assert_eq!(
            default_for(&index, "ro").map(|h| h.code.as_str()),
            Some("ro_ic")
        );
        assert_eq!(default_for(&index, "it"), None);
        assert_eq!(default_for(&index, "en"), None);
    }

    #[test]
    fn urls_join_the_base_with_or_without_a_slash() {
        assert_eq!(index_url("https://x/y"), "https://x/y/hymnals.json");
        assert_eq!(index_url("https://x/y/"), "https://x/y/hymnals.json");
        assert_eq!(zip_url("https://x/y/", "ro_ic"), "https://x/y/ro_ic.zip");
    }

    #[test]
    fn library_of_a_hymnal_sits_under_the_hymnals_dir() {
        let index = parse_index(INDEX).unwrap();
        let lib = library(&index[0], Path::new("/data/hymnals"));
        assert_eq!(lib.name, "Imnuri Creștine");
        assert_eq!(
            Path::new(&lib.path),
            Path::new("/data/hymnals").join("ro_ic")
        );
        assert!(lib.enabled && lib.managed_by_git);
        assert_eq!(lib.code.as_deref(), Some("ro_ic"));
        assert_eq!(lib.language.as_deref(), Some("Română"));
        assert_eq!(lib.abbreviation.as_deref(), Some("IC"));
    }
}
