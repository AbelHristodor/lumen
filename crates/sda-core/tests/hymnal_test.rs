use sda_core::songtxt::{parse, write};
use std::collections::HashSet;
use std::path::Path;

/// Every shipped hymn is a clean text song in the strict form.
#[test]
fn shipped_hymnal_is_clean_text() {
    let root = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/920"));
    let paths = sda_core::index::crawl_song_paths(root);
    assert_eq!(paths.len(), 921);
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
            let marker = line.starts_with(|c: char| c.is_ascii_digit())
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
