use sda_core::richtext::{Block, Span};
use sda_core::theme::Rgba;

fn bold(text: &str, start: usize, end: usize) -> Block {
    Block {
        text: text.into(),
        spans: vec![Span {
            start,
            end,
            bold: true,
            color: None,
        }],
    }
}

fn ranges(b: &Block) -> Vec<(usize, usize)> {
    b.spans.iter().map(|s| (s.start, s.end)).collect()
}

#[test]
fn typing_inside_a_bold_word_grows_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora zeXce azi");
    assert_eq!(ranges(&b), [(4, 9)]);
}

#[test]
fn typing_at_the_end_of_a_bold_word_joins_it_and_at_its_start_does_not() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora zeceX azi");
    assert_eq!(ranges(&b), [(4, 9)]);
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora Xzece azi");
    assert_eq!(ranges(&b), [(5, 9)]);
}

#[test]
fn typing_before_a_span_shifts_it_and_after_it_leaves_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("La ora zece azi");
    assert_eq!(ranges(&b), [(7, 11)]);
    b.retext("La ora zece azi!");
    assert_eq!(ranges(&b), [(7, 11)]);
}

#[test]
fn deleting_a_whole_span_drops_it_and_half_of_it_shrinks_it() {
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora  azi");
    assert!(b.spans.is_empty());
    let mut b = bold("ora zece azi", 4, 8);
    b.retext("ora ze azi");
    assert_eq!(ranges(&b), [(4, 6)]);
}

#[test]
fn a_change_across_two_spans_keeps_what_is_outside_it() {
    let mut b = Block {
        text: "unu doi trei".into(),
        spans: vec![
            Span {
                start: 0,
                end: 3,
                bold: true,
                color: None,
            },
            Span {
                start: 8,
                end: 12,
                bold: true,
                color: None,
            },
        ],
    };
    // "nu doi tr" becomes "X".
    b.retext("uXei");
    assert_eq!(ranges(&b), [(0, 1), (2, 4)]);
    assert_eq!(
        b.runs().iter().map(|r| r.0.as_str()).collect::<Vec<_>>(),
        ["u", "X", "ei"]
    );
}

#[test]
fn replacing_everything_drops_every_span() {
    let mut b = bold("ora zece", 4, 8);
    b.retext("altceva");
    assert!(b.spans.is_empty());
    b.retext("");
    assert!(b.spans.is_empty() && b.is_empty());
}

#[test]
fn offsets_count_characters_so_romanian_letters_work() {
    let mut b = Block {
        text: "Școala de Sabat".into(),
        spans: vec![],
    };
    b.set_bold(0..6, true);
    assert_eq!(b.runs()[0], ("Școala".to_string(), true, None));
    b.retext("Școala ’de Sabat");
    assert_eq!(b.runs()[0].0, "Școala");
    b.retext("ȘȘcoala ’de Sabat");
    assert_eq!(b.runs()[0].0, "ȘȘcoala");
}

#[test]
fn bold_on_a_range_splits_and_merges_spans() {
    let mut b = Block {
        text: "unu doi trei".into(),
        spans: vec![],
    };
    b.set_bold(4..7, true);
    b.set_bold(0..4, true);
    assert_eq!(ranges(&b), [(0, 7)], "touching spans of one style are one");
    b.set_bold(2..5, false);
    assert_eq!(ranges(&b), [(0, 2), (5, 7)]);
    assert!(b.all_bold(5..7));
    assert!(!b.all_bold(4..7));
    assert!(!b.all_bold(3..3));
}

#[test]
fn color_and_bold_live_on_the_same_characters_and_clear_removes_both() {
    let red = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let mut b = Block {
        text: "unu doi trei".into(),
        spans: vec![],
    };
    b.set_bold(0..7, true);
    b.set_color(4..12, Some(red));
    assert_eq!(
        b.runs(),
        [
            ("unu ".to_string(), true, None),
            ("doi".to_string(), true, Some(red)),
            (" trei".to_string(), false, Some(red)),
        ]
    );
    b.clear(0..12);
    assert!(b.spans.is_empty());
}

#[test]
fn normalize_repairs_spans_from_a_bad_file() {
    let mut b = Block {
        text: "abc".into(),
        spans: vec![
            Span {
                start: 2,
                end: 99,
                bold: true,
                color: None,
            },
            Span {
                start: 1,
                end: 1,
                bold: true,
                color: None,
            },
            Span {
                start: 0,
                end: 2,
                bold: true,
                color: None,
            },
        ],
    };
    b.normalize();
    assert_eq!(ranges(&b), [(0, 3)]);
}

#[test]
fn runs_cover_the_whole_text_in_order() {
    let b = bold("ora zece azi", 4, 8);
    let joined: String = b.runs().iter().map(|r| r.0.as_str()).collect();
    assert_eq!(joined, b.text);
    assert_eq!(Block::default().runs(), []);
}
