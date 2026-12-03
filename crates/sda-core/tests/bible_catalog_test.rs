use sda_core::bible::{has_book, load, parse_index, Coverage};
use sda_core::hymnal::safe_code;
use sda_core::sync::extract_bible;
use std::collections::HashSet;
use std::path::PathBuf;

/// The Bibles live in the lumen-assets repo. `LUMEN_ASSETS` names a
/// checkout of it. With no such variable, a checkout beside this repo is
/// used, and the tests skip when it has no Bible index.
fn bibles_dir() -> Option<PathBuf> {
    let named = std::env::var_os("LUMEN_ASSETS").map(PathBuf::from);
    let beside = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lumen-assets");
    let dir = named.clone().unwrap_or(beside.into()).join("bibles");
    let has_index = dir.join("index.json").is_file();
    assert!(
        named.is_none() || has_index,
        "LUMEN_ASSETS has no bibles/index.json"
    );
    if !has_index {
        eprintln!("skipped: no lumen-assets checkout with bibles/index.json beside this repo");
        return None;
    }
    Some(dir)
}

/// Every entry is complete and the zips match the index.
#[test]
fn index_is_sound() {
    let Some(dir) = bibles_dir() else { return };
    let text = std::fs::read_to_string(dir.join("index.json")).unwrap();
    let raw: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert!(!raw.is_empty(), "the index is empty");

    let mut codes = HashSet::new();
    for entry in &raw {
        let code = entry["code"].as_str().unwrap_or_default();
        assert!(safe_code(code) && code.contains('_'), "bad code {code:?}");
        assert!(codes.insert(code.to_string()), "{code} is listed twice");
        for key in ["name", "abbreviation", "language"] {
            let value = entry[key].as_str().unwrap_or_default();
            assert!(!value.is_empty(), "{code} has no {key}");
        }
    }
    assert_eq!(parse_index(&text).unwrap().len(), raw.len());

    let zips: HashSet<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".zip")
                .map(String::from)
        })
        .collect();
    assert_eq!(zips, codes, "every zip needs an entry and the reverse");
}

/// Every zip holds a Bible the app loads, with the coverage the index says.
#[test]
fn every_bible_loads() {
    let Some(dir) = bibles_dir() else { return };
    let text = std::fs::read_to_string(dir.join("index.json")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let index = parse_index(&text).unwrap();
    assert!(!index.is_empty(), "the index lists no Bible");
    let mut failures = Vec::new();
    for v in index {
        let json = tmp.path().join(format!("{}.json", v.code));
        let checked =
            extract_bible(&dir.join(format!("{}.zip", v.code)), &json).and_then(|()| load(&json));
        let _ = std::fs::remove_file(&json);
        let bible = match checked {
            Ok(b) => b,
            Err(e) => {
                failures.push(format!("{}: {e:#}", v.code));
                continue;
            }
        };
        if bible.books.len() != 66 {
            failures.push(format!("{}: {} books", v.code, bible.books.len()));
            continue;
        }
        let has: Vec<bool> = (0..66).map(|b| has_book(&bible, b)).collect();
        let coverage = if has.iter().all(|&h| h) {
            Coverage::Full
        } else if has[39..].iter().all(|&h| h) && !has[..39].iter().any(|&h| h) {
            Coverage::Nt
        } else {
            Coverage::Partial
        };
        if v.coverage != Some(coverage) {
            failures.push(format!(
                "{}: coverage {:?} in the index, {coverage:?} in the file",
                v.code, v.coverage
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
