//! The program menu: switch, create, rename and delete programs.

use iced::{event, keyboard, window};
use iced_test::Simulator;
use sda_app::msg::ProgramMsg;
use sda_app::msg::program::LoadedImage;
use sda_app::state::program::live_item;
use sda_app::{App, Msg, Tab};
use sda_core::program;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn open_name(app: &App) -> &str {
    &app.program.programs[app.program.open].name
}

#[test]
fn new_creates_opens_and_starts_a_rename() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::New));
    assert_eq!(app.program.programs.len(), 2);
    assert_eq!(open_name(&app), "New program");
    let menu = app.program.menu.as_ref().expect("the menu opens");
    assert_eq!(menu.rename.as_deref(), Some("New program"));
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

fn saved_names(app: &App) -> Vec<String> {
    program::load_all(&app.core.paths.programs)
        .into_iter()
        .map(|p| p.name)
        .collect()
}

fn index_of(app: &App, name: &str) -> usize {
    app.program
        .programs
        .iter()
        .position(|p| p.name == name)
        .unwrap()
}

/// An app with saved programs `a`, `b` and `c` and `b` open.
fn abc() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let programs = dir.path().join("programs");
    for id in ["a", "b", "c"] {
        let p = program::Program {
            id: id.into(),
            name: id.into(),
            points: vec![program::Point::file(
                format!("{id}.jpg").into(),
                sda_core::media::Kind::Image,
            )],
        };
        program::save(&programs, &p).unwrap();
    }
    let cfg = sda_core::library::Config {
        program: Some("b".into()),
        ..Default::default()
    };
    let mut app = App::for_test_with_config(dir.path().join("themes"), cfg);
    let _ = app.update(Msg::Tab(Tab::Program));
    (dir, app)
}

#[test]
fn rename_saves_and_keeps_the_program_open() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let deck = app.program.deck.ids();
    let _ = app.update(v(ProgramMsg::RenameStart));
    let _ = app.update(v(ProgramMsg::RenameEdit("Sabbath morning".into())));
    let _ = app.update(v(ProgramMsg::RenameDone));
    assert_eq!(saved_names(&app), ["Sabbath morning"]);
    assert_eq!(open_name(&app), "Sabbath morning");
    assert_eq!(app.program.deck.ids(), deck);
    assert!(app.program.menu.is_none(), "the menu closes");
}

#[test]
fn a_rename_keeps_open_on_the_same_program_after_the_sort() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::RenameStart));
    let _ = app.update(v(ProgramMsg::RenameEdit("z".into())));
    let _ = app.update(v(ProgramMsg::RenameDone));
    assert_eq!(app.program.open, 2);
    assert_eq!(open_name(&app), "z");
    assert_eq!(saved_names(&app), ["a", "c", "z"]);
}

#[test]
fn a_blank_rename_keeps_the_old_name() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(ProgramMsg::RenameStart));
    let _ = app.update(v(ProgramMsg::RenameEdit("  ".into())));
    let _ = app.update(v(ProgramMsg::RenameDone));
    assert_eq!(open_name(&app), "Program");
    assert_eq!(saved_names(&app), ["Program"]);
    assert!(app.program.menu.is_none(), "the menu closes");
}

#[test]
fn escape_during_a_rename_keeps_the_old_name() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::RenameStart));
    let _ = app.update(v(ProgramMsg::RenameEdit("Other".into())));
    let _ = app.update(Msg::Clear);
    let _ = app.update(v(ProgramMsg::GoLive));
    assert_eq!(open_name(&app), "Program");
}

#[test]
fn escape_closes_the_menu() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::MenuToggle));
    assert!(app.program.menu.is_some());
    let _ = app.update(Msg::Clear);
    assert!(app.program.menu.is_none());
}

#[test]
fn the_filter_ignores_case_and_accents() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::New));
    let _ = app.update(v(ProgramMsg::RenameEdit("Învățătură".into())));
    let _ = app.update(v(ProgramMsg::RenameDone));
    let _ = app.update(v(ProgramMsg::MenuToggle));
    let _ = app.update(v(ProgramMsg::MenuFilter("INVATA".into())));
    let rows: Vec<&str> = sda_app::state::program::menu_rows(&app)
        .into_iter()
        .map(|i| app.program.programs[i].name.as_str())
        .collect();
    assert_eq!(rows, ["Învățătură"]);
}

#[test]
fn up_down_and_enter_switch_through_the_shown_rows() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::MenuToggle));
    assert_eq!(app.program.menu.as_ref().unwrap().at, 1);
    let _ = app.update(v(ProgramMsg::MoveSelection(5)));
    assert_eq!(app.program.menu.as_ref().unwrap().at, 2);
    let _ = app.update(v(ProgramMsg::GoLive));
    assert_eq!(open_name(&app), "c");
    assert!(app.program.menu.is_none());
}

#[test]
fn switching_keeps_what_is_live() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::New));
    let _ = app.update(v(ProgramMsg::Switch(index_of(&app, "Program"))));
    assert_eq!(app.live.present.title, "a.jpg");
    assert_eq!(live_item(&app), None);
    assert_eq!(app.program.place, None);
    let _ = app.update(v(ProgramMsg::Switch(index_of(&app, "New program"))));
    assert_eq!(app.live.present.title, "a.jpg");
    assert!(app.program.deck.is_empty());
}

#[test]
fn a_switch_drops_the_row_caches_of_the_old_program() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let id = app.program.deck.ids()[0];
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Ok(loaded()))));
    let _ = app.update(v(ProgramMsg::New));
    assert!(app.program.thumbs.is_empty());
    assert!(app.program.images.is_empty());
}

#[test]
fn delete_asks_then_opens_the_neighbor() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::MenuToggle));
    let _ = app.update(v(ProgramMsg::DeleteAsk));
    assert_eq!(app.program.programs.len(), 3);
    let _ = app.update(v(ProgramMsg::DeleteConfirm));
    assert_eq!(open_name(&app), "c");
    assert!(!app.core.paths.programs.join("b.json").exists());
    assert_eq!(saved_names(&app), ["a", "c"]);
}

#[test]
fn deleting_the_last_row_opens_the_one_before() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::Switch(2)));
    let _ = app.update(v(ProgramMsg::DeleteAsk));
    let _ = app.update(v(ProgramMsg::DeleteConfirm));
    assert_eq!(open_name(&app), "b");
}

#[test]
fn deleting_the_only_program_leaves_an_empty_one() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(ProgramMsg::DeleteAsk));
    let _ = app.update(v(ProgramMsg::DeleteConfirm));
    assert_eq!(app.program.programs.len(), 1);
    assert_eq!(open_name(&app), "Program");
    assert!(app.program.deck.is_empty());
    assert!(saved_names(&app).is_empty());
}

#[test]
fn a_late_loader_result_misses_the_new_program() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let a = app.program.deck.ids()[0];
    let _ = app.update(v(ProgramMsg::New));
    add(&mut app, &["b.jpg"]);
    let b = app.program.deck.ids()[0];
    let _ = app.update(v(ProgramMsg::ImageLoaded(a, Ok(loaded()))));
    assert!(!app.program.images.contains_key(Path::new("b.jpg")));
    assert!(!app.program.thumbs.contains_key(&b));
    assert_ne!(a, b);
}

fn key(k: keyboard::Key, modifiers: keyboard::Modifiers, tab: Tab) -> Option<Msg> {
    let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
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
        event::Status::Ignored,
        window::Id::unique(),
        tab,
        None,
    )
}

#[test]
fn the_menu_keys_map_on_the_program_tab_only() {
    use keyboard::{Key, Modifiers, key::Named};
    let cmd = Modifiers::COMMAND;
    let none = Modifiers::default();
    let p = || Key::Character("p".into());
    let n = || Key::Character("n".into());
    let f2 = || Key::Named(Named::F2);
    assert!(matches!(
        key(p(), cmd, Tab::Program),
        Some(Msg::Program(ProgramMsg::MenuToggle))
    ));
    assert!(matches!(
        key(n(), cmd, Tab::Program),
        Some(Msg::Program(ProgramMsg::New))
    ));
    assert!(matches!(
        key(f2(), none, Tab::Program),
        Some(Msg::Program(ProgramMsg::RenameStart))
    ));
    assert!(key(p(), cmd, Tab::Hymns).is_none());
    assert!(key(n(), cmd, Tab::Hymns).is_none());
    assert!(key(f2(), none, Tab::Hymns).is_none());
}

#[test]
fn the_header_opens_the_menu_and_a_row_click_switches() {
    let (_dir, mut app) = abc();
    let mut ui = Simulator::new(app.view_operator());
    ui.click("b").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(app.program.menu.is_some());
    let mut ui = Simulator::new(app.view_operator());
    ui.click("a").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(open_name(&app), "a");
}

#[test]
fn the_delete_card_names_the_program_and_its_points() {
    let (_dir, mut app) = abc();
    let _ = app.update(v(ProgramMsg::MenuToggle));
    let _ = app.update(v(ProgramMsg::DeleteAsk));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Delete this program?").is_ok());
    assert!(ui.find("b").is_ok(), "the name");
    assert!(ui.find("· 1 point").is_ok(), "the count");
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

#[test]
fn new_then_a_name_then_enter_leaves_it_open_with_the_menu_closed() {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::New));
    let _ = app.update(v(ProgramMsg::RenameEdit("Vespers".into())));
    let _ = app.update(v(ProgramMsg::RenameDone));
    assert_eq!(open_name(&app), "Vespers");
    assert!(saved_names(&app).contains(&"Vespers".to_string()));
    assert!(app.program.menu.is_none());
}

fn renaming() -> App {
    let mut app = app();
    let _ = app.update(v(ProgramMsg::RenameStart));
    let _ = app.update(v(ProgramMsg::RenameEdit("Vespers".into())));
    app
}

#[test]
fn a_click_outside_the_rename_field_saves_the_name() {
    let mut app = renaming();
    let mut ui = Simulator::new(app.view_operator());
    ui.point_at((900.0, 500.0));
    let _ = ui.simulate(iced_test::simulator::click());
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert_eq!(saved_names(&app), ["Vespers"]);
    assert!(app.program.menu.is_none());
}

#[test]
fn a_click_in_the_rename_field_keeps_the_rename() {
    let mut app = renaming();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(iced_test::selector::id(sda_app::state::program::RENAME_ID))
        .expect("the rename field");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    let menu = app.program.menu.as_ref().expect("the rename runs");
    assert_eq!(menu.rename.as_deref(), Some("Vespers"));
}
