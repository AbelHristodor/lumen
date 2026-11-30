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
        assert!(numbers.insert(number), "{name} repeats a number");
        let dirty = text.contains(['\t', 'ţ', 'ş', 'Ţ', 'Ş']);
        assert!(!dirty, "{name} has a tab or a cedilla letter");
        for line in song.sections.iter().flat_map(|s| s.slides.iter().flatten()) {
            let marker = line.starts_with(|c: char| c.is_ascii_digit())
                || line.starts_with("R.")
                || line.starts_with("R:")
                || line.starts_with("R .");
            assert!(!marker, "{name}: {line}");
            let chrome = sda_core::pptx::is_chrome(line) && !line.starts_with("Imnul");
            assert!(!chrome && !line.ends_with("2013"), "{name}: {line}");
        }
    }
}
