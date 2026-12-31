use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct Index {
    code: String,
    files: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    bytes: u64,
}

/// A checkout of lumen-assets found as `hymnal_test.rs` finds it.
fn assets_dir() -> Option<PathBuf> {
    let named = std::env::var_os("LUMEN_ASSETS").map(PathBuf::from);
    let beside = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lumen-assets");
    let dir = named.clone().unwrap_or(beside.into());
    assert!(
        named.is_none() || dir.join("hymnals").is_dir(),
        "LUMEN_ASSETS has no hymnals folder"
    );
    if !dir.join("hymnals").is_dir() {
        eprintln!("skipped: no lumen-assets checkout beside this repo");
        return None;
    }
    Some(dir)
}

/// Each hymnal code of the catalog with its accompaniments count.
fn counts(dir: &Path) -> HashMap<String, u64> {
    let text = std::fs::read_to_string(dir.join("hymnals/index.json")).unwrap();
    let raw: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    raw.iter()
        .map(|h| {
            let code = h["code"].as_str().unwrap().to_string();
            (code, h["accompaniments"].as_u64().unwrap_or(0))
        })
        .collect()
}

fn indexes(dir: &Path) -> Vec<(String, Index)> {
    let Ok(entries) = std::fs::read_dir(dir.join("audio")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| {
            let stem = p.file_stem().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p).unwrap();
            (stem, serde_json::from_str(&text).unwrap())
        })
        .collect()
}

/// Every index names hymns that exist and agrees with the catalog count.
#[test]
fn indexes_match_the_hymnals() {
    let Some(dir) = assets_dir() else { return };
    let counts = counts(&dir);
    for (stem, index) in indexes(&dir) {
        let code = &index.code;
        assert_eq!(code, &stem, "audio/{stem}.json names another code");
        let hymns = dir.join("hymnals").join(code);
        assert!(hymns.is_dir(), "{code} has no hymnal folder");
        for pair in index.files.windows(2) {
            assert!(
                pair[0].name < pair[1].name,
                "{code}: {} and {} are not sorted or repeat",
                pair[0].name,
                pair[1].name
            );
        }
        for f in &index.files {
            assert!(
                hymns.join(format!("{}.txt", f.name)).is_file(),
                "{code}: {} has no hymn",
                f.name
            );
            assert!(f.bytes > 0, "{code}: {} is empty", f.name);
        }
        assert_eq!(
            counts.get(code).copied(),
            Some(index.files.len() as u64),
            "{code}: the catalog count differs from the index"
        );
    }
}

/// A hymnal that claims accompaniments has an index.
#[test]
fn every_count_has_an_index() {
    let Some(dir) = assets_dir() else { return };
    let indexed: Vec<String> = indexes(&dir).into_iter().map(|(s, _)| s).collect();
    for (code, n) in counts(&dir) {
        assert!(
            n == 0 || indexed.contains(&code),
            "{code} has {n} accompaniments and no audio/{code}.json"
        );
    }
}

/// The local mp3 folder agrees with its index. Skipped where the folder is
/// not on disk, since the mp3 files are never committed.
#[test]
fn local_files_match_the_index() {
    let Some(dir) = assets_dir() else { return };
    for (_, index) in indexes(&dir) {
        let code = &index.code;
        let Ok(entries) = std::fs::read_dir(dir.join("audio").join(code)) else {
            eprintln!("skipped: no audio/{code} folder");
            continue;
        };
        let hymns = dir.join("hymnals").join(code);
        let listed: HashMap<&str, u64> = index
            .files
            .iter()
            .map(|f| (f.name.as_str(), f.bytes))
            .collect();
        let mut on_disk = HashMap::new();
        for p in entries.flatten().map(|e| e.path()) {
            let name = p.file_name().unwrap().to_string_lossy();
            let Some(stem) = name.strip_suffix(".mp3") else {
                continue;
            };
            if name.starts_with('.') || !hymns.join(format!("{stem}.txt")).is_file() {
                continue;
            }
            let bytes = p.metadata().unwrap().len();
            assert_eq!(
                listed.get(stem),
                Some(&bytes),
                "{code}: {name} differs from the index"
            );
            on_disk.insert(stem.to_string(), bytes);
        }
        for f in &index.files {
            assert_eq!(
                on_disk.get(&f.name),
                Some(&f.bytes),
                "{code}: {} has no mp3 of its size",
                f.name
            );
        }
    }
}
