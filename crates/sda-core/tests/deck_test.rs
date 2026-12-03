use sda_core::deck::Deck;
use sda_core::media::Kind;
use sda_core::model::Slide;
use sda_core::resolve::SlideContent;
use std::path::PathBuf;

fn deck() -> Deck {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    d.push(PathBuf::from("b.mp4"), Kind::Video);
    let id = d.push(PathBuf::from("c.pptx"), Kind::Pptx);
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
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    d.push(PathBuf::from("b.mp4"), Kind::Video);
    d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    assert_eq!(
        d.slides(),
        vec![
            SlideContent::Image(PathBuf::from("a.jpg")),
            SlideContent::Video(PathBuf::from("b.mp4")),
        ]
    );
    assert_eq!(d.items()[2].name(), "c.pptx");
}

#[test]
fn a_sound_has_no_slide_and_the_deck_skips_it() {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    let id = d.push(PathBuf::from("song.mp3"), Kind::Audio);
    assert!(d.items()[d.index_of(id).unwrap()].slides.is_empty());
    assert_eq!(
        d.slides(),
        vec![SlideContent::Image(PathBuf::from("a.jpg"))]
    );
}

#[test]
fn slides_flatten_in_item_order_with_ranges() {
    let d = deck();
    assert_eq!(d.slides().len(), 5);
    assert_eq!(d.slide_range(0), 0..1);
    assert_eq!(d.slide_range(1), 1..2);
    assert_eq!(d.slide_range(2), 2..5);
    assert_eq!(d.slide_range(9), 5..5);
    assert_eq!(d.item_of_slide(0), Some(0));
    assert_eq!(d.item_of_slide(4), Some(2));
    assert_eq!(d.item_of_slide(5), None);
}

#[test]
fn the_same_file_can_be_added_twice() {
    let mut d = Deck::default();
    let a = d.push(PathBuf::from("a.jpg"), Kind::Image);
    let b = d.push(PathBuf::from("a.jpg"), Kind::Image);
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
fn a_slide_keeps_its_place_through_a_move() {
    let mut d = deck();
    let at = d.position_of(3).unwrap();
    assert_eq!(at.1, 1, "second page of the pptx");
    d.move_item(2, 0);
    assert_eq!(d.slide_at(at.0, at.1), Some(1));
    // A page past the end lands on the last page of the item.
    assert_eq!(d.slide_at(at.0, 9), Some(2));
}

#[test]
fn an_item_without_slides_has_no_slide_position() {
    let mut d = Deck::default();
    let id = d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    assert_eq!(d.slide_at(id, 0), None);
    assert_eq!(d.remove(0).map(|i| i.id), Some(id));
    assert!(d.is_empty());
    assert!(d.remove(0).is_none());
}
