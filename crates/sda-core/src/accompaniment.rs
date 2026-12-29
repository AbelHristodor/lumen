//! Accompaniments: the recording of each hymn of a hymnal. The index of a
//! hymnal lists one mp3 per hymn by the stem of the hymn file and its size.
//! The files live in their own folder, one sub folder per hymnal code, so
//! a hymnal sync never touches them.

use crate::hymnal::safe_code;
use crate::sync::sync_file;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub code: String,
    pub files: Vec<File>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    pub bytes: u64,
}

impl Index {
    /// The size the index gives for `name`.
    pub fn bytes(&self, name: &str) -> Option<u64> {
        self.files.iter().find(|f| f.name == name).map(|f| f.bytes)
    }
}

/// Parse an index. An entry whose name is not safe as a file name is dropped.
pub fn parse_index(json: &str) -> Result<Index> {
    let mut index: Index = serde_json::from_str(json.trim_start_matches('\u{feff}'))
        .context("accompaniment index json")?;
    index.files.retain(|f| safe_code(&f.name));
    Ok(index)
}

pub fn index_url(base: &str, code: &str) -> String {
    format!("{}/audio-{code}/index.json", base.trim_end_matches('/'))
}

pub fn file_url(base: &str, code: &str, name: &str) -> String {
    format!("{}/audio-{code}/{name}.mp3", base.trim_end_matches('/'))
}

pub fn dir(root: &Path, code: &str) -> PathBuf {
    root.join(code)
}

pub fn index_path(root: &Path, code: &str) -> PathBuf {
    dir(root, code).join("index.json")
}

pub fn file_path(root: &Path, code: &str, name: &str) -> PathBuf {
    dir(root, code).join(format!("{name}.mp3"))
}

/// Bring the saved index of `code` up to date. A hymnal with no release
/// answers 404 and gets an error.
pub fn sync_index(base: &str, code: &str, root: &Path) -> Result<()> {
    let dest = index_path(root, code);
    sync_file(
        &index_url(base, code),
        &dest,
        &dest.with_extension("json.etag"),
    )?;
    Ok(())
}

/// The saved index of one hymnal and the names whose file is on disk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Set {
    pub index: Index,
    pub on_disk: HashSet<String>,
}

/// Read the saved index of `code` and list its folder once. A name is on
/// disk only when its mp3 has the size the index gives. A file of another
/// size is stale.
pub fn load(root: &Path, code: &str) -> Option<Set> {
    let text = std::fs::read_to_string(index_path(root, code)).ok()?;
    let index = parse_index(&text)
        .inspect_err(|e| log::warn!("accompaniments of {code}: {e:#}"))
        .ok()?;
    if index.code != code {
        return None;
    }
    let on_disk = std::fs::read_dir(dir(root, code))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            if path.extension()? != "mp3" {
                return None;
            }
            let name = path.file_stem()?.to_str()?.to_string();
            let size = e.metadata().ok()?.len();
            (index.bytes(&name) == Some(size)).then_some(name)
        })
        .collect();
    Some(Set { index, on_disk })
}

/// Delete the folder of `code`. A missing folder is fine.
pub fn remove(root: &Path, code: &str) {
    if !safe_code(code) {
        return;
    }
    let dir = dir(root, code);
    match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("could not remove {}: {e}", dir.display())
        }
        _ => {}
    }
}

/// The accompaniment name of a hymn file: its stem, such as `001` or `664a`.
pub fn stem(hymn_path: &Path) -> Option<String> {
    Some(hymn_path.file_stem()?.to_str()?.to_string())
}
