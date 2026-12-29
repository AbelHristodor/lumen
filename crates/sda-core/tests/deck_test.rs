use sda_core::deck::Deck;
use sda_core::media::Kind;
use sda_core::model::Slide;
use sda_core::program::Point;
use sda_core::resolve::SlideContent;
use std::path::{Path, PathBuf};

fn file(name: &str, kind: Kind) -> Point {
    Point::file(PathBuf::from(name), kind)
}

fn deck() -> Deck {
    let mut d = Deck::default();
    d.insert(usize::MAX, file("a.jpg", Kind::Image));
    d.insert(usize::MAX, file("b.mp4", Kind::Video));
    let id = d.insert(usize::MAX, file("c.pptx", Kind::Pptx));
    d.item_mut(id).unwrap().slides = vec![
        SlideContent::Styled(Slide::default()),
        SlideContent::Styled(Slide::default()),
        SlideContent::Styled(Slide::default()),
    ];
    d
}

#[test]
fn an_image_and_a_video_are_one_slide_and_a_pptx_starts_empty() {
    let mut d = Deck::default();
    d.insert(usize::MAX, file("a.jpg", Kind::Image));
    d.insert(usize::MAX, file("b.mp4", Kind::Video));
    d.insert(usize::MAX, file("c.pptx", Kind::Pptx));
    let slides: Vec<_> = d.items().iter().map(|i| i.slides.clone()).collect();
    assert_eq!(
        slides,
        vec![
            vec![SlideContent::Image(PathBuf::from("a.jpg"))],
            vec![SlideContent::Video(PathBuf::from("b.mp4"))],
            vec![],
        ]
    );
    assert_eq!(d.items()[2].path(), Some(Path::new("c.pptx")));
}

#[test]
fn a_sound_has_no_slide() {
    let mut d = Deck::default();
    d.insert(usize::MAX, file("a.jpg", Kind::Image));
    let id = d.insert(usize::MAX, file("song.mp3", Kind::Audio));
    assert!(d.items()[d.index_of(id).unwrap()].slides.is_empty());
}

#[test]
fn each_item_keeps_its_own_slides_in_item_order() {
    let d = deck();
    let counts: Vec<usize> = d.items().iter().map(|i| i.slides.len()).collect();
    assert_eq!(counts, [1, 1, 3]);
}

#[test]
fn the_same_file_can_be_added_twice() {
    let mut d = Deck::default();
    let a = d.insert(usize::MAX, file("a.jpg", Kind::Image));
    let b = d.insert(usize::MAX, file("a.jpg", Kind::Image));
    assert_ne!(a, b);
    assert_eq!(d.len(), 2);
}

#[test]
fn move_item_works_at_both_ends_and_ignores_bad_indexes() {
    let mut d = deck();
    let ids = d.ids();
    d.move_item(0, 2);
    assert_eq!(d.ids(), [ids[1], ids[2], ids[0]]);
    d.move_item(2, 0);
    assert_eq!(d.ids(), ids);
    d.move_item(0, 7);
    d.move_item(7, 0);
    assert_eq!(d.ids(), ids);
}

#[test]
fn reorder_restores_an_earlier_order() {
    let mut d = deck();
    let before = d.ids();
    d.move_item(2, 0);
    d.reorder(&before);
    assert_eq!(d.ids(), before);
}

#[test]
fn an_item_keeps_its_slides_through_a_move() {
    let mut d = deck();
    let id = d.items()[2].id;
    d.move_item(2, 0);
    assert_eq!(d.index_of(id), Some(0));
    assert_eq!(d.items()[0].slides.len(), 3);
}

#[test]
fn remove_takes_the_item_and_ignores_a_bad_index() {
    let mut d = Deck::default();
    let id = d.insert(usize::MAX, file("c.pptx", Kind::Pptx));
    assert_eq!(d.remove(0).map(|i| i.id), Some(id));
    assert!(d.is_empty());
    assert!(d.remove(0).is_none());
}

fn paths(d: &Deck) -> Vec<&Path> {
    d.items().iter().filter_map(|i| i.path()).collect()
}

#[test]
fn insert_puts_a_point_at_the_index_and_clamps() {
    let mut d = Deck::default();
    d.insert(0, file("a.jpg", Kind::Image));
    d.insert(1, file("b.jpg", Kind::Image));
    d.insert(1, file("c.jpg", Kind::Image));
    d.insert(99, file("d.jpg", Kind::Image));
    let want = ["a.jpg", "c.jpg", "b.jpg", "d.jpg"].map(Path::new);
    assert_eq!(paths(&d), want);
}

#[test]
fn points_round_trip_through_a_deck() {
    let points = vec![
        file("a.jpg", Kind::Image),
        Point::Bible {
            version: "en_kjv".into(),
            book: 42,
            chapter: 3,
            verses: vec![16],
        },
        file("s.mp3", Kind::Audio),
    ];
    let d = Deck::from_points(points.clone(), 7);
    assert_eq!(d.points(), points);
    assert_eq!(d.ids(), [7, 8, 9]);
    assert_eq!(d.next_id(), 10);
    assert_eq!(
        d.items()[0].slides,
        [SlideContent::Image(PathBuf::from("a.jpg"))]
    );
}

#[test]
fn a_taken_id_is_never_given_to_a_later_item() {
    let mut d = deck();
    let taken = d.take_id();
    let later = d.insert(usize::MAX, file("d.jpg", Kind::Image));
    assert!(!d.ids().contains(&taken));
    assert_ne!(later, taken);
    let next = Deck::from_points(d.points(), d.next_id());
    assert!(!next.ids().contains(&taken));
}
