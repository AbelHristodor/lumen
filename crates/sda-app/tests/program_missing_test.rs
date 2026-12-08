//! A point whose file, hymn or Bible version is gone stays in the program
//! with a warning, cannot go live and can be pointed at a new file.

use iced_test::Simulator;
use sda_app::msg::ProgramMsg;
use sda_app::{App, Msg, Tab};
use sda_core::media::Kind;
use sda_core::program::{self, Point, Program};
use std::path::{Path, PathBuf};

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

/// An app that opens a saved program of `points`, with its folders in `dir`.
fn open_saved(dir: &Path, points: Vec<Point>) -> App {
    let p = Program {
        id: "p1".into(),
        name: "Service".into(),
        points,
    };
    program::save(&dir.join("programs"), &p).expect("save program");
    let mut app = App::for_test_with_config(dir.join("themes"), Default::default());
    // Boot runs these once the index and the Bible folder are known.
    sda_app::state::program::refresh_hymns(&mut app);
    let _ = sda_app::state::program::refresh_bibles(&mut app);
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

/// A file that exists, with only a name that gives it a kind.
fn real(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, b"x").expect("write file");
    path
}

fn missing(app: &App) -> Vec<bool> {
    app.program.deck.items().iter().map(|i| i.missing).collect()
}

#[test]
fn a_file_that_is_gone_shows_as_missing_when_the_program_opens() {
    let dir = tempfile::tempdir().unwrap();
    let here = real(dir.path(), "here.mp4");
    let app = open_saved(
        dir.path(),
        vec![
            Point::file(here, Kind::Video),
            Point::file("/nope/gone.mp4".into(), Kind::Video),
        ],
    );
    assert_eq!(missing(&app), [false, true]);
}

#[test]
fn a_point_added_now_is_never_checked() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open_saved(dir.path(), vec![]);
    let _ = app.update(v(ProgramMsg::FilesChosen(vec!["made-up.jpg".into()])));
    assert_eq!(missing(&app), [false]);
}

#[test]
fn a_file_that_comes_back_is_no_longer_missing_when_the_tab_opens_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("late.mp3");
    let mut app = open_saved(dir.path(), vec![Point::file(path.clone(), Kind::Audio)]);
    assert_eq!(missing(&app), [true]);
    real(dir.path(), "late.mp3");
    let _ = app.update(Msg::Tab(Tab::Hymns));
    assert_eq!(missing(&app), [true], "only the Program tab checks");
    let _ = app.update(Msg::Tab(Tab::Program));
    assert_eq!(missing(&app), [false]);
}

#[test]
fn next_point_skips_a_missing_point() {
    let dir = tempfile::tempdir().unwrap();
    let a = real(dir.path(), "a.mp3");
    let c = real(dir.path(), "c.mp3");
    let mut app = open_saved(
        dir.path(),
        vec![
            Point::file(a, Kind::Audio),
            Point::file(dir.path().join("b.mp3"), Kind::Audio),
            Point::file(c, Kind::Audio),
        ],
    );
    let ids = app.program.deck.ids();
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.program.place, Some(ids[0]));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.program.place, Some(ids[2]));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    assert_eq!(
        app.program.place,
        Some(ids[2]),
        "go live does nothing on it"
    );
}

fn sound_keep(path: PathBuf) -> Point {
    Point::File {
        path,
        kind: Kind::Audio,
        screen: program::Screen::Keep,
    }
}

/// [real a.jpg, gone old.mp3 with Screen::Keep] and the id of row 1.
fn with_gone_sound(dir: &Path) -> (App, u64) {
    let a = real(dir, "a.jpg");
    let app = open_saved(
        dir,
        vec![Point::file(a, Kind::Image), sound_keep(dir.join("old.mp3"))],
    );
    let id = app.program.deck.items()[1].id;
    (app, id)
}

#[test]
fn locate_swaps_the_path_and_keeps_the_place_and_the_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, id) = with_gone_sound(dir.path());
    let new = real(dir.path(), "new.mp3");
    let _ = app.update(v(ProgramMsg::Located(id, Some(new.clone()))));
    let item = &app.program.deck.items()[1];
    assert_eq!(item.id, id);
    assert_eq!(item.point, sound_keep(new.clone()));
    assert!(!item.missing);
    let saved = program::load_all(&app.core.paths.programs);
    assert_eq!(saved[0].points[1], sound_keep(new));
}

#[test]
fn locate_takes_the_kind_of_the_new_file() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, id) = with_gone_sound(dir.path());
    let new = real(dir.path(), "new.mp4");
    let _ = app.update(v(ProgramMsg::Located(id, Some(new))));
    assert_eq!(app.program.deck.items()[1].kind(), Some(Kind::Video));
}

#[test]
fn locate_with_a_file_that_is_not_media_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, id) = with_gone_sound(dir.path());
    let before = app.program.deck.points();
    let _ = app.update(v(ProgramMsg::Located(id, Some(real(dir.path(), "x.txt")))));
    assert!(app.program.deck.items()[1].missing);
    assert_eq!(app.program.deck.points(), before);
}

#[test]
fn located_for_a_row_that_is_gone_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, id) = with_gone_sound(dir.path());
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let before = app.program.deck.points();
    let _ = app.update(v(ProgramMsg::Located(id, Some(real(dir.path(), "n.mp3")))));
    assert_eq!(app.program.deck.points(), before);
    let saved = program::load_all(&app.core.paths.programs);
    assert_eq!(saved[0].points, before);
}

#[test]
fn a_missing_point_stays_in_the_saved_file_after_other_edits() {
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _) = with_gone_sound(dir.path());
    let b = real(dir.path(), "b.jpg");
    let _ = app.update(v(ProgramMsg::FilesChosen(vec![b])));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let saved = program::load_all(&app.core.paths.programs);
    assert!(
        saved[0]
            .points
            .contains(&sound_keep(dir.path().join("old.mp3")))
    );
    assert_eq!(saved[0].points.len(), 2);
}

const HYMNS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../sda-core/tests/fixtures");

#[test]
fn locate_on_a_hymn_replaces_it_through_the_add_box() {
    let dir = tempfile::tempdir().unwrap();
    let a = real(dir.path(), "a.jpg");
    let gone = Point::Hymn {
        path: "/nope/999.pptx".into(),
        number: Some("999".into()),
        title: "Gone Hymn".into(),
        library: "test".into(),
    };
    let mut app = open_saved(dir.path(), vec![gone, Point::file(a.clone(), Kind::Image)]);
    assert_eq!(missing(&app), [true, false]);
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::Locate(0)));
    assert_eq!(app.program.add.replace, Some(id));
    assert_eq!(app.program.add.query, "999 Gone Hymn");
    let _ = app.update(v(ProgramMsg::Query("150".into())));
    let _ = app.update(v(ProgramMsg::ResultPick(0)));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, id);
    assert_eq!(
        items[0].point.path(),
        Some(Path::new(HYMNS).join("150.pptx").as_path())
    );
    assert!(!items[0].missing);
    assert_eq!(items[1].point, Point::file(a, Kind::Image));
}

#[test]
fn locate_on_a_bible_point_types_its_reference() {
    let dir = tempfile::tempdir().unwrap();
    let gone = Point::Bible {
        version: "en_none".into(),
        book: 42,
        chapter: 3,
        verses: vec![16, 17],
    };
    let mut app = open_saved(dir.path(), vec![gone]);
    assert_eq!(missing(&app), [true]);
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::Locate(0)));
    assert_eq!(app.program.add.replace, Some(id));
    assert_eq!(app.program.add.query, "John 3:16-17");
}

#[test]
fn the_missing_row_shows_the_warning_and_the_button() {
    let dir = tempfile::tempdir().unwrap();
    let (app, id) = with_gone_sound(dir.path());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("File not found").is_ok());
    ui.click("Locate").expect("the locate button");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::Locate(1)))),
        "{msgs:?} for {id}"
    );
}

#[test]
fn a_missing_hymn_and_a_missing_version_say_what_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let hymn = Point::Hymn {
        path: "/nope/999.pptx".into(),
        number: Some("999".into()),
        title: "Gone Hymn".into(),
        library: "test".into(),
    };
    let bible = Point::Bible {
        version: "en_none".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let app = open_saved(dir.path(), vec![hymn, bible]);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Hymn not found").is_ok());
    assert!(ui.find("Bible version not installed").is_ok());
}

#[test]
fn go_live_is_disabled_on_a_missing_row() {
    let dir = tempfile::tempdir().unwrap();
    let hymn = Point::Hymn {
        path: Path::new(HYMNS).join("150.pptx"),
        number: Some("150".into()),
        title: String::new(),
        library: "test".into(),
    };
    let mut app = open_saved(
        dir.path(),
        vec![hymn, sound_keep(dir.path().join("old.mp3"))],
    );
    assert_eq!(missing(&app), [false, true]);
    let label = app.core.strings.go_live.clone();
    let _ = app.update(v(ProgramMsg::Select(0)));
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).expect("the go live button");
    assert!(
        ui.into_messages().next().is_some(),
        "enabled on a ready row"
    );
    let _ = app.update(v(ProgramMsg::Select(1)));
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).expect("the go live button");
    assert!(ui.into_messages().next().is_none());
}

#[test]
fn a_missing_ppt_with_no_converter_shows_the_missing_frame() {
    use sda_app::msg::SettingsMsg;
    let dir = tempfile::tempdir().unwrap();
    let mut app = open_saved(
        dir.path(),
        vec![Point::file("/nope/old.ppt".into(), Kind::Pptx)],
    );
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(None)));
    let _ = app.update(v(ProgramMsg::Select(0)));
    assert_eq!(missing(&app), [true]);
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(s.program_install_hint.as_str()).is_err());
    assert!(ui.find(s.detect_again.as_str()).is_err());
    assert!(ui.find(s.program_locate.as_str()).is_ok());
}
