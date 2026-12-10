//! Hymns as program points: added from the Hymns tab, relinked, missing,
//! live with all their slides.

use iced::keyboard::{self, Key, key::Named};
use iced::widget::Id;
use iced::{event, window};
use iced_test::{Simulator, selector};
use sda_app::msg::{Handoff, PresentMsg, ProgramMsg};
use sda_app::state::program::live_item;
use sda_app::{App, Msg, Tab};
use sda_core::model::Hymn;
use sda_core::present::Source;
use sda_core::program::{self, Point, Program};
use sda_core::resolve::SlideContent;
use sda_core::search::Searcher;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

/// The indexed fixture hymn with this number.
fn fixture(app: &App, number: &str) -> Hymn {
    let s = app.core.searcher.as_ref().unwrap();
    (0..s.len())
        .filter_map(|i| s.entry(i))
        .find(|h| h.number.as_deref() == Some(number))
        .unwrap()
        .clone()
}

fn hymn(path: &str, number: &str, title: &str) -> Point {
    Point::Hymn {
        path: path.into(),
        number: Some(number.into()),
        title: title.into(),
        library: "test".into(),
    }
}

fn point_of(h: &Hymn) -> Point {
    Point::Hymn {
        path: h.path.clone(),
        number: h.number.clone(),
        title: h.title.clone(),
        library: h.library.clone(),
    }
}

fn fixture_searcher() -> Searcher {
    let fixtures = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures"
    ));
    Searcher::new(sda_core::index::refresh_index(fixtures, "test", &[]))
}

/// Open a new program that holds `points`, the way the menu switches.
fn open_with(app: &mut App, points: Vec<Point>) {
    app.program.programs.push(Program {
        id: "hymns".into(),
        name: "Hymns".into(),
        points,
    });
    let i = app.program.programs.len() - 1;
    let _ = app.update(v(ProgramMsg::Switch(i)));
}

fn cmd_enter(tab: Tab) -> Option<Msg> {
    let k = Key::Named(Named::Enter);
    let e = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::COMMAND,
        text: None,
        repeat: false,
    });
    sda_app::shortcuts::filter(e, event::Status::Ignored, window::Id::unique(), tab, None)
}

#[test]
fn the_add_key_puts_the_previewed_hymn_in_the_program() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(0));
    let idx = app.present.hits[0];
    let want = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .entry(idx)
        .unwrap()
        .clone();
    let msg = cmd_enter(Tab::Hymns).expect("the key maps on the Hymns tab");
    let _ = app.update(msg);
    let items = app.program.deck.items();
    assert_eq!(items.len(), 1);
    match &items[0].point {
        Point::Hymn { number, title, .. } => {
            assert_eq!(number, &want.number);
            assert_eq!(title, &want.title);
        }
        p => panic!("not a hymn point: {p:?}"),
    }
    assert_eq!(app.tab, Tab::Hymns);
}

#[test]
fn plain_enter_still_goes_live_on_the_hymns_tab() {
    let k = Key::Named(Named::Enter);
    let e = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::default(),
        text: None,
        repeat: false,
    });
    let msg = sda_app::shortcuts::filter(
        e,
        event::Status::Ignored,
        window::Id::unique(),
        Tab::Hymns,
        None,
    );
    assert!(matches!(msg, Some(Msg::GoLive)));
    assert!(cmd_enter(Tab::Themes).is_none(), "no add key on Themes");
}

#[test]
fn a_hymn_point_goes_live_with_all_its_slides() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let live = &app.live.present;
    assert_eq!(live.slide_count(), h.slides.len());
    assert_eq!(live.source, Source::Hymn(h.path.clone()));
    assert_eq!(live.point, Some(id));
    assert_eq!(app.core.history[0].path, h.path);
}

#[test]
fn a_hymn_point_is_not_missing_before_the_index_exists() {
    let mut app = App::for_test();
    app.core.searcher = None;
    open_with(&mut app, vec![hymn("/old/999.txt", "999", "Nope")]);
    assert!(!app.program.deck.items()[0].missing);
}

#[test]
fn an_unknown_hymn_point_turns_missing_once_an_index_lands() {
    let mut app = App::for_test();
    app.core.searcher = None;
    open_with(&mut app, vec![hymn("/old/999.txt", "999", "Nope")]);
    let g = app.core.index_gen;
    let _ = app.update(Msg::Indexed(g, Ok(Handoff::new(fixture_searcher()))));
    assert!(app.program.deck.items()[0].missing);
}

#[test]
fn a_moved_hymn_relinks_by_number_and_title() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let number = h.number.clone().unwrap();
    let _ = app.update(v(ProgramMsg::AddPoint(hymn(
        "/old/150.pptx",
        &number,
        &h.title,
    ))));
    let item = &app.program.deck.items()[0];
    assert_eq!(item.path(), Some(h.path.as_path()));
    assert!(!item.missing);
    assert_eq!(item.slides.len(), h.slides.len());
    let saved = &program::load_all(&app.core.paths.programs)[0].points;
    assert_eq!(saved[0].path(), Some(h.path.as_path()));
}

#[test]
fn an_unknown_hymn_is_missing_and_cannot_go_live() {
    let mut app = App::for_test();
    let _ = app.update(v(ProgramMsg::AddPoint(hymn("/old/999.txt", "999", "Nope"))));
    assert!(app.program.deck.items()[0].missing);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.slide_count(), 0);
    assert_eq!(app.live.present.point, None);
}

#[test]
fn the_as_is_swap_keeps_the_live_point() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    app.core.overrides.as_is.insert(h.path.clone(), true);
    let px = Arc::new(image::RgbaImage::new(4, 4));
    let bitmaps = vec![
        (PathBuf::from("p1.png"), px.clone()),
        (PathBuf::from("p2.png"), px),
    ];
    let _ = app.update(Msg::Present(PresentMsg::AsIsRendered(Ok((
        h.path.clone(),
        bitmaps,
    )))));
    let live = &app.live.present;
    assert!(matches!(live.slides[0], SlideContent::Bitmap(_)));
    assert_eq!(live.point, Some(id));
}

#[test]
fn next_point_walks_from_a_hymn_point_to_the_next_point() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from("a.jpg")])));
    let next = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.point, Some(next));
    assert_eq!(app.live.present.title, "a.jpg");
}

#[test]
fn a_thumbnail_click_on_the_live_hymn_point_jumps_the_live_slide() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    assert!(h.slides.len() >= 2, "the fixture has two slides or more");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.index, 0);
    let _ = app.update(v(ProgramMsg::PreviewPage(1)));
    assert_eq!(app.program.preview_page, 1);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(live_item(&app), Some(0));
}

#[test]
fn a_thumbnail_click_on_a_point_that_is_not_live_leaves_the_projector() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(v(ProgramMsg::PreviewPage(1)));
    assert_eq!(app.program.preview_page, 1);
    assert_eq!(app.live.present.slide_count(), 0);
    let _ = app.update(v(ProgramMsg::Select(0)));
    assert_eq!(app.program.preview_page, 0, "a selection starts on page 1");
}

#[test]
fn the_hymn_row_has_a_plus_button() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let idx = app.present.hits[1];
    let want = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .entry(idx)
        .unwrap()
        .clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(Id::from(sda_app::view::present::add_id(1))))
        .unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    let items = app.program.deck.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path(), Some(want.path.as_path()));
    assert_eq!(app.tab, Tab::Hymns);
}

#[test]
fn the_add_button_next_to_go_live_adds_the_previewed_hymn() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(2));
    let want = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .entry(app.present.hits[2])
        .unwrap()
        .clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.program_add_to).unwrap();
    let msgs = ui.into_messages().collect();
    drain(&mut app, msgs);
    let items = app.program.deck.items();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].path(), Some(want.path.as_path()));
}

#[test]
fn a_hymn_row_shows_its_title_and_slide_count() {
    let mut app = App::for_test();
    let h = fixture(&app, "150");
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from("a.jpg")])));
    let _ = app.update(Msg::Tab(Tab::Program));
    let item = &app.program.deck.items()[0];
    assert_eq!(
        sda_app::state::program::title(&app, item),
        "150 Cerul, pământul (canon)"
    );
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("2").is_ok(), "the slide count of fixture 150");
}

/// The fixture hymn with the most slides, at least four.
fn long_hymn(app: &App) -> Hymn {
    let s = app.core.searcher.as_ref().unwrap();
    let h = (0..s.len())
        .filter_map(|i| s.entry(i))
        .max_by_key(|h| h.slides.len())
        .unwrap()
        .clone();
    assert!(h.slides.len() >= 4, "a fixture hymn has four slides or more");
    h
}

/// A program of the long hymn and `a.jpg`, the hymn live on its first slide.
fn live_hymn() -> App {
    let mut app = App::for_test();
    let h = long_hymn(&app);
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![PathBuf::from("a.jpg")])));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    app
}

#[test]
fn live_next_moves_the_preview_to_the_live_slide() {
    let mut app = live_hymn();
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 2);
    assert_eq!(app.program.preview_page, 2);
    assert_eq!(app.program.selected, Some(0));
}

#[test]
fn live_prev_moves_the_preview_back() {
    let mut app = live_hymn();
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.program.preview_page, 1);
}

#[test]
fn a_digit_jump_moves_the_preview_to_that_slide() {
    let mut app = live_hymn();
    let _ = app.update(Msg::LiveJump(4));
    assert_eq!(app.live.present.index, 3);
    assert_eq!(app.program.preview_page, 3);
}

#[test]
fn a_live_move_brings_the_selection_back_to_the_live_point() {
    let mut app = live_hymn();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.program.selected, Some(0));
    assert_eq!(app.program.preview_page, app.live.present.index);
    assert_eq!(app.program.preview_page, 1);
}

#[test]
fn a_live_move_of_a_hymn_from_the_hymns_tab_leaves_the_program() {
    let mut app = App::for_test();
    let h = long_hymn(&app);
    let _ = app.update(v(ProgramMsg::AddPoint(point_of(&h))));
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(0));
    let _ = app.update(Msg::GoLive);
    assert_eq!(app.live.present.point, None);
    assert!(app.live.present.slide_count() > 1);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.program.selected, Some(0));
    assert_eq!(app.program.preview_page, 0);
}

#[test]
fn the_preview_of_a_live_pptx_point_follows_the_live_page() {
    let mut app = App::for_test();
    let pptx = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/001.pptx"
    ));
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![pptx.clone()])));
    let id = app.program.deck.items()[0].id;
    let slides: Vec<_> = sda_core::pptx::extract(&pptx).unwrap().slides;
    let slides = slides.into_iter().take(3).collect();
    let _ = app.update(v(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let page = &app.program.deck.items()[0].slides[1];
    assert_ne!(page, &app.program.deck.items()[0].slides[0]);
    assert_eq!(sda_app::state::program::preview_slide(&app), Some(page));
}

#[test]
fn a_hymn_live_from_a_point_is_live_on_the_hymns_tab_too() {
    let mut app = App::for_test();
    let h = long_hymn(&app);
    open_with(&mut app, vec![point_of(&h)]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Search(h.number.clone().unwrap()));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.present.preview_slide, 1);
    let _ = app.update(Msg::PreviewSlide(2));
    assert_eq!(app.live.present.index, 2);
    assert!(app.live.present.point.is_some());
}
