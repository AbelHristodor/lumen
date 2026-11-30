use sda_core::hymnal::parse_index;
use sda_core::songtxt::{parse, write};
use std::collections::HashSet;
use std::path::PathBuf;

/// The catalog lives in the lumen-assets repo. `LUMEN_ASSETS` names a
/// checkout of it. With no such variable, a checkout beside this repo is
/// used, and the tests skip when there is none.
fn hymnals_dir() -> Option<PathBuf> {
    let named = std::env::var_os("LUMEN_ASSETS").map(PathBuf::from);
    let beside = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lumen-assets");
    let dir = named.clone().unwrap_or(beside.into()).join("hymnals");
    assert!(
        named.is_none() || dir.is_dir(),
        "LUMEN_ASSETS has no hymnals folder"
    );
    if !dir.is_dir() {
        eprintln!("skipped: no lumen-assets checkout beside this repo");
        return None;
    }
    Some(dir)
}

/// The catalog and the folders agree.
#[test]
fn catalog_matches_the_folders() {
    let Some(dir) = hymnals_dir() else { return };
    let text = std::fs::read_to_string(dir.join("index.json")).unwrap();
    let index = parse_index(&text).unwrap();
    assert!(!index.is_empty());
    let raw: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    assert_eq!(raw.len(), index.len(), "an entry has an unsafe code");

    let mut codes = HashSet::new();
    let mut names = HashSet::new();
    let mut defaults = HashSet::new();
    for h in &index {
        assert!(codes.insert(h.code.clone()), "{} is listed twice", h.code);
        assert!(names.insert(h.name.clone()), "{} is named twice", h.name);
        assert!(
            !h.name.is_empty()
                && !h.abbreviation.is_empty()
                && !h.language.is_empty()
                && h.songs > 0,
            "{}",
            h.code
        );
        if h.default {
            let lang = sda_core::hymnal::language_code(&h.code).to_string();
            assert!(defaults.insert(lang), "{} is a second default", h.code);
        }
        let songs = sda_core::index::crawl_song_paths(&dir.join(&h.code)).len();
        assert_eq!(songs as u32, h.songs, "{} song count", h.code);
    }
    let folders: HashSet<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(
        folders, codes,
        "every folder needs an entry and the reverse"
    );
}

/// Every shipped hymn is a clean text song in the strict form.
#[test]
fn shipped_hymnals_are_clean_text() {
    let Some(dir) = hymnals_dir() else { return };
    let text = std::fs::read_to_string(dir.join("index.json")).unwrap();
    for hymnal in parse_index(&text).unwrap() {
        let paths = sda_core::index::crawl_song_paths(&dir.join(&hymnal.code));
        let mut numbers = HashSet::new();
        for path in &paths {
            let name = path.display();
            let ext = path.extension().and_then(|e| e.to_str());
            assert_eq!(ext, Some("txt"), "{name}");
            let text = std::fs::read_to_string(path).unwrap();
            let song = parse(&text);
            assert_eq!(write(&song), text, "{name} is not in the strict form");
            assert!(!song.title.is_empty(), "{name} has no title");
            assert!(!song.sections.is_empty(), "{name} has no lyrics");
            let number = song.number.clone().unwrap_or_default();
            assert!(!number.is_empty(), "{name} has no number");
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap();
            let from_stem = sda_core::pptx::hymn_number_from_stem(stem);
            assert_eq!(
                number, from_stem,
                "{name} has a number that is not its stem"
            );
            assert!(numbers.insert(number), "{name} repeats a number");
            assert!(
                song.sections.iter().all(|s| s.label.is_some()),
                "{name} has a slide with no label"
            );
            let verses: Vec<&str> = song
                .sections
                .iter()
                .filter_map(|s| s.label.as_deref()?.strip_prefix("Verse "))
                .collect();
            let in_order = verses
                .iter()
                .enumerate()
                .all(|(i, n)| *n == (i + 1).to_string());
            assert!(in_order, "{name} has verses {verses:?}");
            // Twelve lines still read well at the auto size. More would not.
            let tallest = song
                .sections
                .iter()
                .flat_map(|s| s.slides.iter())
                .map(Vec::len)
                .max();
            assert!(
                tallest <= Some(12),
                "{name} has a slide of {tallest:?} lines"
            );
            let dirty = text.contains(['\t', 'ţ', 'ş', 'Ţ', 'Ş']);
            assert!(!dirty, "{name} has a tab or a cedilla letter");
            for line in song.sections.iter().flat_map(|s| s.slides.iter().flatten()) {
                // An ordinal such as 1° names who sings. It is not a verse number.
                let digits = line.trim_start_matches(|c: char| c.is_ascii_digit());
                let marker = (digits.len() < line.len() && !digits.starts_with('°'))
                    || line.starts_with("R.")
                    || line.starts_with("R:")
                    || line.starts_with("R .")
                    || line
                        .strip_prefix("Refren")
                        .is_some_and(|r| r.trim_start().starts_with([':', '.']))
                    || line.to_lowercase().starts_with("continuare");
                assert!(!marker, "{name}: {line}");
                let chrome = sda_core::pptx::is_chrome(line) && !line.starts_with("Imnul");
                assert!(!chrome && !line.ends_with("2013"), "{name}: {line}");
            }
        }
    }
}
