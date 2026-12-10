//! Undo of a removed point, the short toasts, and Add to program in Settings.

use sda_app::msg::ProgramMsg;
use sda_app::{App, Msg, Tab};
use sda_core::program;
use std::path::{Path, PathBuf};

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

fn abc() -> App {
    let mut app = app();
    add(&mut app, &["a.jpg", "b.jpg", "c.jpg"]);
    app
}

fn names(app: &App) -> Vec<String> {
    let deck = app.program.deck.items();
    deck.iter()
        .map(|i| sda_app::state::program::title(app, i))
        .collect()
}

fn saved_paths(app: &App) -> Vec<PathBuf> {
    program::load_all(&app.core.paths.programs)[0]
        .points
        .iter()
        .filter_map(|p| p.path().map(Path::to_path_buf))
        .collect()
}

#[test]
fn undo_puts_the_point_back_where_it_was() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(1)));
    assert_eq!(names(&app), ["a.jpg", "c.jpg"]);
    let _ = app.update(v(ProgramMsg::Undo));
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(
        saved_paths(&app),
        [
            PathBuf::from("a.jpg"),
            PathBuf::from("b.jpg"),
            PathBuf::from("c.jpg")
        ]
    );
    assert!(app.program.undo.is_none());
}

#[test]
fn undo_keeps_only_the_last_removal() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let _ = app.update(v(ProgramMsg::Undo));
    let _ = app.update(v(ProgramMsg::Undo));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
}

#[test]
fn a_program_switch_forgets_the_undo() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let first = app.program.programs[app.program.open].id.clone();
    let _ = app.update(v(ProgramMsg::New));
    let back = app
        .program
        .programs
        .iter()
        .position(|p| p.id == first)
        .unwrap();
    let _ = app.update(v(ProgramMsg::Switch(back)));
    assert!(app.program.toast.is_none());
    let _ = app.update(v(ProgramMsg::Undo));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
}

#[test]
fn clear_leaves_nothing_to_undo() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.deck.is_empty());
    let _ = app.update(v(ProgramMsg::Undo));
    assert!(app.program.deck.is_empty());
}

#[test]
fn a_stale_toast_timer_does_not_hide_a_newer_toast() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let first = app.program.toast.as_ref().unwrap().seq;
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let second = app.program.toast.as_ref().unwrap().seq;
    assert_ne!(first, second);
    let _ = app.update(v(ProgramMsg::ToastGone(first)));
    assert!(app.program.toast.is_some());
    let _ = app.update(v(ProgramMsg::ToastGone(second)));
    assert!(app.program.toast.is_none());
}

#[test]
fn undo_with_a_shorter_list_puts_the_point_last() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(2)));
    let undo = app.program.undo.clone();
    // A second removal replaces the undo, so the first one is put back by hand.
    let _ = app.update(v(ProgramMsg::Remove(0)));
    app.program.undo = undo;
    let _ = app.update(v(ProgramMsg::Undo));
    assert_eq!(names(&app), ["b.jpg", "c.jpg"]);
    assert_eq!(app.program.selected, Some(1));
}

#[test]
fn undo_of_a_sound_point_keeps_its_screen() {
    use sda_core::media::Kind;
    use sda_core::program::{Point, Screen};
    let mut app = app();
    let sound = Point::File {
        path: "song.mp3".into(),
        kind: Kind::Audio,
        screen: Screen::Theme,
    };
    let _ = app.update(v(ProgramMsg::AddPoint(sound.clone())));
    let _ = app.update(v(ProgramMsg::RemoveSelected));
    assert!(app.program.deck.is_empty());
    let _ = app.update(v(ProgramMsg::Undo));
    assert_eq!(app.program.deck.points(), std::slice::from_ref(&sound));
    assert_eq!(
        program::load_all(&app.core.paths.programs)[0].points,
        [sound]
    );
}

#[test]
fn an_add_on_the_program_tab_shows_no_toast() {
    let mut app = abc();
    assert!(app.program.toast.is_none());
    let h =
        sda_app::state::program::hymn_point(app.core.searcher.as_ref().unwrap().entry(0).unwrap());
    let _ = app.update(v(ProgramMsg::AddPoint(h)));
    assert_eq!(app.program.deck.len(), 4);
    assert!(app.program.toast.is_none());
}

#[test]
fn an_add_from_the_hymns_tab_shows_the_program_name_there() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(2));
    let _ = app.update(Msg::AddToProgram);
    assert_eq!(app.program.deck.len(), 1);
    let name = app.program.programs[app.program.open].name.clone();
    let want = app.core.strings.program_added_fmt.replace("{}", &name);
    let mut ui = iced_test::Simulator::new(app.view_operator());
    assert!(
        ui.find(want.as_str()).is_ok(),
        "the add toast on the Hymns tab"
    );
}

#[test]
fn a_download_can_join_the_program() {
    use sda_app::msg::DownloadsMsg;
    use sda_core::media::Kind;
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Downloads(DownloadsMsg::AddToProgram(
        "clip.mp4".into(),
    )));
    let points = app.program.deck.points();
    assert_eq!(
        points,
        [program::Point::file("clip.mp4".into(), Kind::Video)]
    );
    assert!(app.program.toast.is_some());
    let _ = app.update(Msg::Downloads(DownloadsMsg::AddToProgram(
        "notes.txt".into(),
    )));
    assert_eq!(app.program.deck.len(), 1);
}

fn key(k: iced::keyboard::Key, status: iced::event::Status, tab: Tab) -> Option<Msg> {
    use iced::keyboard;
    let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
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
    sda_app::shortcuts::filter(event, status, iced::window::Id::unique(), tab, None)
}

#[test]
fn the_undo_key_is_program_only() {
    use iced::event::Status;
    let z = || iced::keyboard::Key::Character("z".into());
    assert!(matches!(
        key(z(), Status::Ignored, Tab::Program),
        Some(Msg::Program(ProgramMsg::Undo))
    ));
    assert!(key(z(), Status::Ignored, Tab::Hymns).is_none());
    assert!(key(z(), Status::Captured, Tab::Program).is_none());
}

#[test]
fn the_undo_button_in_the_footer_sends_undo() {
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let mut ui = iced_test::Simulator::new(app.view_operator());
    // The toast keeps the word and the cut title apart.
    assert!(
        ui.find(&*app.core.strings.program_removed).is_ok(),
        "the removal toast in the footer"
    );
    assert!(ui.find("b.jpg").is_ok(), "the removed title");
    ui.click(&*app.core.strings.program_undo).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::Undo)))
    );
    for m in msgs {
        let _ = app.update(m);
    }
    assert_eq!(names(&app), ["a.jpg", "b.jpg", "c.jpg"]);
}

#[test]
fn the_toast_knows_its_kind() {
    use sda_app::state::program::ToastKind;
    let mut app = abc();
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let toast = app.program.toast.as_ref().expect("a toast");
    assert_eq!(toast.kind, ToastKind::Removed);
    assert_eq!(toast.text, "b.jpg");
    // A language switch changes the strings but not what the toast is.
    app.core.strings = sda_core::i18n::Strings::for_language(sda_core::i18n::Language::Ro);
    let mut ui = iced_test::Simulator::new(app.view_operator());
    assert!(
        ui.find(&*app.core.strings.program_removed).is_ok(),
        "the footer still shows the removal toast"
    );
    drop(ui);
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(2));
    let _ = app.update(Msg::AddToProgram);
    let toast = app.program.toast.as_ref().expect("a toast");
    assert_eq!(toast.kind, ToastKind::Added);
}
