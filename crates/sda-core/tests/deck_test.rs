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
    let slides: Vec<_> = d.items().iter().map(|i| i.slides.clone()).collect();
    assert_eq!(
        slides,
        vec![
            vec![SlideContent::Image(PathBuf::from("a.jpg"))],
            vec![SlideContent::Video(PathBuf::from("b.mp4"))],
            vec![],
        ]
    );
    assert_eq!(d.items()[2].name(), "c.pptx");
}

#[test]
fn a_sound_has_no_slide() {
    let mut d = Deck::default();
    d.push(PathBuf::from("a.jpg"), Kind::Image);
    let id = d.push(PathBuf::from("song.mp3"), Kind::Audio);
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
    let id = d.push(PathBuf::from("c.pptx"), Kind::Pptx);
    assert_eq!(d.remove(0).map(|i| i.id), Some(id));
    assert!(d.is_empty());
    assert!(d.remove(0).is_none());
}
