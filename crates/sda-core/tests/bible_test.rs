use sda_core::bible::*;
use sda_core::i18n::Language;
use sda_core::library::Config;
use sda_core::theme::{Prop, TextSize, Theme};
use std::path::Path;

fn mini() -> Bible {
    load(Path::new("tests/fixtures/bible_mini.json")).unwrap()
}

#[test]
fn parses_references_in_three_languages() {
    let r = parse_reference("John 3:16-18", Language::En).unwrap();
    assert_eq!((r.book, r.chapter, r.verses), (42, 3, Some((16, 18))));
    assert_eq!(
        parse_reference("Ioan 3,16", Language::Ro).unwrap().verses,
        Some((16, 16))
    );
    assert_eq!(
        parse_reference("Giovanni 3", Language::It).unwrap().verses,
        None
    );
    assert_eq!(parse_reference("1 Sam 2:1", Language::En).unwrap().book, 8);
    assert_eq!(parse_reference("gen 1:1", Language::En).unwrap().book, 0);
    assert!(parse_reference("Nowhere 1:1", Language::En).is_none());
}

#[test]
fn formats_reference_localized() {
    let r = Reference {
        book: 42,
        chapter: 3,
        verses: Some((16, 18)),
    };
    assert_eq!(format_reference(&r, Language::En), "John 3:16-18");
    assert_eq!(format_reference(&r, Language::Ro), "Ioan 3:16-18");
    assert_eq!(
        format_reference(
            &Reference {
                book: 0,
                chapter: 1,
                verses: None
            },
            Language::It
        ),
        "Genesi 1"
    );
}

#[test]
fn verses_returns_range_clamped() {
    let v = verses(
        &mini(),
        &Reference {
            book: 42,
            chapter: 3,
            verses: Some((17, 99)),
        },
    );
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].0, 17);
}

#[test]
fn search_folds_accents_and_limits() {
    let hits = search(&mini(), "god so LOVED", 10);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0.verses, Some((16, 16)));
    assert_eq!(search(&mini(), "v", 3).len(), 3);
}

fn vs(items: &[(u32, &str)]) -> Vec<(u32, String)> {
    items.iter().map(|(n, s)| (*n, s.to_string())).collect()
}

#[test]
fn pack_verses_is_greedy_and_never_drops_a_verse() {
    let v = vs(&[(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")]);
    let two_at_most = |g: &[(u32, String)]| g.len() <= 2;
    let packed = pack_verses(&v, two_at_most);
    assert_eq!(packed.len(), 3);
    assert_eq!(packed[0].len(), 2);
    assert_eq!(packed[2][0].0, 5);
    let nothing_fits = |_: &[(u32, String)]| false;
    let packed = pack_verses(&v, nothing_fits);
    assert_eq!(
        packed.len(),
        5,
        "a verse that never fits still gets a slide"
    );
    let all_fit = |_: &[(u32, String)]| true;
    assert_eq!(pack_verses(&v, all_fit).len(), 1);
    assert!(pack_verses(&[], all_fit).is_empty());
}

#[test]
fn fits_heuristic_tiny_box_one_per_slide_huge_box_all_together() {
    let t = Theme::default();
    let v = vs(&[
        (1, "In the beginning God created the heaven and the earth."),
        (
            2,
            "And the earth was without form, and void; and darkness was upon the face of the deep.",
        ),
        (3, "And God said, Let there be light: and there was light."),
    ]);
    let tiny = pack_verses(&v, fits_heuristic(&t, (100.0, 30.0), false));
    assert_eq!(tiny.len(), 3);
    let huge = pack_verses(&v, fits_heuristic(&t, (5000.0, 5000.0), false));
    assert_eq!(huge.len(), 1);
    let real = pack_verses(
        &v,
        fits_heuristic(&t, sda_core::resolve::verse_box_pt(&t), false),
    );
    assert!((1..=3).contains(&real.len()));
}

#[test]
fn fits_heuristic_packs_by_a_fixed_size_above_min() {
    let mut t = Theme::default();
    t.text.size = Prop::Set(TextSize::Pt(200.0));
    let v = vs(&[
        (1, "In the beginning God created the heaven and the earth."),
        (
            2,
            "And the earth was without form, and void; and darkness was upon the face of the deep.",
        ),
        (3, "And God said, Let there be light: and there was light."),
    ]);
    let groups = pack_verses(
        &v,
        fits_heuristic(&t, sda_core::resolve::verse_box_pt(&t), false),
    );
    assert_eq!(groups.len(), 3, "fixed size verses never shrink");
}

#[test]
fn verse_slides_carry_their_own_reference() {
    let r = Reference {
        book: 42,
        chapter: 3,
        verses: Some((16, 21)),
    };
    let groups = vec![
        vs(&[(16, "a"), (17, "b"), (18, "c")]),
        vs(&[(19, "d"), (20, "e"), (21, "f")]),
        vs(&[(22, "g")]),
    ];
    let s = verse_slides(&r, &groups, Language::En, false);
    assert_eq!(s.len(), 3);
    let refs: Vec<&str> = s
        .iter()
        .map(|c| match c {
            sda_core::resolve::SlideContent::Verses { reference, .. } => reference.as_str(),
            _ => panic!(),
        })
        .collect();
    assert_eq!(refs, ["John 3:16-18", "John 3:19-21", "John 3:22"]);
}

#[test]
fn parses_space_separated_chapter_and_verses() {
    let r = |s: &str| parse_reference(s, Language::En);
    let mat = |chapter, verses| {
        Some(Reference {
            book: 39,
            chapter,
            verses,
        })
    };
    assert_eq!(r("mat 10"), mat(10, None));
    assert_eq!(r("mat 10 1"), mat(10, Some((1, 1))));
    assert_eq!(r("matthew 10 1-5"), mat(10, Some((1, 5))));
    assert_eq!(r("mat 10:1"), mat(10, Some((1, 1))));
    assert_eq!(r("mat 10 1 5"), None);
    assert_eq!(
        r("1 sam 2 1"),
        Some(Reference {
            book: 8,
            chapter: 2,
            verses: Some((1, 1))
        })
    );
}

#[test]
fn merge_versions_joins_with_a_symbol() {
    let a = vs(&[(16, "a1"), (17, "a2")]);
    let b = vs(&[(16, "b1"), (17, "b2")]);
    let c = vs(&[(16, "c1"), (17, "c2")]);
    assert_eq!(
        merge_versions(&a, std::slice::from_ref(&b), "~"),
        vs(&[(16, "a1\n~ b1"), (17, "a2\n~ b2")])
    );
    assert_eq!(
        merge_versions(&a, &[b, c], "~"),
        vs(&[(16, "a1\n~ b1\n~ c1"), (17, "a2\n~ b2\n~ c2")])
    );
}

#[test]
fn merge_versions_joins_with_a_new_line() {
    let a = vs(&[(16, "a")]);
    let b = vs(&[(16, "b")]);
    assert_eq!(
        merge_versions(&a, &[b], SEPARATOR_LINE),
        vs(&[(16, "a\nb")])
    );
}

#[test]
fn merge_versions_leaves_out_a_missing_verse() {
    let a = vs(&[(16, "a1"), (17, "a2")]);
    let b = vs(&[(17, "b2")]);
    let c = vs(&[(16, "c1"), (17, "c2")]);
    assert_eq!(
        merge_versions(&a, &[b, c], "/"),
        vs(&[(16, "a1\n/ c1"), (17, "a2\n/ b2\n/ c2")])
    );
}

#[test]
fn merge_versions_without_others_is_the_primary() {
    let a = vs(&[(16, "a1"), (17, "a2")]);
    assert_eq!(merge_versions(&a, &[], "~"), a);
}

#[test]
fn merge_versions_follows_the_primary_order() {
    let a = vs(&[(16, "a1"), (17, "a2"), (18, "a3")]);
    let b = vs(&[(18, "b3"), (16, "b1"), (17, "b2"), (99, "x")]);
    assert_eq!(
        merge_versions(&a, &[b], "|"),
        vs(&[(16, "a1\n| b1"), (17, "a2\n| b2"), (18, "a3\n| b3")])
    );
}

#[test]
fn separator_constants() {
    assert_eq!(MAX_VERSIONS, 3);
    assert_eq!(SEPARATOR_LINE, "\n");
    assert_eq!(SEPARATOR_SYMBOLS, ["~", "/", "|", "•"]);
}

/// A box tall enough for two lines and a half at the theme verse size.
fn two_line_box(t: &Theme) -> (f32, f32) {
    let size = t.verses.min_size.max(1.0);
    let spacing = t
        .text
        .line_spacing
        .resolve(None, sda_core::resolve::FALLBACK_SPACING);
    (1000.0, 2.5 * size * spacing)
}

#[test]
fn fits_heuristic_stacked_counts_forced_lines() {
    let t = Theme::default();
    let fits = fits_heuristic(&t, two_line_box(&t), true);
    assert!(fits(&vs(&[(16, "a\nb")])));
    assert!(!fits(&vs(&[(16, "a\nb\nc")])));
    assert!(fits(&vs(&[(16, "a"), (17, "b")])));
    assert!(!fits(&vs(&[(16, "a"), (17, "b"), (18, "c")])));
}

#[test]
fn fits_heuristic_flowing_ignores_line_breaks() {
    let t = Theme::default();
    let fits = fits_heuristic(&t, two_line_box(&t), false);
    assert!(fits(&vs(&[(16, "a\nb\nc")])));
    assert!(fits(&vs(&[(16, "a"), (17, "b"), (18, "c")])));
}

#[test]
fn verse_slides_carry_the_stacked_flag() {
    let r = Reference {
        book: 42,
        chapter: 3,
        verses: Some((16, 16)),
    };
    let groups = vec![vs(&[(16, "a")])];
    for flag in [true, false] {
        match &verse_slides(&r, &groups, Language::En, flag)[0] {
            sda_core::resolve::SlideContent::Verses { stacked, .. } => assert_eq!(*stacked, flag),
            _ => panic!(),
        }
    }
}

#[test]
fn same_chapter_shape_needs_equal_books_and_verse_counts() {
    let main = mini();
    let john_3 = Reference {
        book: 42,
        chapter: 3,
        verses: Some((16, 16)),
    };
    assert!(same_chapter_shape(&main, &mini(), &john_3));

    let mut short_book = mini();
    short_book.books.pop();
    assert!(!same_chapter_shape(&main, &short_book, &john_3));

    let mut short_chapter = mini();
    short_chapter.books[42].chapters[2].pop();
    assert!(!same_chapter_shape(&main, &short_chapter, &john_3));
    let genesis_1 = Reference {
        book: 0,
        chapter: 1,
        verses: None,
    };
    assert!(same_chapter_shape(&main, &short_chapter, &genesis_1));
}

fn nt() -> Bible {
    load(Path::new("tests/fixtures/bible_nt.json")).unwrap()
}

fn at(book: usize, chapter: u32) -> Reference {
    Reference {
        book,
        chapter,
        verses: None,
    }
}

#[test]
fn index_is_a_flat_list_and_drops_unsafe_codes() {
    let json = r#"[
      {"code":"ro_ntr","name":"NTR 2021","abbreviation":"NTR","language":"Romanian",
       "public_domain":false,"copyright":"c","coverage":"full","source":"Romanian2021Bible.xml"},
      {"code":"sq_x","name":"n","abbreviation":"X","language":"Albanian","coverage":"nt"},
      {"code":"aa_y","name":"n","abbreviation":"Y","language":"L","coverage":"later"},
      {"code":"../evil","name":"n","abbreviation":"E","language":"L"}
    ]"#;
    let v = parse_index(json).unwrap();
    assert_eq!(
        v.iter().map(|x| x.code.as_str()).collect::<Vec<_>>(),
        ["ro_ntr", "sq_x", "aa_y"]
    );
    assert_eq!(
        (v[0].public_domain, v[0].coverage),
        (Some(false), Some(Coverage::Full))
    );
    assert_eq!(
        (v[1].public_domain, v[1].coverage),
        (None, Some(Coverage::Nt))
    );
    assert_eq!(v[2].coverage, Some(Coverage::Other));
    assert!(parse_index("\u{feff}[]").unwrap().is_empty());
}

#[test]
fn the_old_thiagobodruk_index_is_an_error_not_a_panic() {
    assert!(parse_index(
        r#"[{"language":"English","versions":[{"name":"KJV","abbreviation":"en_kjv"}]}]"#
    )
    .is_err());
}

#[test]
fn urls_join_the_base() {
    assert_eq!(index_url("https://x/y"), "https://x/y/index.json");
    assert_eq!(index_url("https://x/y/"), "https://x/y/index.json");
    assert_eq!(
        version_url("https://x/y/", "ro_ntr"),
        "https://x/y/ro_ntr.zip"
    );
}

#[test]
fn default_config_points_at_the_bibles_folder() {
    assert_eq!(
        index_url(&Config::default().bibles_url),
        "https://raw.githubusercontent.com/AbelHristodor/lumen-assets/main/bibles/index.json"
    );
}

#[test]
fn old_and_new_file_shapes_both_load() {
    assert_eq!(mini().books.len(), 66);
    assert_eq!(nt().books.len(), 66);
    assert_eq!(nt().code, "bible_nt");
}

#[test]
fn an_empty_verse_is_left_out_and_the_others_keep_their_numbers() {
    let got = verses(&nt(), &at(39, 1));
    assert_eq!(got, vec![(1, "m1".to_string()), (3, "m3".to_string())]);
    let one = Reference {
        book: 39,
        chapter: 1,
        verses: Some((2, 2)),
    };
    assert!(verses(&nt(), &one).is_empty());
}

#[test]
fn a_new_testament_file_has_matthew_and_no_genesis() {
    let b = nt();
    assert!(verses(&b, &at(0, 1)).is_empty());
    assert!(!has_book(&b, 0));
    assert!(has_book(&b, 39));
    assert!(!has_book(&b, 66));
    assert_eq!(first_book(&b), 39);
    assert_eq!(first_book(&mini()), 0);
    assert!(search(&b, "m3", 10).iter().all(|(r, _)| r.book == 39));
}

#[test]
fn an_extra_that_lacks_the_book_is_out_and_one_that_lacks_a_verse_is_out_for_that_verse() {
    let mut main = nt();
    main.books[0].chapters = vec![vec!["g1".into()]];
    main.books[39].chapters[0] = vec!["a".into(), "b".into(), "c".into()];
    assert!(!same_chapter_shape(&main, &nt(), &at(0, 1)));
    assert!(same_chapter_shape(&main, &nt(), &at(39, 1)));
    let merged = merge_versions(
        &verses(&main, &at(39, 1)),
        &[verses(&nt(), &at(39, 1))],
        SEPARATOR_LINE,
    );
    assert_eq!(
        merged,
        vec![(1, "a\nm1".into()), (2, "b".into()), (3, "c\nm3".into())]
    );
}

#[test]
fn next_verse_skips_empty_verses_and_empty_chapters() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 1, 1), Some((1, 3)));
    assert_eq!(next_verse(&b, 39, 1, 3), Some((3, 1)));
}

#[test]
fn next_verse_stops_at_the_end_of_the_book() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 3, 1), None);
    assert_eq!(next_verse(&b, 65, 1, 1), None);
    assert_eq!(next_verse(&b, 99, 1, 1), None);
}

#[test]
fn prev_verse_mirrors_next_verse() {
    let b = nt();
    assert_eq!(prev_verse(&b, 39, 3, 1), Some((1, 3)));
    assert_eq!(prev_verse(&b, 39, 1, 3), Some((1, 1)));
    assert_eq!(prev_verse(&b, 39, 1, 1), None);
}

#[test]
fn a_verse_number_past_the_chapter_still_finds_the_next_chapter() {
    let b = nt();
    assert_eq!(next_verse(&b, 39, 1, 50), Some((3, 1)));
    assert_eq!(prev_verse(&b, 39, 3, 0), Some((1, 3)));
}
