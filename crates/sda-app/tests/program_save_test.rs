//! The open program is the deck and every edit is on disk at once.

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

fn saved_paths(app: &App) -> Vec<PathBuf> {
    program::load_all(&app.core.paths.programs)[0]
        .points
        .iter()
        .filter_map(|p| p.path().map(Path::to_path_buf))
        .collect()
}

#[test]
fn an_edit_is_on_disk_at_once() {
    let mut app = app();
    add(&mut app, &["a.jpg", "b.jpg"]);
    assert_eq!(
        saved_paths(&app),
        [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")]
    );
}

fn names(app: &App) -> Vec<String> {
    let deck = app.program.deck.items();
    deck.iter()
        .map(|i| sda_app::state::program::title(app, i))
        .collect()
}

#[test]
fn a_new_point_goes_after_the_selected_row() {
    let mut app = app();
    add(&mut app, &["a.jpg", "b.jpg", "c.jpg"]);
    let _ = app.update(v(ProgramMsg::Select(0)));
    add(&mut app, &["x.jpg", "y.jpg"]);
    assert_eq!(names(&app), ["a.jpg", "x.jpg", "y.jpg", "b.jpg", "c.jpg"]);
    assert_eq!(app.program.selected, Some(2));
}

#[test]
fn the_app_reopens_the_program_it_had() {
    let dir = tempfile::tempdir().unwrap();
    let programs = dir.path().join("programs");
    for (id, name, file) in [("p1", "Alpha", "a.jpg"), ("p2", "Beta", "b.jpg")] {
        let p = program::Program {
            id: id.into(),
            name: name.into(),
            points: vec![program::Point::file(
                file.into(),
                sda_core::media::Kind::Image,
            )],
        };
        program::save(&programs, &p).unwrap();
    }
    let cfg = sda_core::library::Config {
        program: Some("p2".into()),
        ..Default::default()
    };
    let app = App::for_test_with_config(dir.path().join("themes"), cfg);
    assert_eq!(app.program.programs.len(), 2);
    assert_eq!(app.program.programs[app.program.open].name, "Beta");
    assert_eq!(names(&app), ["b.jpg"]);
    assert_eq!(app.tab, Tab::Program, "a program with points opens its tab");
}

#[test]
fn a_first_run_gets_one_empty_program() {
    let app = App::for_test();
    assert_eq!(app.program.programs.len(), 1);
    assert_eq!(app.program.programs[0].name, "Program");
    assert!(app.program.deck.is_empty());
    assert_eq!(app.tab, Tab::Hymns);
    assert!(
        program::load_all(&app.core.paths.programs).is_empty(),
        "nothing is written before an edit"
    );
}

#[test]
fn two_rows_of_one_file_are_independent() {
    let mut app = app();
    add(&mut app, &["a.jpg", "a.jpg"]);
    for id in app.program.deck.ids() {
        let px = std::sync::Arc::new(image::RgbaImage::new(4, 4));
        let img = sda_app::msg::program::LoadedImage {
            full: px.clone(),
            thumb: px,
        };
        let _ = app.update(v(ProgramMsg::ImageLoaded(id, Ok(img))));
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert_eq!(sda_app::state::program::live_item(&app), Some(0));
    assert!(app.program.images.contains_key(Path::new("a.jpg")));
    assert_eq!(saved_paths(&app), [PathBuf::from("a.jpg")]);
}

#[test]
fn clear_is_on_disk_at_once() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert_eq!(saved_paths(&app), Vec::<PathBuf>::new());
}

#[test]
fn a_loader_result_does_not_write_the_program() {
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let p = &app.program.programs[app.program.open];
    let file = app.core.paths.programs.join(format!("{}.json", p.id));
    std::fs::remove_file(&file).unwrap();
    let id = app.program.deck.items()[0].id;
    let px = std::sync::Arc::new(image::RgbaImage::new(4, 4));
    let img = sda_app::msg::program::LoadedImage {
        full: px.clone(),
        thumb: px,
    };
    let _ = app.update(v(ProgramMsg::ImageLoaded(id, Ok(img))));
    assert!(!file.exists());
}
