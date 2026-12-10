//! The deck of the Program tab: add, select, remove, clear, go live one
//! point at a time and how the live point follows edits.

use iced_test::Simulator;
use sda_app::msg::ProgramMsg;
use sda_app::msg::program::LoadedImage;
use sda_app::state::program::live_item;
use sda_app::{App, Msg, Tab};
use sda_core::present::Source;
use std::path::PathBuf;
use std::sync::Arc;

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn add(app: &mut App, names: &[&str]) {
    let paths = names.iter().map(PathBuf::from).collect();
    let _ = app.update(v(ProgramMsg::FilesChosen(paths)));
}

fn loaded() -> LoadedImage {
    let px = Arc::new(image::RgbaImage::new(4, 4));
    LoadedImage {
        full: px.clone(),
        thumb: px,
    }
}

fn names(app: &App) -> Vec<String> {
    let deck = app.program.deck.items();
    deck.iter()
        .map(|i| sda_app::state::program::title(app, i))
        .collect()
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
    assert_eq!(app.program.skipped, 1);
    assert_eq!(app.program.selected, Some(1));
}

#[test]
fn a_folder_adds_its_media_sorted_by_name() {
    let dir = tempfile::tempdir().unwrap();
    for f in ["z.png", "A.jpg", "x.txt"] {
        std::fs::write(dir.path().join(f), b"").unwrap();
    }
    let mut app = app();
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![dir.path().to_path_buf()])));
    assert_eq!(names(&app), ["A.jpg", "z.png"]);
    assert_eq!(app.program.skipped, 0);
}

#[test]
fn a_failed_image_keeps_its_row_and_gives_no_slide() {
    let mut app = abc();
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Err("bad file".into()))));
    assert_eq!(app.program.deck.len(), 3);
    assert_eq!(
        app.program.deck.items()[0].error.as_deref(),
        Some("bad file")
    );
    assert!(app.program.deck.items()[0].slides.is_empty());
}

fn title(app: &App) -> &str {
    &app.live.present.title
}

#[test]
fn go_live_shows_only_the_slides_of_that_point() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::GoLive));
    assert_eq!(app.live.present.source, Source::Program);
    assert_eq!(app.live.present.slide_count(), 1);
    assert_eq!(title(&app), "b.jpg");
    assert_eq!(app.live.present.point, Some(app.program.deck.items()[1].id));
}

#[test]
fn right_on_the_last_slide_stays_on_the_point() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(title(&app), "a.jpg");
    assert_eq!(app.program.selected, Some(0));
    assert_eq!(live_item(&app), Some(0));
}

#[test]
fn next_point_walks_the_program_and_stops_at_the_end() {
    let mut app = abc();
    let ids = app.program.deck.ids();
    for want in ["a.jpg", "b.jpg", "c.jpg"] {
        let _ = app.update(v(ProgramMsg::NextPoint));
        assert_eq!(title(&app), want);
    }
    assert_eq!(app.program.done, [ids[0], ids[1]].into_iter().collect());
    assert_eq!(app.program.selected, Some(2));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "c.jpg");
    assert_eq!(app.program.place, Some(ids[2]));
}

#[test]
fn next_point_on_an_empty_program_does_nothing() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::NextPoint));
    let _ = app.update(v(ProgramMsg::PrevPoint));
    assert!(!app.live.present.is_loaded());
    assert_eq!(app.program.place, None);
}

#[test]
fn next_point_skips_a_point_that_failed() {
    let mut app = abc();
    let b = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(b, Err("bad file".into()))));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "a.jpg");
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "c.jpg");
}

#[test]
fn removing_the_live_point_keeps_the_projector_and_next_takes_the_follower() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::Remove(1)));
    assert_eq!(title(&app), "b.jpg");
    assert!(app.live.present.is_loaded());
    assert_eq!(names(&app), ["a.jpg", "c.jpg"]);
    assert_eq!(live_item(&app), None);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "c.jpg");
}

#[test]
fn removing_the_first_live_point_starts_next_point_over() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert_eq!(app.program.place, None);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "b.jpg");
}

#[test]
fn a_live_point_that_fails_keeps_the_projector() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let b = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(b, Err("bad file".into()))));
    assert!(app.live.present.is_loaded());
    assert_eq!(title(&app), "b.jpg");
}

#[test]
fn prev_point_goes_back_one() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let _ = app.update(v(ProgramMsg::PrevPoint));
    assert_eq!(title(&app), "b.jpg");
    assert_eq!(app.program.selected, Some(1));
    let _ = app.update(v(ProgramMsg::PrevPoint));
    let _ = app.update(v(ProgramMsg::PrevPoint));
    assert_eq!(title(&app), "a.jpg", "the first point stays");
}

#[test]
fn clear_works_while_a_point_is_live() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.deck.is_empty());
    assert_eq!(title(&app), "b.jpg");
    assert_eq!(app.program.place, None);
}

#[test]
fn a_hymn_from_the_hymns_tab_does_not_move_the_place() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(0));
    let _ = app.update(Msg::GoLive);
    assert!(matches!(app.live.present.source, Source::Hymn(_)));
    assert_eq!(live_item(&app), None);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(title(&app), "b.jpg");
}

#[test]
fn the_live_strip_names_the_place() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("point 2 of 3").is_ok());
}

#[test]
fn the_next_point_button_goes_live_on_the_next_point() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.program_next_point).unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(title(&app), "a.jpg");
}

#[test]
fn a_deck_edit_while_live_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::MoveSelected(-1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    assert_eq!(title(&app), "b.jpg");
    assert_eq!(live_item(&app), Some(0));
    assert_eq!(app.program.selected, Some(0));
    add(&mut app, &["d.jpg"]);
    assert_eq!(app.live.present.slide_count(), 1);
}

#[test]
fn clear_asks_once() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.confirm_clear);
    assert_eq!(app.program.deck.len(), 3);
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.deck.is_empty());
    assert_eq!(app.program.selected, None);
    assert!(!app.program.confirm_clear);
}

#[test]
fn a_loaded_image_reaches_a_live_deck() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Ok(loaded()))));
    assert!(app.live.bitmaps.contains_key(&PathBuf::from("a.jpg")));
    assert!(app.program.thumbs.contains_key(&id));
}

#[test]
fn remove_selected_moves_the_selection_to_the_next_row() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::RemoveSelected));
    assert_eq!(names(&app), ["a.jpg", "c.jpg"]);
    assert_eq!(app.program.selected, Some(1));
    let _ = app.update(v(ProgramMsg::RemoveSelected));
    assert_eq!(app.program.selected, Some(0));
    let _ = app.update(v(ProgramMsg::RemoveSelected));
    assert_eq!(app.program.selected, None);
}

#[test]
fn move_selection_clamps_at_both_ends() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::MoveSelection(-5)));
    assert_eq!(app.program.selected, Some(0));
    let _ = app.update(v(ProgramMsg::MoveSelection(5)));
    assert_eq!(app.program.selected, Some(2));
}

#[test]
fn a_note_on_the_live_item_is_cleared_again() {
    use sda_app::state::program::{clear_live_note, note_live};
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    note_live(&mut app, "Invalid data".into());
    assert_eq!(
        app.program.deck.items()[1].note.as_deref(),
        Some("Invalid data")
    );
    assert_eq!(app.program.deck.items()[0].note, None);
    clear_live_note(&mut app);
    assert_eq!(app.program.deck.items()[1].note, None);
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
    // Add files is an icon button. Its name is in the tooltip.
    let add_files =
        iced_test::selector::id(iced::widget::Id::new(sda_app::view::program::ADD_FILES_ID));
    assert!(ui.find(add_files).is_ok());
    assert!(ui.find(&*s.program_empty).is_ok());
    assert!(ui.find(&*s.play).is_err());
    assert!(ui.find(&*s.videos_download.to_uppercase()).is_err());
}

#[test]
fn rows_show_the_name_and_the_load_error() {
    let mut app = abc();
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Err("bad file".into()))));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("a.jpg").is_ok());
    assert!(ui.find("b.jpg").is_ok());
    assert!(ui.find("bad file").is_ok());
    assert!(ui.find(&*app.core.strings.program_empty).is_err());
}

#[test]
fn clicking_a_row_selects_it() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click("c.jpg").unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(app.program.selected, Some(2));
}

#[test]
fn the_clear_button_asks_before_it_clears() {
    let mut app = abc();
    let mut ui = Simulator::new(app.view_operator());
    // Clear is an icon button until it asks.
    ui.click(iced_test::selector::id(iced::widget::Id::new(
        sda_app::view::program::CLEAR_ID,
    )))
    .unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.program_clear_list).unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.program.deck.is_empty());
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
    let _ = app.update(v(ProgramMsg::Select(0)));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Err("bad file".into()))));
    assert!(!sda_app::state::program::preview_waiting(&app));
    // The explorer says Opening too until its folder read lands.
    let seq = app.explorer.seq;
    let _ = app.update(Msg::Explorer(sda_app::msg::ExplorerMsg::Listed(
        seq,
        Ok(Default::default()),
    )));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.videos_opening).is_err());
    assert!(ui.find("bad file").is_ok());
}

#[test]
fn an_image_that_is_not_decoded_yet_shows_opening() {
    let app = abc();
    assert!(sda_app::state::program::preview_waiting(&app));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.videos_opening).is_ok());
}

#[test]
fn dragging_a_row_reorders_at_once_and_release_ends_the_drag() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Press(0)));
    assert!(app.program.drag.is_some());
    let _ = app.update(v(ProgramMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(app.program.selected, Some(2));
    let _ = app.update(v(ProgramMsg::Enter(1)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let _ = app.update(v(ProgramMsg::Release));
    assert!(app.program.drag.is_none());
    // No drag runs, so entering a row does nothing.
    let _ = app.update(v(ProgramMsg::Enter(0)));
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
}

#[test]
fn escape_cancels_a_drag_and_restores_the_order() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Press(0)));
    let _ = app.update(v(ProgramMsg::Enter(2)));
    let _ = app.update(Msg::Clear);
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
    assert!(app.program.drag.is_none());
    assert_eq!(app.program.selected, Some(0));
}

#[test]
fn a_press_without_a_move_is_a_plain_select() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Press(1)));
    let _ = app.update(v(ProgramMsg::Release));
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn a_drag_on_a_live_deck_keeps_the_slide_on_screen() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let _ = app.update(v(ProgramMsg::Press(0)));
    let _ = app.update(v(ProgramMsg::Enter(2)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg", "a.jpg"]);
    assert_eq!(title(&app), "c.jpg");
    assert_eq!(app.live.present.slide_count(), 1);
    assert_eq!(live_item(&app), Some(1));
}

#[test]
fn a_dropped_file_adds_a_row_and_opens_the_media_tab() {
    let mut app = App::for_test();
    let operator = app.operator;
    let _ = app.update(Msg::FilesHover(operator, true));
    assert!(app.program.hover);
    let _ = app.update(Msg::FileDropped(operator, PathBuf::from("a.jpg")));
    assert_eq!(app.tab, Tab::Program);
    assert_eq!(names(&app), ["a.jpg"]);
    assert!(!app.program.hover);
    // A drop on another window is ignored.
    let other = iced::window::Id::unique();
    let _ = app.update(Msg::FileDropped(other, PathBuf::from("b.jpg")));
    assert_eq!(app.program.deck.len(), 1);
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
        sda_app::shortcuts::filter(release(), status, id, Tab::Program, None),
        Some(Msg::Program(ProgramMsg::Release))
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(release(), status, id, Tab::Bible, None),
        Some(Msg::Bible(BibleMsg::Release))
    ));
}

#[test]
fn a_tab_change_ends_a_row_drag() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Press(0)));
    let _ = app.update(Msg::Tab(Tab::Hymns));
    assert!(app.program.drag.is_none());
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(v(ProgramMsg::Enter(2)));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn clear_and_remove_leave_no_dangling_drag() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Press(0)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    // The dragged item is gone, so entering a row moves nothing.
    let _ = app.update(v(ProgramMsg::Enter(1)));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    let _ = app.update(v(ProgramMsg::Press(0)));
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.drag.is_none());
    assert!(app.program.deck.is_empty());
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
        None,
    )
}

#[test]
fn the_point_keys_work_on_every_tab() {
    let cmd = keyboard::Modifiers::COMMAND;
    let none = keyboard::Modifiers::default();
    for tab in Tab::ALL {
        assert!(matches!(
            key(Key::Named(Named::ArrowRight), cmd, tab),
            Some(Msg::Program(ProgramMsg::NextPoint))
        ));
        assert!(matches!(
            key(Key::Named(Named::ArrowLeft), cmd, tab),
            Some(Msg::Program(ProgramMsg::PrevPoint))
        ));
    }
    assert!(matches!(
        key(Key::Named(Named::ArrowRight), none, Tab::Bible),
        Some(Msg::LiveNext)
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowLeft), none, Tab::Bible),
        Some(Msg::LivePrev)
    ));
}

#[test]
fn media_tab_keys_map_to_deck_messages() {
    let none = keyboard::Modifiers::default();
    let cmd = keyboard::Modifiers::COMMAND;
    let media = Tab::Program;
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), none, media),
        Some(Msg::Program(ProgramMsg::MoveSelection(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), none, media),
        Some(Msg::Program(ProgramMsg::MoveSelection(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowDown), cmd, media),
        Some(Msg::Program(ProgramMsg::MoveSelected(1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::ArrowUp), cmd, media),
        Some(Msg::Program(ProgramMsg::MoveSelected(-1)))
    ));
    assert!(matches!(
        key(Key::Named(Named::Delete), none, media),
        Some(Msg::Program(ProgramMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Named(Named::Backspace), none, media),
        Some(Msg::Program(ProgramMsg::RemoveSelected))
    ));
    assert!(matches!(
        key(Key::Character("i".into()), cmd, media),
        Some(Msg::Program(ProgramMsg::Add))
    ));
    assert!(matches!(
        key(Key::Character("[".into()), none, media),
        Some(Msg::Program(ProgramMsg::Step(-10)))
    ));
    assert!(matches!(
        key(Key::Character("]".into()), none, media),
        Some(Msg::Program(ProgramMsg::Step(10)))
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
        key(Key::Named(Named::ArrowUp), none, Tab::Hymns),
        Some(Msg::MoveSelection(-1))
    ));
    assert!(key(Key::Named(Named::Delete), none, Tab::Hymns).is_none());
    assert!(key(Key::Named(Named::ArrowUp), none, Tab::Bible).is_none());
    assert!(matches!(
        key(Key::Character("[".into()), none, Tab::Bible),
        Some(Msg::Bible(_))
    ));
}

#[test]
fn keyboard_reorder_and_remove_work_on_the_deck() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(0)));
    let cmd = keyboard::Modifiers::COMMAND;
    let none = keyboard::Modifiers::default();
    let down = key(Key::Named(Named::ArrowDown), cmd, Tab::Program).unwrap();
    let _ = app.update(down);
    assert_eq!(names(&app), ["b.jpg", "a.jpg", "c.jpg"]);
    let delete = key(Key::Named(Named::Delete), none, Tab::Program).unwrap();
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
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![pptx()])));
    let id = app.program.deck.items()[1].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let pages = slides.len();
    assert!(pages > 1, "the fixture needs two pages");
    let _ = app.update(v(ProgramMsg::PptxParsed(id, Ok(slides))));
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
    assert_eq!(app.program.deck.items()[1].slides.len(), pages);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    assert_eq!(app.live.present.slide_count(), pages);
    assert_eq!(app.live.present.index, 0);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Styled(_))
    ));
}

#[test]
fn rendered_pages_replace_the_parsed_ones_and_keep_the_live_page() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(matches!(
        app.program.deck.items()[1].slides[0],
        SlideContent::Bitmap(_)
    ));
    assert_eq!(app.live.present.slide_count(), pages);
    assert_eq!(app.live.present.index, 1);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Bitmap(p)) if p.ends_with("1.png")
    ));
    assert!(app.live.bitmaps.contains_key(Path::new("/cache/1.png")));
    assert!(app.program.thumbs.contains_key(&id));
}

#[test]
fn a_failed_render_keeps_the_parsed_pages_and_notes_the_reason() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Err("no converter".into()))));
    let item = &app.program.deck.items()[1];
    assert_eq!(item.slides.len(), pages);
    assert_eq!(item.note.as_deref(), Some("no converter"));
    assert!(item.error.is_none());
}

#[test]
fn a_pptx_that_cannot_be_parsed_keeps_its_row_with_the_error() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from(
        "broken.pptx",
    )])));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::PptxParsed(id, Err("read zip".into()))));
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(
        app.program.deck.items()[0].error.as_deref(),
        Some("read zip")
    );
    assert!(app.program.deck.items()[0].slides.is_empty());
}

#[test]
fn a_pptx_page_has_a_preview_scene() {
    let (mut app, _, _) = with_pptx();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let scene = sda_app::state::program::preview_scene(&app).expect("a parsed page previews");
    assert!(matches!(scene.current, Some(sda_render::Layer::Text(_))));
}

#[test]
fn pptx_renders_run_one_at_a_time() {
    use sda_app::state::program::renders;
    let mut app = app();
    // A converter that is never run. Tests drop every task.
    app.core.converter = Some(sda_core::asis::Converter::LibreOffice(PathBuf::from(
        "/no/soffice",
    )));
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![pptx(), pptx()])));
    let ids = app.program.deck.ids();
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let _ = app.update(v(ProgramMsg::PptxParsed(ids[0], Ok(slides.clone()))));
    let _ = app.update(v(ProgramMsg::PptxParsed(ids[1], Ok(slides))));
    assert_eq!(renders(&app), (true, 1), "the second copy waits");
    let _ = app.update(v(ProgramMsg::PptxRendered(ids[0], Err("x".into()))));
    assert_eq!(renders(&app), (true, 0), "the second copy runs now");
    let _ = app.update(v(ProgramMsg::PptxRendered(ids[1], Err("x".into()))));
    assert_eq!(renders(&app), (false, 0));
}

#[test]
fn a_render_for_a_removed_row_is_dropped_and_remove_frees_the_pages() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(app.program.images.contains_key(Path::new("/cache/0.png")));
    let _ = app.update(v(ProgramMsg::Remove(1)));
    assert!(!app.program.images.contains_key(Path::new("/cache/0.png")));
    assert!(!app.program.thumbs.contains_key(&id));
    // A late result for the row that is gone stores nothing.
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(pages)))));
    assert!(!app.program.images.contains_key(Path::new("/cache/0.png")));
    assert!(!app.program.thumbs.contains_key(&id));
}

#[test]
fn two_rows_of_one_file_share_their_pages_until_both_are_gone() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![pptx(), pptx()])));
    let ids = app.program.deck.ids();
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let pages = slides.len();
    for id in &ids {
        let _ = app.update(v(ProgramMsg::PptxParsed(*id, Ok(slides.clone()))));
        let _ = app.update(v(ProgramMsg::PptxRendered(*id, Ok(rendered(pages)))));
    }
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert!(app.program.images.contains_key(Path::new("/cache/0.png")));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert!(!app.program.images.contains_key(Path::new("/cache/0.png")));
}

#[test]
fn present_on_a_row_without_slides_puts_nothing_live() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![pptx()])));
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::GoLive));
    assert_ne!(app.live.present.source, Source::Program);
    assert_eq!(app.live.present.slide_count(), 0);
}

#[test]
fn a_probe_for_a_removed_video_row_is_dropped() {
    let mut app = app();
    add(&mut app, &["a.jpg", "v.mp4"]);
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let frame = Arc::new(image::RgbaImage::new(4, 4));
    let probed = Ok((std::time::Duration::from_secs(3), Some(frame)));
    let _ = app.update(v(ProgramMsg::VideoProbed(id, probed)));
    assert!(!app.program.thumbs.contains_key(&id));
    assert!(!app.program.durations.contains_key(&id));
}

#[test]
fn a_sound_probe_stores_the_duration_and_no_thumb() {
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.program.deck.items()[0].id;
    let probed = Ok((std::time::Duration::from_secs(3), None));
    let _ = app.update(v(ProgramMsg::VideoProbed(id, probed)));
    assert_eq!(
        app.program.durations.get(&id),
        Some(&std::time::Duration::from_secs(3))
    );
    assert!(!app.program.thumbs.contains_key(&id));
    assert!(app.program.deck.items()[0].error.is_none());
}

#[test]
fn deck_edits_that_keep_the_live_item_leave_the_selection_alone() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::Select(2)));
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Ok(loaded()))));
    assert_eq!(app.program.selected, Some(2));

    let mut app = abc();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert_eq!(app.program.selected, Some(1));
}

#[test]
fn removing_an_image_keeps_a_page_another_row_lists() {
    let (mut app, id, pages) = with_pptx();
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(pages)))));
    add(&mut app, &["/cache/0.png"]);
    assert_eq!(app.program.deck.len(), 3);
    let _ = app.update(v(ProgramMsg::Remove(2)));
    assert_eq!(app.program.deck.len(), 2);
    // The pptx row still lists this file as its first page.
    assert!(app.program.images.contains_key(Path::new("/cache/0.png")));
}

fn press(key: iced::keyboard::Key, modifiers: iced::keyboard::Modifiers) -> Option<Msg> {
    use iced::keyboard;
    let e = iced::Event::Keyboard(keyboard::Event::KeyPressed {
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
        e,
        iced::event::Status::Ignored,
        iced::window::Id::unique(),
        Tab::Program,
        None,
    )
}

#[test]
fn cmd_backspace_asks_then_clears_and_backspace_removes_one() {
    use iced::keyboard::{Key, Modifiers, key::Named};
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let plain = press(Key::Named(Named::Backspace), Modifiers::empty()).expect("Backspace");
    let _ = app.update(plain);
    assert_eq!(
        names(&app),
        ["a.jpg", "c.jpg"],
        "Backspace removes one point"
    );
    let cmd = press(Key::Named(Named::Backspace), Modifiers::COMMAND).expect("Cmd Backspace");
    assert!(matches!(cmd, Msg::Program(ProgramMsg::Clear)));
    let _ = app.update(cmd);
    assert!(app.program.confirm_clear, "it asks first");
    assert_eq!(app.program.deck.len(), 2);
    let cmd = press(Key::Named(Named::Backspace), Modifiers::COMMAND).expect("Cmd Backspace");
    let _ = app.update(cmd);
    assert!(app.program.deck.is_empty());
}

fn enter() -> Msg {
    use iced::keyboard::{Key, Modifiers, key::Named};
    press(Key::Named(Named::Enter), Modifiers::empty()).expect("Enter")
}

#[test]
fn enter_with_the_clear_dialog_open_clears_and_puts_nothing_live() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(enter());
    assert!(app.program.deck.is_empty());
    assert!(!app.program.confirm_clear);
    assert_ne!(app.live.present.source, Source::Program, "no live");
}

#[test]
fn enter_with_the_clear_dialog_closed_goes_live() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(enter());
    assert_eq!(app.live.present.source, Source::Program);
    assert_eq!(app.program.deck.len(), 3);
}

#[test]
fn escape_with_the_clear_dialog_open_keeps_the_list() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(Msg::Clear);
    assert!(!app.program.confirm_clear);
    assert_eq!(app.program.deck.len(), 3);
    let _ = app.update(enter());
    assert_eq!(app.program.deck.len(), 3, "Enter keeps the list");
}

#[test]
fn the_clear_button_of_the_dialog_shows_the_enter_pill() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Clear));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("↵").is_ok());
}

use sda_app::msg::SettingsMsg;
use sda_app::state::program;
use sda_core::asis::Converter;

fn detected(app: &mut App, found: bool) {
    let conv = found.then(|| Converter::LibreOffice("/nonexistent/soffice".into()));
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(conv)));
}

fn add_ppt(app: &mut App) -> u64 {
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from(
        "/x/old.ppt",
    )])));
    app.program.deck.items().last().unwrap().id
}

#[test]
fn a_ppt_is_added_and_not_skipped() {
    let mut app = app();
    detected(&mut app, true);
    add_ppt(&mut app);
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(app.program.skipped, 0);
}

#[test]
fn a_ppt_with_a_converter_goes_straight_to_the_render() {
    let mut app = app();
    detected(&mut app, true);
    add_ppt(&mut app);
    assert!(
        program::renders(&app).0,
        "the render runs with no text parse"
    );
    assert!(app.program.deck.items()[0].error.is_none());
}

#[test]
fn a_ppt_with_no_converter_says_so_and_cannot_go_live() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    let item = &app.program.deck.items()[0];
    assert_eq!(
        item.error.as_deref(),
        Some(app.core.strings.program_needs_converter.as_str())
    );
    assert!(item.slides.is_empty());
    assert!(!program::ready(&app.program.deck, 0));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(!app.live.present.is_loaded());
}

#[test]
fn a_ppt_added_before_the_converter_check_ends_waits_without_a_warning() {
    let mut app = app();
    add_ppt(&mut app);
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(!program::ready(&app.program.deck, 0));
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(
            ui.find(app.core.strings.program_needs_converter.as_str())
                .is_err()
        );
        assert!(ui.find(app.core.strings.detect_again.as_str()).is_err());
    }
    detected(&mut app, true);
    assert!(program::renders(&app).0);
    assert!(app.program.deck.items()[0].error.is_none());
}

#[test]
fn a_ppt_that_waited_gets_the_warning_once_the_check_finds_nothing() {
    let mut app = app();
    add_ppt(&mut app);
    detected(&mut app, false);
    assert_eq!(
        app.program.deck.items()[0].error.as_deref(),
        Some(app.core.strings.program_needs_converter.as_str())
    );
}

#[test]
fn a_converter_found_later_loads_the_ppt_that_failed() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    detected(&mut app, true);
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(program::renders(&app).0);
}

#[test]
fn a_rendered_ppt_has_its_pages_and_can_go_live() {
    let mut app = app();
    detected(&mut app, true);
    let id = add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(3)))));
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn a_rendered_ppt_keeps_its_pages_when_the_converter_goes_away() {
    let mut app = app();
    detected(&mut app, true);
    let id = add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::PptxRendered(id, Ok(rendered(3)))));
    detected(&mut app, false);
    let item = &app.program.deck.items()[0];
    assert_eq!(item.slides.len(), 3);
    assert!(item.error.is_none());
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn two_ppt_points_render_one_at_a_time() {
    let mut app = app();
    detected(&mut app, true);
    let a = add_ppt(&mut app);
    let b = add_ppt(&mut app);
    assert_eq!(program::renders(&app), (true, 1), "the second file waits");
    let _ = app.update(v(ProgramMsg::PptxRendered(a, Ok(rendered(2)))));
    assert_eq!(
        program::renders(&app),
        (true, 0),
        "the second file runs now"
    );
    let _ = app.update(v(ProgramMsg::PptxRendered(b, Ok(rendered(2)))));
    assert_eq!(program::renders(&app), (false, 0));
}

#[test]
fn a_ppt_the_converter_cannot_open_shows_a_plain_reason() {
    let mut app = app();
    detected(&mut app, true);
    let id = add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::PptxRendered(
        id,
        Err("soffice failed: x".into()),
    )));
    let item = &app.program.deck.items()[0];
    assert_eq!(
        item.error.as_deref(),
        Some(app.core.strings.program_convert_failed.as_str())
    );
    assert!(!program::ready(&app.program.deck, 0));
}

#[test]
fn a_ppsx_parses_like_a_pptx_with_no_converter() {
    let mut app = app();
    detected(&mut app, false);
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("show.ppsx");
    std::fs::copy(pptx(), &show).unwrap();
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![show.clone()])));
    let id = app.program.deck.items()[0].id;
    let slides = sda_core::pptx::extract(&show).unwrap().slides;
    let _ = app.update(v(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert!(app.program.deck.items()[0].error.is_none());
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn a_ppt_row_with_no_converter_offers_detect_again_and_explains() {
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::Select(0)));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(s.program_needs_converter.as_str()).is_ok());
    assert!(ui.find(s.program_needs_long.as_str()).is_ok());
    assert!(ui.find(s.program_install_hint.as_str()).is_ok());
    ui.click(s.detect_again.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Settings(SettingsMsg::DetectConverter)))
    );
}

#[test]
fn the_needs_converter_text_fits_its_row_in_every_language() {
    use sda_core::i18n::Language;
    for lang in [Language::En, Language::It, Language::Ro] {
        let mut app = app();
        let _ = app.update(Msg::Settings(SettingsMsg::Language(lang)));
        detected(&mut app, false);
        add_ppt(&mut app);
        let text = app.core.strings.program_needs_converter.clone();
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(text.as_str()).is_ok(), "{lang:?} is cut");
    }
}

#[test]
fn the_warning_row_survives_a_language_switch() {
    use sda_core::i18n::Language;
    let mut app = app();
    detected(&mut app, false);
    add_ppt(&mut app);
    let _ = app.update(v(ProgramMsg::Select(0)));
    let _ = app.update(Msg::Settings(SettingsMsg::Language(Language::It)));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(s.program_needs_converter.as_str()).is_ok());
    assert!(ui.find(s.detect_again.as_str()).is_ok());
}

#[test]
fn a_detect_during_a_ppt_render_does_not_queue_it_again() {
    let mut app = app();
    detected(&mut app, true);
    add_ppt(&mut app);
    assert_eq!(program::renders(&app), (true, 0));
    detected(&mut app, true);
    assert_eq!(program::renders(&app), (true, 0));
}

#[test]
fn a_ready_row_has_no_detect_again_button() {
    let (app, _, _) = with_pptx();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.detect_again.as_str()).is_err());
}

#[test]
fn a_detect_while_a_parsed_pptx_is_live_leaves_the_projector_alone() {
    let (mut app, _, pages) = with_pptx();
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(Msg::LiveNext);
    detected(&mut app, true);
    assert_eq!(
        program::renders(&app),
        (false, 0),
        "no render for the live point"
    );
    assert_eq!(app.live.present.slide_count(), pages);
    assert_eq!(app.live.present.index, 1);
    assert!(matches!(
        app.live.present.current(),
        Some(SlideContent::Styled(_))
    ));
}
