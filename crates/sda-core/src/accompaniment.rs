//! Accompaniments: the recording of each hymn of a hymnal. The index of a
//! hymnal lists one mp3 per hymn by the stem of the hymn file and its size.
//! The files live in their own folder, one sub folder per hymnal code, so
//! a hymnal sync never touches them.

use crate::hymnal::safe_code;
use crate::sync::{agent, sync_file};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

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

/// Download one accompaniment into its place under `root`. The body goes to
/// a `.part` file beside the target and is renamed over it only when its
/// size is the size of the index. Each call has its own `.part` file, so a
/// play and a Download all that take the same file at once both end well.
/// `progress` gets the bytes written so far.
/// A set `stop` ends the copy with an error. Every failure removes the
/// `.part` file, so an old target stays until a good download replaces it.
pub fn download(
    base: &str,
    code: &str,
    file: &File,
    root: &Path,
    mut progress: impl FnMut(u64),
    stop: &AtomicBool,
) -> Result<PathBuf> {
    let url = file_url(base, code, &file.name);
    let dest = file_path(root, code, &file.name);
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let n = CALLS.fetch_add(1, Ordering::Relaxed);
    let part = dest.with_extension(format!("mp3.{}-{n}.part", std::process::id()));
    let result = (|| -> Result<()> {
        std::fs::create_dir_all(dir(root, code))?;
        let resp = agent()
            .get(&url)
            .call()
            .with_context(|| format!("GET {url}"))?;
        let mut body = resp.into_body().into_reader();
        let mut out = std::fs::File::create(&part)?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut done = 0u64;
        loop {
            if stop.load(Ordering::Relaxed) {
                bail!("download of {} stopped", file.name);
            }
            let n = body.read(&mut buf).with_context(|| format!("read {url}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done += n as u64;
            progress(done);
        }
        if done != file.bytes {
            bail!("{url} has {done} bytes, the index says {}", file.bytes);
        }
        std::fs::rename(&part, &dest)?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&part);
    result.map(|_| dest)
}

/// What a Download all run did. A stopped run is not a failure.
#[derive(Debug, Default, PartialEq)]
pub struct Summary {
    pub landed: usize,
    /// The name and the reason of each file that failed.
    pub failed: Vec<(String, String)>,
}

/// Download `files` in order. `each` gets the name of each file that
/// landed. A failed file is recorded and the run goes on. A set `stop`
/// ends the run.
pub fn download_all(
    base: &str,
    code: &str,
    files: &[File],
    root: &Path,
    mut each: impl FnMut(&str),
    stop: &AtomicBool,
) -> Summary {
    let mut summary = Summary::default();
    for file in files {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match download(base, code, file, root, |_| {}, stop) {
            Ok(_) => {
                summary.landed += 1;
                each(&file.name);
            }
            Err(_) if stop.load(Ordering::Relaxed) => break,
            Err(e) => summary.failed.push((file.name.clone(), format!("{e:#}"))),
        }
    }
    summary
}

/// The files of the index that are not on disk, in index order.
pub fn missing(set: &Set) -> Vec<File> {
    set.index
        .files
        .iter()
        .filter(|f| !set.on_disk.contains(&f.name))
        .cloned()
        .collect()
}

/// A size for people: whole MB below 1 GB, else GB with one decimal.
pub fn size_label(bytes: u64) -> String {
    // shortcut: a dot as the decimal sign in every language, pass the language if a user asks.
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", bytes.div_ceil(1_000_000))
    }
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

/// Delete the mp3 files and the leftover `.part` files of `code`. The saved
/// index and its stamp stay, so the hymnal still lists its accompaniments.
pub fn remove_files(root: &Path, code: &str) {
    if !safe_code(code) {
        return;
    }
    for e in std::fs::read_dir(dir(root, code))
        .into_iter()
        .flatten()
        .flatten()
    {
        let path = e.path();
        let ext = path.extension().and_then(|x| x.to_str());
        if matches!(ext, Some("mp3" | "part")) {
            if let Err(err) = std::fs::remove_file(&path) {
                log::warn!("could not remove {}: {err}", path.display());
            }
        }
    }
}

/// The accompaniment name of a hymn file: its stem, such as `001` or `664a`.
pub fn stem(hymn_path: &Path) -> Option<String> {
    Some(hymn_path.file_stem()?.to_str()?.to_string())
}
