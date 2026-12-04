//! The add box of the Program tab: one field that finds hymns, Bible
//! references and files of the download folder, and adds the highlighted one.

use iced::keyboard::{self, Key};
use iced::{event, window};
use iced_test::{Simulator, selector};
use sda_app::msg::ProgramMsg;
use sda_app::state::program::{ADD_MAX, AddHit};
use sda_app::{App, Msg, Tab};
use sda_core::bible::{self, Reference};
use sda_core::media::Kind;
use sda_core::program::Point;
use sda_core::resolve::SlideContent;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sda-core/tests/fixtures/bible_mini.json"
);
const HYMNS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../sda-core/tests/fixtures");

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

/// The fixture Bible installed and loaded as the main version.
fn with_bible(app: &mut App) {
    let dir = &app.core.paths.bibles_dir;
    std::fs::create_dir_all(dir).expect("bibles dir");
    std::fs::copy(FIXTURE, dir.join("bible_mini.json")).expect("copy fixture");
    let b = bible::load(Path::new(FIXTURE)).expect("fixture bible");
    app.bible.bible = Some(Arc::new(b));
    app.bible.version = Some("bible_mini".into());
}

fn hymn(name: &str) -> PathBuf {
    Path::new(HYMNS).join(name)
}

fn query(app: &mut App, text: &str) {
    let _ = app.update(v(ProgramMsg::Query(text.into())));
}

#[test]
fn a_number_finds_the_hymn_first() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "150");
    let results = &app.program.add.results;
    assert_eq!(results.first(), Some(&AddHit::Hymn(hymn("150.pptx"))));
    assert!(!results.iter().any(|h| matches!(h, AddHit::Bible(_))));
}

#[test]
fn a_reference_comes_before_hymns() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-2");
    let want = Reference {
        book: 0,
        chapter: 1,
        verses: Some((1, 2)),
    };
    assert_eq!(app.program.add.results.first(), Some(&AddHit::Bible(want)));
}

#[test]
fn no_bible_version_gives_no_reference() {
    let mut app = app();
    query(&mut app, "gen 1 1-2");
    assert!(
        !app.program
            .add
            .results
            .iter()
            .any(|h| matches!(h, AddHit::Bible(_)))
    );
}

/// A download folder with `names` as empty files.
fn downloads(app: &mut App, names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    for n in names {
        std::fs::write(dir.path().join(n), b"").expect("file");
    }
    app.core.cfg.download_dir = Some(dir.path().to_string_lossy().into_owned());
    dir
}

#[test]
fn files_of_the_download_folder_are_found_without_accents() {
    let mut app = app();
    let dir = downloads(&mut app, &["Învățătură.mp3", "invatare.txt"]);
    query(&mut app, "invat");
    let files: Vec<&AddHit> = app
        .program
        .add
        .results
        .iter()
        .filter(|h| matches!(h, AddHit::File(_)))
        .collect();
    assert_eq!(files, [&AddHit::File(dir.path().join("Învățătură.mp3"))]);
}

/// The hymn point of the indexed hymn at `path`.
fn hymn_point(app: &App, path: &Path) -> Point {
    let h = app.core.searcher.as_ref().unwrap().hymn_at(path).unwrap();
    sda_app::state::program::hymn_point(h)
}

#[test]
fn enter_adds_the_highlighted_hit_and_keeps_the_box_ready() {
    let mut app = app();
    let dir = downloads(&mut app, &["150 intro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    let _ = app.update(v(ProgramMsg::ResultPick(app.program.add.at)));
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    let want = Point::file(dir.path().join("150 intro.mp3"), Kind::Audio);
    assert_eq!(points, [&want]);
    assert_eq!(app.program.add.query, "");
    assert!(app.program.add.results.is_empty());
    // A hymn point starts no loader, so the one task left is the focus.
    query(&mut app, "150");
    let task = app.update(v(ProgramMsg::ResultPick(0)));
    assert!(task.units() > 0, "the pick focuses the field again");
}

/// Three file points, the second one selected.
fn abc() -> App {
    let mut app = app();
    let paths = ["a.jpg", "b.jpg", "c.jpg"].map(PathBuf::from).to_vec();
    let _ = app.update(v(ProgramMsg::FilesChosen(paths)));
    let _ = app.update(v(ProgramMsg::Select(1)));
    app
}

#[test]
fn arrows_move_the_results_not_the_list() {
    let mut app = abc();
    let _dir = downloads(&mut app, &["150 intro.mp3", "150 outro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(app.program.add.at, 1);
    let _ = app.update(v(ProgramMsg::MoveSelection(5)));
    assert_eq!(app.program.add.at, 2, "the cursor stops on the last result");
    let _ = app.update(v(ProgramMsg::MoveSelection(-9)));
    assert_eq!(app.program.add.at, 0);
}

#[test]
fn escape_closes_the_results_first() {
    let mut app = abc();
    query(&mut app, "150");
    app.program.add.replace = Some(7);
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.query, "");
    assert!(app.program.add.results.is_empty());
    assert_eq!(app.program.add.replace, None);
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(app.program.deck.len(), 3);
}

#[test]
fn there_are_never_more_than_eight_results() {
    let mut app = app();
    with_bible(&mut app);
    // Six songs and four files all match, beside the reference.
    let songs = tempfile::tempdir().expect("temp dir");
    for i in 1..=6 {
        let song = format!("Title: Gen 1 song {i}\nNumber: {i}\n\n[Verse 1]\nline\n");
        std::fs::write(songs.path().join(format!("{i}.txt")), song).expect("song");
    }
    let hymns = sda_core::index::refresh_index(songs.path(), "test", &[]);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    let _dir = downloads(
        &mut app,
        &["gen 1 a.mp3", "gen 1 b.mp3", "gen 1 c.mp3", "gen 1 d.mp3"],
    );
    query(&mut app, "gen 1");
    let results = &app.program.add.results;
    let count = |f: fn(&AddHit) -> bool| results.iter().filter(|h| f(h)).count();
    assert_eq!(ADD_MAX, 8);
    assert_eq!(results.len(), 8);
    assert!(matches!(results[0], AddHit::Bible(_)));
    assert_eq!(
        count(|h| matches!(h, AddHit::Hymn(_))),
        5,
        "at most five hymns"
    );
    assert_eq!(
        count(|h| matches!(h, AddHit::File(_))),
        2,
        "the files fill what is left"
    );
}

fn cmd_k(tab: Tab) -> Option<Msg> {
    let k = Key::Character("k".into());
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
    sda_app::shortcuts::filter(e, event::Status::Ignored, window::Id::unique(), tab)
}

#[test]
fn the_search_key_focuses_the_add_box() {
    let mut app = app();
    let msg = cmd_k(Tab::Program).expect("the key maps on the Program tab");
    assert!(matches!(msg, Msg::FocusSearch));
    let task = app.update(msg);
    assert_eq!(app.tab, Tab::Program);
    assert!(task.units() > 0, "a focus task");
}

#[test]
fn a_blank_query_gives_no_results() {
    let mut app = app();
    query(&mut app, "   ");
    assert!(app.program.add.results.is_empty());
    assert_eq!(app.program.add.query, "   ");
}

#[test]
fn no_match_gives_nothing_and_enter_adds_nothing() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "zzqqxxjj");
    assert!(app.program.add.results.is_empty());
    let _ = app.update(v(ProgramMsg::ResultPick(app.program.add.at)));
    assert!(app.program.deck.is_empty());
}

#[test]
fn a_reference_pick_lists_every_verse_of_its_range() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-3");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    query(&mut app, "gen 1");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    let range = Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![1, 2, 3],
    };
    let chapter = Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![],
    };
    assert_eq!(points, [&range, &chapter]);
}

#[test]
fn a_pick_with_replace_swaps_the_point_in_place() {
    let mut app = abc();
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Err("broken".into()))));
    assert!(app.program.deck.items()[1].error.is_some());
    app.program.add.replace = Some(id);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 3);
    assert_eq!(items[1].id, id);
    assert_eq!(items[1].point, hymn_point(&app, &hymn("150.pptx")));
    assert_eq!(items[1].error, None);
    assert!(!items[1].missing);
    assert!(!items[1].slides.is_empty(), "the hymn slides are filled");
    assert_eq!(app.program.add.replace, None);
    let first = &app.program.deck.items()[0].point;
    assert_eq!(first, &Point::file(PathBuf::from("a.jpg"), Kind::Image));
}

#[test]
fn a_replace_of_a_gone_row_adds_instead() {
    let mut app = abc();
    app.program.add.replace = Some(999);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 4);
    assert_eq!(items[2].point, hymn_point(&app, &hymn("150.pptx")));
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn typing_in_the_field_fills_the_results() {
    let mut app = app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(selector::id(sda_app::view::program::ADD_ID))
        .expect("the add box");
    ui.typewrite("150");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(app.program.add.query, "150");
    assert_eq!(app.program.add.results[0], AddHit::Hymn(hymn("150.pptx")));
}

#[test]
fn a_click_on_a_result_adds_it() {
    let mut app = app();
    let dir = downloads(&mut app, &["psalm.mp3"]);
    query(&mut app, "psalm");
    let mut ui = Simulator::new(app.view_operator());
    ui.click("psalm.mp3").expect("the result row");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    let points: Vec<&Point> = app.program.deck.items().iter().map(|i| &i.point).collect();
    assert_eq!(
        points,
        [&Point::file(dir.path().join("psalm.mp3"), Kind::Audio)]
    );
}

#[test]
fn the_menu_wins_when_it_is_open() {
    let mut app = app();
    let _dir = downloads(&mut app, &["150 intro.mp3"]);
    query(&mut app, "150");
    let _ = app.update(v(ProgramMsg::MenuToggle));
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    assert_eq!(app.program.add.at, 0, "the menu takes the arrows");
    let _ = app.update(Msg::Clear);
    assert!(app.program.menu.is_none());
    assert_eq!(app.program.add.query, "150", "the menu takes Escape first");
    assert_eq!(app.program.add.results.len(), 2);
}

#[test]
fn the_stored_preview_follows_the_highlight() {
    let mut app = app();
    with_bible(&mut app);
    query(&mut app, "gen 1 1-2");
    assert!(matches!(app.program.add.results[0], AddHit::Bible(_)));
    assert!(matches!(app.program.add.results[1], AddHit::Hymn(_)));
    let preview = &app.program.add.preview;
    assert!(
        matches!(preview, Some(SlideContent::Verses { .. })),
        "{preview:?}"
    );
    let _ = app.update(v(ProgramMsg::MoveSelection(1)));
    let preview = &app.program.add.preview;
    assert!(
        matches!(preview, Some(SlideContent::Styled(_))),
        "{preview:?}"
    );
    let _ = app.update(Msg::Clear);
    assert_eq!(app.program.add.preview, None);
}
