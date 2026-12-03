//! The media deck of the Media tab: add, select, remove, clear, present
//! and how a live deck follows edits.

use iced_test::Simulator;
use sda_app::msg::VideosMsg;
use sda_app::msg::videos::LoadedImage;
use sda_app::{App, Msg, Tab};
use sda_core::present::Source;
use std::path::PathBuf;
use std::sync::Arc;

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Videos));
    app
}

fn v(m: VideosMsg) -> Msg {
    Msg::Videos(m)
}

fn add(app: &mut App, names: &[&str]) {
    let paths = names.iter().map(PathBuf::from).collect();
    let _ = app.update(v(VideosMsg::FilesChosen(paths)));
}

fn loaded() -> LoadedImage {
    let px = Arc::new(image::RgbaImage::new(4, 4));
    LoadedImage {
        full: px.clone(),
        thumb: px,
    }
}

fn names(app: &App) -> Vec<String> {
    app.videos.deck.items().iter().map(|i| i.name()).collect()
}

fn abc() -> App {
    let mut app = app();
    add(&mut app, &["a.jpg", "b.jpg", "c.jpg"]);
    app
}

#[test]
fn files_chosen_become_rows_in_order_and_unknown_files_are_counted() {
    let mut app = app();
    add(&mut app, &["b.jpg", "a.mp4", "notes.txt"]);
    assert_eq!(names(&app), ["b.jpg", "a.mp4"]);
    assert_eq!(app.videos.skipped, 1);
    assert_eq!(app.videos.selected, Some(0));
}

#[test]
fn a_folder_adds_its_media_sorted_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["z.png", "A.jpg", "x.txt"] {
        std::fs::write(dir.path().join(f), b"").unwrap();
    }
    let mut app = app();
    let _ = app.update(v(VideosMsg::FilesChosen(vec![dir.path().to_path_buf()])));
    assert_eq!(names(&app), ["A.jpg", "z.png"]);
    assert_eq!(app.videos.skipped, 0);
}

#[test]
fn a_failed_image_keeps_its_row_and_gives_no_slide() {
    let mut app = abc();
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    assert_eq!(app.videos.deck.len(), 3);
    assert_eq!(
        app.videos.deck.items()[0].error.as_deref(),
        Some("bad file")
    );
    assert_eq!(app.videos.deck.slides().len(), 2);
}

#[test]
fn present_sends_the_deck_live_from_the_selected_item() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::Present));
    assert_eq!(app.live.present.source, Source::Deck);
    assert_eq!(app.live.present.slide_count(), 3);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.live.present.title, "b.jpg");
}

#[test]
fn the_selection_and_the_title_follow_the_live_slide() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.videos.selected, Some(1));
    assert_eq!(app.live.present.title, "b.jpg");
    let _ = app.update(Msg::LiveJump(3));
    assert_eq!(app.videos.selected, Some(2));
    assert_eq!(app.live.present.title, "c.jpg");
}

#[test]
fn the_live_item_cannot_be_removed_and_clear_is_off_while_live() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(v(VideosMsg::Remove(1)));
    assert_eq!(app.videos.deck.len(), 3);
    let _ = app.update(v(VideosMsg::Clear));
    let _ = app.update(v(VideosMsg::Clear));
    assert_eq!(app.videos.deck.len(), 3);
    // Removing the item before it keeps the live slide on screen.
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slide_count(), 2);
}

#[test]
fn a_deck_edit_while_live_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(v(VideosMsg::MoveSelected(-1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    assert_eq!(app.live.present.index, 0, "b.jpg is still on screen");
    assert_eq!(app.videos.selected, Some(0));
    add(&mut app, &["d.jpg"]);
    assert_eq!(app.live.present.slide_count(), 4);
}

#[test]
fn clear_asks_once() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.confirm_clear);
    assert_eq!(app.videos.deck.len(), 3);
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.deck.is_empty());
    assert_eq!(app.videos.selected, None);
    assert!(!app.videos.confirm_clear);
}

#[test]
fn a_loaded_image_reaches_a_live_deck() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Ok(loaded()))));
    assert!(app.live.bitmaps.contains_key(&PathBuf::from("a.jpg")));
    assert!(app.videos.thumbs.contains_key(&id));
}

#[test]
fn remove_selected_moves_the_selection_to_the_next_row() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(names(&app), ["a.jpg", "c.jpg"]);
    assert_eq!(app.videos.selected, Some(1));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(app.videos.selected, Some(0));
    let _ = app.update(v(VideosMsg::RemoveSelected));
    assert_eq!(app.videos.selected, None);
}

#[test]
fn move_selection_clamps_at_both_ends() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::MoveSelection(-1)));
    assert_eq!(app.videos.selected, Some(0));
    let _ = app.update(v(VideosMsg::MoveSelection(5)));
    assert_eq!(app.videos.selected, Some(2));
}

#[test]
fn a_note_on_the_live_item_is_cleared_again() {
    use sda_app::state::videos::{clear_live_note, note_live};
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    note_live(&mut app, "Invalid data".into());
    assert_eq!(
        app.videos.deck.items()[1].note.as_deref(),
        Some("Invalid data")
    );
    assert_eq!(app.videos.deck.items()[0].note, None);
    clear_live_note(&mut app);
    assert_eq!(app.videos.deck.items()[1].note, None);
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn an_empty_deck_shows_the_drop_hint_and_add_files() {
    let app = app();
    let mut ui = Simulator::new(app.view_operator());
    let s = &app.core.strings;
    assert!(ui.find(&*s.media_add).is_ok());
    assert!(ui.find(&*s.media_drop_hint).is_ok());
    assert!(ui.find(&*s.play).is_err());
    assert!(ui.find(&*s.videos_download.to_uppercase()).is_ok());
}

#[test]
fn rows_show_the_name_and_the_load_error() {
    let mut app = abc();
    let id = app.videos.deck.items()[1].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("a.jpg").is_ok());
    assert!(ui.find("b.jpg").is_ok());
    assert!(ui.find("bad file").is_ok());
    assert!(ui.find(&*app.core.strings.media_drop_hint).is_err());
}

#[test]
fn clicking_a_row_selects_it() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click("c.jpg").unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(app.videos.selected, Some(2));
}

#[test]
fn the_clear_button_asks_before_it_clears() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.media_clear).unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.media_clear_confirm).unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.videos.deck.is_empty());
}

#[test]
fn the_skipped_count_is_shown() {
    let mut app = app();
    add(&mut app, &["a.jpg", "notes.txt", "todo.md"]);
    let line = app.core.strings.media_skipped_fmt.replace("{}", "2");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*line).is_ok());
}

#[test]
fn a_failed_item_shows_its_error_in_the_preview_and_never_opening() {
    let mut app = abc();
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    assert!(!sda_app::state::videos::preview_waiting(&app));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.videos_opening).is_err());
    assert!(ui.find("bad file").is_ok());
}

#[test]
fn an_image_that_is_not_decoded_yet_shows_opening() {
    let app = abc();
    assert!(sda_app::state::videos::preview_waiting(&app));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.videos_opening).is_ok());
}

#[test]
fn dragging_a_row_reorders_at_once_and_release_ends_the_drag() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    assert!(app.videos.drag.is_some());
    let _ = app.update(v(VideosMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(app.videos.selected, Some(2));
    let _ = app.update(v(VideosMsg::Enter(1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let _ = app.update(v(VideosMsg::Release));
    assert!(app.videos.drag.is_none());
    // No drag runs, so entering a row does nothing.
    let _ = app.update(v(VideosMsg::Enter(0)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
}

#[test]
fn escape_cancels_a_drag_and_restores_the_order() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Enter(2)));
    let _ = app.update(Msg::Clear);
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
    assert!(app.videos.drag.is_none());
    assert_eq!(app.videos.selected, Some(0));
}

#[test]
fn a_press_without_a_move_is_a_plain_select() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(1)));
    let _ = app.update(v(VideosMsg::Release));
    assert_eq!(app.videos.selected, Some(1));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn a_drag_on_a_live_deck_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(app.live.present.index, 1, "c.jpg is still on screen");
}

#[test]
fn a_dropped_file_adds_a_row_and_opens_the_media_tab() {
    let mut app = App::for_test();
    let operator = app.operator;
    let _ = app.update(Msg::FilesHover(operator, true));
    assert!(app.videos.hover);
    let _ = app.update(Msg::FileDropped(operator, PathBuf::from("a.jpg")));
    assert_eq!(app.tab, Tab::Videos);
    assert_eq!(names(&app), ["a.jpg"]);
    assert!(!app.videos.hover);
    // A drop on another window is ignored.
    let other = iced::window::Id::unique();
    let _ = app.update(Msg::FileDropped(other, PathBuf::from("b.jpg")));
    assert_eq!(app.videos.deck.len(), 1);
}

#[test]
fn a_left_release_ends_the_row_drag_on_the_media_tab_only() {
    use sda_app::msg::BibleMsg;
    let release = || {
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
            iced::mouse::Button::Left,
        ))
    };
    let id = iced::window::Id::unique();
    let status = iced::event::Status::Ignored;
    assert!(matches!(
        sda_app::shortcuts::filter(release(), status, id, Tab::Videos),
        Some(Msg::Videos(VideosMsg::Release))
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(release(), status, id, Tab::Bible),
        Some(Msg::Bible(BibleMsg::Release))
    ));
}

#[test]
fn a_tab_change_ends_a_row_drag() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(Msg::Tab(Tab::Present));
    assert!(app.videos.drag.is_none());
    let _ = app.update(Msg::Tab(Tab::Videos));
    let _ = app.update(v(VideosMsg::Enter(2)));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn clear_and_remove_leave_no_dangling_drag() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    // The dragged item is gone, so entering a row moves nothing.
    let _ = app.update(v(VideosMsg::Enter(1)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    let _ = app.update(v(VideosMsg::Press(0)));
    let _ = app.update(v(VideosMsg::Clear));
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.drag.is_none());
    assert!(app.videos.deck.is_empty());
}

use iced::keyboard::{self, Key, key::Named};

fn key(key: Key, modifiers: keyboard::Modifiers, tab: Tab) -> Option<Msg> {
    let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    });
    sda_app::shortcuts::filter(
        event,
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
        tab,
    )
}

#[test]
fn media_tab_keys_map_to_deck_messages() {
    let none = keyboard::Modifiers::default();
    let cmd = keyboard::Modifiers::COMMAND;
    let media = Tab::Videos;
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), none, media),
        Some(Msg::Videos(VideosMsg::MoveSelection(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), none, media),
        Some(Msg::Videos(VideosMsg::MoveSelection(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), cmd, media),
        Some(Msg::Videos(VideosMsg::MoveSelected(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), cmd, media),
        Some(Msg::Videos(VideosMsg::MoveSelected(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::Delete), none, media),
        Some(Msg::Videos(VideosMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Named(Named::Backspace), none, media),
        Some(Msg::Videos(VideosMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Character("i".into()), cmd, media),
        Some(Msg::Videos(VideosMsg::Add))
    ));
    assert!(matches!(
        key(Key::Character("[".into()), none, media),
        Some(Msg::Videos(VideosMsg::Step(-10)))
    ));
    assert!(matches!(
        key(Key::Character("]".into()), none, media),
        Some(Msg::Videos(VideosMsg::Step(10)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowRight), none, media),
        Some(Msg::LiveNext)
    ));
}

#[test]
fn the_other_tabs_keep_their_keys() {
    let none = keyboard::Modifiers::default();
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), none, Tab::Present),
        Some(Msg::MoveSelection(-1))
    ));
    assert!(key(Key::Named(Named::Delete), none, Tab::Present).is_none());
    assert!(key(Key::Named(Named::ArrowUp), none, Tab::Bible).is_none());
    assert!(matches!(
        key(Key::Character("[".into()), none, Tab::Bible),
        Some(Msg::Bible(_))
    ));
}

#[test]
fn keyboard_reorder_and_remove_work_on_the_deck() {
    let mut app = abc();
    let cmd = keyboard::Modifiers::COMMAND;
    let none = keyboard::Modifiers::default();
    let down = key(Key::Named(Named::ArrowDown), cmd, Tab::Videos).unwrap();
    let _ = app.update(down);
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let delete = key(Key::Named(Named::Delete), none, Tab::Videos).unwrap();
    let _ = app.update(delete);
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
}

use sda_core::resolve::SlideContent;
use std::path::Path;

/// A hymn with five pages.
fn pptx() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/001.pptx"
    ))
}

/// A deck of `a.jpg` and the parsed fixture. Returns the pptx item id and
/// its page count.
fn with_pptx() -> (App, u64, usize) {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(VideosMsg::FilesChosen(vec![pptx()])));
    let id = app.videos.deck.items()[1].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let pages = slides.len();
    assert!(pages > 1, "the fixture needs two pages");
    let _ = app.update(v(VideosMsg::PptxParsed(id, Ok(slides))));
    (app, id, pages)
}

fn rendered(pages: usize) -> Vec<(PathBuf, Arc<image::RgbaImage>)> {
    (0..pages)
        .map(|i| {
            (
                PathBuf::from(format!("/cache/{i}.png")),
                Arc::new(image::RgbaImage::new(16, 9)),
            )
        })
        .collect()
}

#[test]
fn a_parsed_pptx_adds_one_slide_per_page() {
    let (mut app, _, pages) = with_pptx();
    assert_eq!(app.videos.deck.slide_range(1), 1..1 + pages);
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    assert_eq!(app.live.present.slide_count(), 1 + pages);
    assert_eq!(app.live.present.index, 1);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Styled(_))
    ));
}

#[test]
fn rendered_pages_replace_the_parsed_ones_and_keep_the_live_page() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 2);
    let _ = app.update(v(VideosMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(matches!(
        app.videos.deck.items()[1].slides[0],
        SlideContent::Bitmap(_)
    ));
    assert_eq!(app.live.present.index, 2);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Bitmap(p)) if p.ends_with("1.png")
    ));
    assert!(app.live.bitmaps.contains_key(Path::new("/cache/1.png")));
    assert!(app.videos.thumbs.contains_key(&id));
}

#[test]
fn a_failed_render_keeps_the_parsed_pages_and_notes_the_reason() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PptxRendered(id, Err("no converter".into()))));
    let item = &app.videos.deck.items()[1];
    assert_eq!(item.slides.len(), pages);
    assert_eq!(item.note.as_deref(), Some("no converter"));
    assert!(item.error.is_none());
}

#[test]
fn a_pptx_that_cannot_be_parsed_keeps_its_row_with_the_error() {
    let mut app = app();
    let _ = app.update(v(VideosMsg::FilesChosen(vec![PathBuf::from(
        "broken.pptx",
    )])));
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::PptxParsed(id, Err("read zip".into()))));
    assert_eq!(app.videos.deck.len(), 1);
    assert_eq!(
        app.videos.deck.items()[0].error.as_deref(),
        Some("read zip")
    );
    assert!(app.videos.deck.slides().is_empty());
}

#[test]
fn a_pptx_page_has_a_preview_scene() {
    let (mut app, _, _) = with_pptx();
    let _ = app.update(v(VideosMsg::Select(1)));
    let scene = sda_app::state::videos::preview_scene(&app).expect("a parsed page previews");
    assert!(matches!(scene.current, Some(sda_render::Layer::Text(_))));
}

#[test]
fn pptx_renders_run_one_at_a_time() {
    use sda_app::state::videos::renders;
    let mut app = app();
    // A converter that is never run. Tests drop every task.
    app.core.converter = Some(sda_core::asis::Converter::LibreOffice(PathBuf::from(
        "/no/soffice",
    )));
    let _ = app.update(v(VideosMsg::FilesChosen(vec![pptx(), pptx()])));
    let ids = app.videos.deck.ids();
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let _ = app.update(v(VideosMsg::PptxParsed(ids[0], Ok(slides.clone()))));
    let _ = app.update(v(VideosMsg::PptxParsed(ids[1], Ok(slides))));
    assert_eq!(renders(&app), (true, 1), "the second copy waits");
    let _ = app.update(v(VideosMsg::PptxRendered(ids[0], Err("x".into()))));
    assert_eq!(renders(&app), (true, 0), "the second copy runs now");
    let _ = app.update(v(VideosMsg::PptxRendered(ids[1], Err("x".into()))));
    assert_eq!(renders(&app), (false, 0));
}

#[test]
fn a_render_for_a_removed_row_is_dropped_and_remove_frees_the_pages() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(app.videos.images.contains_key(Path::new("/cache/0.png")));
    let _ = app.update(v(VideosMsg::Remove(1)));
    assert!(!app.videos.images.contains_key(Path::new("/cache/0.png")));
    assert!(!app.videos.thumbs.contains_key(&id));
    // A late result for the row that is gone stores nothing.
    let _ = app.update(v(VideosMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(!app.videos.images.contains_key(Path::new("/cache/0.png")));
    assert!(!app.videos.thumbs.contains_key(&id));
}

#[test]
fn two_rows_of_one_file_share_their_pages_until_both_are_gone() {
    let mut app = app();
    let _ = app.update(v(VideosMsg::FilesChosen(vec![pptx(), pptx()])));
    let ids = app.videos.deck.ids();
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let pages = slides.len();
    for id in &ids {
        let _ = app.update(v(VideosMsg::PptxParsed(*id, Ok(slides.clone()))));
        let _ = app.update(v(VideosMsg::PptxRendered(*id, Ok(rendered(pages)))));
    }
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert!(app.videos.images.contains_key(Path::new("/cache/0.png")));
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert!(!app.videos.images.contains_key(Path::new("/cache/0.png")));
}

#[test]
fn a_live_item_that_fails_shows_the_next_item_in_its_place() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    let id = app.videos.deck.items()[1].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.live.present.title, "c.jpg");
    assert_eq!(app.videos.selected, Some(2));
}

#[test]
fn a_failed_last_live_item_shows_the_one_before() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let id = app.videos.deck.items()[2].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Err("bad file".into()))));
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.live.present.title, "b.jpg");
}

#[test]
fn present_on_a_row_without_slides_puts_nothing_live() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(VideosMsg::FilesChosen(vec![pptx()])));
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::Present));
    assert_ne!(app.live.present.source, Source::Deck);
    assert_eq!(app.live.present.slide_count(), 0);
}

#[test]
fn a_probe_for_a_removed_video_row_is_dropped() {
    let mut app = app();
    add(&mut app, &["a.jpg", "v.mp4"]);
    let id = app.videos.deck.items()[1].id;
    let _ = app.update(v(VideosMsg::Remove(1)));
    let frame = Arc::new(image::RgbaImage::new(4, 4));
    let probed = Ok((std::time::Duration::from_secs(3), Some(frame)));
    let _ = app.update(v(VideosMsg::VideoProbed(id, probed)));
    assert!(!app.videos.thumbs.contains_key(&id));
    assert!(!app.videos.durations.contains_key(&id));
}

#[test]
fn a_sound_is_a_row_that_opens_a_player_like_a_video() {
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let item = &app.videos.deck.items()[1];
    assert_eq!(item.kind, sda_core::media::Kind::Audio);
    assert_eq!(app.videos.deck.slides().len(), 2);
    assert!(!app.videos.opening, "the image row opens no player");
    let _ = app.update(v(VideosMsg::Select(1)));
    assert!(app.videos.opening, "the sound row opens a player");
    assert_eq!(app.videos.selected, Some(1));
}

#[test]
fn a_sound_probe_stores_the_duration_and_no_thumb() {
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.videos.deck.items()[0].id;
    let probed = Ok((std::time::Duration::from_secs(3), None));
    let _ = app.update(v(VideosMsg::VideoProbed(id, probed)));
    assert_eq!(
        app.videos.durations.get(&id),
        Some(&std::time::Duration::from_secs(3))
    );
    assert!(!app.videos.thumbs.contains_key(&id));
    assert!(app.videos.deck.items()[0].error.is_none());
}

#[test]
fn deck_edits_that_keep_the_live_item_leave_the_selection_alone() {
    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    let _ = app.update(v(VideosMsg::Select(2)));
    let id = app.videos.deck.items()[1].id;
    let _ = app.update(v(VideosMsg::ImageLoaded(id, Ok(loaded()))));
    assert_eq!(app.videos.selected, Some(2));

    let mut app = abc();
    let _ = app.update(v(VideosMsg::PresentFrom(2)));
    let _ = app.update(v(VideosMsg::Remove(0)));
    assert_eq!(app.videos.selected, Some(1));
}

#[test]
fn removing_an_image_keeps_a_page_another_row_lists() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(VideosMsg::PptxRendered(id, Ok(rendered(pages)))));
    add(&mut app, &["/cache/0.png"]);
    assert_eq!(app.videos.deck.len(), 3);
    let _ = app.update(v(VideosMsg::Remove(2)));
    assert_eq!(app.videos.deck.len(), 2);
    // The pptx row still lists this file as its first page.
    assert!(app.videos.images.contains_key(Path::new("/cache/0.png")));
}
