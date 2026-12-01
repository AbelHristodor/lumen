use sda_core::index::refresh_index;
use sda_core::model::{Hymn, Paragraph, Run, Slide, TextBox};
use sda_core::search::Searcher;
use std::path::{Path, PathBuf};

/// Build a hymn whose single slide holds one run per line.
fn hymn(number: &str, title: &str, lines: &[&str]) -> Hymn {
    let paragraphs = lines
        .iter()
        .map(|l| Paragraph {
            align: None,
            line_spacing: None,
            runs: vec![Run {
                text: (*l).into(),
                ..Default::default()
            }],
        })
        .collect();
    Hymn {
        number: Some(number.into()),
        title: title.into(),
        slides: vec![Slide {
            background: None,
            boxes: vec![TextBox {
                frame: None,
                paragraphs,
            }],
            notes: None,
            label: None,
        }],
        path: PathBuf::from(format!("/x/{number}.pptx")),
        library: "L".into(),
        mtime: 0,
    }
}

fn searcher() -> Searcher {
    let entries = refresh_index(Path::new("tests/fixtures"), "test-lib", &[]);
    Searcher::new(entries)
}

#[test]
fn matches_without_diacritics() {
    let mut s = searcher();
    let hits = s.search("plecati");
    assert!(!hits.is_empty());
    assert_eq!(hits[0].entry.number.as_deref(), Some("1"));
}

#[test]
fn matches_by_number() {
    let mut s = searcher();
    let hits = s.search("150");
    assert_eq!(hits[0].entry.number.as_deref(), Some("150"));
}

#[test]
fn matches_body_text() {
    let mut s = searcher();
    let hits = s.search("Popoare");
    assert!(hits.iter().any(|h| h.entry.number.as_deref() == Some("1")));
}

#[test]
fn empty_query_returns_all_sorted_by_number() {
    let mut s = searcher();
    let hits = s.search("");
    assert!(hits.len() >= 2);
    assert_eq!(hits[0].entry.number.as_deref(), Some("1"));
}

#[test]
fn lettered_number_sorts_numerically_then_by_suffix() {
    use sda_core::model::MatchField;
    let mk = |n: &str| hymn(n, &format!("hymn {n}"), &[]);
    // Deliberately unsorted, with a letter-suffixed number among integers.
    let mut s = Searcher::new(vec![mk("665"), mk("664b"), mk("70"), mk("664"), mk("664a")]);
    let order: Vec<String> = s
        .search("")
        .into_iter()
        .map(|h| h.entry.number.clone().unwrap())
        .collect();
    assert_eq!(order, vec!["70", "664", "664a", "664b", "665"]);
    // Sanity: an empty-query hit reports the Number field.
    assert_eq!(s.search("").first().unwrap().field, MatchField::Number);
}

#[test]
fn label_is_number_title_library() {
    let s = searcher();
    let idx = (0..s.len())
        .find(|&i| s.entry(i).unwrap().number.as_deref() == Some("150"))
        .unwrap();
    let label = s.label(idx).unwrap();
    assert!(label.starts_with("150  Cerul, pământul"), "{label}");
    assert!(label.ends_with("  · test-lib"), "{label}");
}

#[test]
fn hit_index_resolves_to_same_entry() {
    let mut s = searcher();
    let hits = s.search("cerb");
    let h = &hits[0];
    assert_eq!(h.entry.number.as_deref(), Some("356"));
    let idx = h.index;
    drop(hits);
    assert_eq!(s.entry(idx).unwrap().number.as_deref(), Some("356"));
}

#[test]
fn quoted_query_requires_exact_phrase() {
    let mut s = searcher();
    let hits = s.search("\"se vor topi\"");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].entry.number.as_deref(), Some("150"));
    assert!(s.search("\"topi se vor\"").is_empty());
}

#[test]
fn exact_number_ranks_first() {
    let mut s = searcher();
    let hits = s.search("1");
    assert!(hits.len() >= 3, "150 and 664b also contain the digit");
    assert_eq!(hits[0].entry.number.as_deref(), Some("1"));
}

#[test]
fn body_search_uses_plain_text_of_styled_runs() {
    let mut s = Searcher::new(vec![
        hymn("9", "Nine", &["Lumina lumii", "a doua"]),
        hymn("10", "Ten", &["altceva"]),
    ]);
    let hits = s.search("lumina");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].entry.number.as_deref(), Some("9"));
}

/// `hymn` placed in the library `library`.
fn hymn_in(library: &str, number: &str, title: &str, lines: &[&str]) -> Hymn {
    Hymn {
        library: library.into(),
        path: PathBuf::from(format!("/{library}/{number}.txt")),
        ..hymn(number, title, lines)
    }
}

fn two_libraries() -> Searcher {
    Searcher::new(vec![
        hymn_in("A", "1", "Alfa", &["unu"]),
        hymn_in("A", "150", "Doamne mult", &["x"]),
        hymn_in("B", "1", "Beta", &["one"]),
        hymn_in("B", "150", "Domnul", &["y"]),
    ])
}

fn libraries(hits: &[sda_core::model::SearchHit<'_>]) -> Vec<String> {
    hits.iter().map(|h| h.entry.library.clone()).collect()
}

#[test]
fn empty_query_lists_the_current_library_only() {
    let mut s = two_libraries();
    let hits = s.search_in("", Some("B"), false);
    assert_eq!(libraries(&hits), ["B", "B"]);
    let numbers: Vec<_> = hits
        .iter()
        .map(|h| h.entry.number.clone().unwrap())
        .collect();
    assert_eq!(numbers, ["1", "150"]);
    assert_eq!(s.search_in("", None, false).len(), 4);
    assert_eq!(s.search_in("", None, true).len(), 4);
}

#[test]
fn equal_matches_put_the_current_library_first() {
    let mut s = two_libraries();
    assert_eq!(
        libraries(&s.search_in("150", Some("A"), false))[..2],
        ["A", "B"]
    );
    assert_eq!(
        libraries(&s.search_in("150", Some("B"), false))[..2],
        ["B", "A"]
    );
}

#[test]
fn a_better_match_elsewhere_still_leads() {
    let mut s = two_libraries();
    // "Doamne mult" matches "domnul" only as a loose fuzzy hit.
    let hits = s.search_in("domnul", Some("A"), false);
    assert_eq!(hits[0].entry.title, "Domnul");
    assert_eq!(hits[0].entry.library, "B");
    assert!(
        hits.iter().any(|h| h.entry.library == "A"),
        "the loose hit in A is still listed"
    );
}

#[test]
fn only_drops_hits_outside_the_current_library() {
    let mut s = two_libraries();
    assert_eq!(libraries(&s.search_in("150", Some("A"), true)), ["A"]);
    assert_eq!(s.search_in("150", None, true).len(), 2);
    assert_eq!(s.search("150").len(), 2);
}

#[test]
fn library_of_finds_a_hymn_by_path() {
    let s = two_libraries();
    assert_eq!(s.library_of(Path::new("/B/150.txt")), Some("B"));
    assert_eq!(s.library_of(Path::new("/nope.txt")), None);
}

#[test]
fn path_of_finds_a_hymn_by_number_and_title() {
    let s = two_libraries();
    // Two libraries share number 1. The title picks the one in B.
    assert_eq!(s.path_of(Some("1"), "Beta"), Some(Path::new("/B/1.txt")));
    assert_eq!(s.path_of(Some("1"), "Gamma"), None);
    assert_eq!(s.path_of(None, "Beta"), None);
    // The old pptx titles use the cedilla ţ, the text songs the comma ț.
    let s = Searcher::new(vec![hymn_in("A", "1", "Plecați-vă lui Dumnezeu!", &["x"])]);
    assert_eq!(
        s.path_of(Some("1"), "Plecaţi-vă lui Dumnezeu!"),
        Some(Path::new("/A/1.txt"))
    );
}
