use sda_app::msg::{ExplorerMsg, ProgramMsg};
use sda_app::state::explorer::{self, Body};
use sda_app::{App, Msg, Tab};
use sda_core::media;
use std::path::Path;
use std::time::Duration;

fn e(m: ExplorerMsg) -> Msg {
    Msg::Explorer(m)
}

fn listed(seq: u64, dir: &Path) -> Msg {
    e(ExplorerMsg::Listed(
        seq,
        media::list_dir(dir).map_err(|e| e.to_string()),
    ))
}

/// A temp folder with two pictures, one text file and one sub folder.
fn church() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for n in ["a.jpg", "b.jpg", "notes.txt"] {
        std::fs::write(d.path().join(n), b"x").unwrap();
    }
    std::fs::create_dir(d.path().join("Videos")).unwrap();
    d
}

/// An app on the Program tab whose explorer shows `dir`, listed.
fn at(dir: &Path) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(dir.to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, dir));
    app
}

#[test]
fn opening_a_folder_shows_its_path_at_once_and_saves_it() {
    let d = church();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    assert_eq!(app.explorer.dir, d.path());
    assert!(matches!(app.explorer.body, Body::Opening));
    assert_eq!(app.core.cfg.media_dir.as_deref(), d.path().to_str());
}

#[test]
fn opening_a_file_opens_the_folder_that_holds_it() {
    let d = church();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("a.jpg"))));
    assert_eq!(app.explorer.dir, d.path());
    assert_eq!(app.core.cfg.media_dir.as_deref(), d.path().to_str());
}

#[test]
fn a_listing_of_a_folder_the_operator_left_is_dropped() {
    let a = church();
    let b = tempfile::tempdir().unwrap();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(a.path().to_path_buf())));
    let old = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Open(b.path().to_path_buf())));
    let _ = app.update(listed(old, a.path()));
    assert!(matches!(app.explorer.body, Body::Opening));
    assert_eq!(app.explorer.dir, b.path());
}

#[test]
fn after_refresh_the_stale_listing_is_dropped_and_the_newest_is_taken() {
    let d = church();
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let old = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Refresh));
    let _ = app.update(e(ExplorerMsg::Listed(old, Err("stale".into()))));
    assert!(matches!(app.explorer.body, Body::Opening));
    let new = app.explorer.seq;
    let _ = app.update(listed(new, d.path()));
    let Body::Listed(l) = &app.explorer.body else {
        panic!("the newest listing is shown");
    };
    assert_eq!(l.files.len(), 2);
}

#[test]
fn a_click_on_a_file_adds_it_after_the_selected_point_and_selects_it() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    app.explorer.last_add = None;
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("b.jpg"))));
    let names: Vec<String> = app
        .program
        .deck
        .items()
        .iter()
        .map(|i| {
            i.path()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, ["a.jpg", "b.jpg"]);
    assert_eq!(app.program.selected, Some(1));
    assert!(explorer::in_program(&app, &d.path().join("a.jpg")));
    assert!(!explorer::in_program(&app, &d.path().join("c.jpg")));
}

#[test]
fn a_double_click_adds_the_file_once() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 1);
    app.explorer.last_add = app
        .explorer
        .last_add
        .take()
        .map(|(p, t)| (p, t - Duration::from_millis(500)));
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(
        app.program.deck.len(),
        2,
        "a later click adds a second copy"
    );
}

#[test]
fn a_file_that_vanished_is_not_added_and_the_folder_is_read_again() {
    let d = church();
    let mut app = at(d.path());
    std::fs::remove_file(d.path().join("a.jpg")).unwrap();
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 0);
    assert!(app.explorer.seq > seq, "a new folder read started");
}

#[test]
fn up_goes_to_the_parent_and_stops_at_the_root() {
    let d = church();
    let mut app = at(&d.path().join("Videos"));
    let _ = app.update(e(ExplorerMsg::Up));
    assert_eq!(app.explorer.dir, d.path());
    let root = d.path().ancestors().last().unwrap().to_path_buf();
    let mut app = at(&root);
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Up));
    assert_eq!((app.explorer.dir.clone(), app.explorer.seq), (root, seq));
}

#[test]
fn an_unreadable_folder_is_not_shown_as_empty() {
    let d = church();
    let app = at(&d.path().join("gone"));
    assert!(matches!(app.explorer.body, Body::Unreadable));
}

#[test]
fn a_saved_folder_that_is_gone_opens_its_nearest_parent_with_a_notice() {
    let d = church();
    let mut app = App::for_test();
    app.core.cfg.media_dir = Some(d.path().join("sabbath").to_string_lossy().into_owned());
    let _ = app.update(Msg::Tab(Tab::Program));
    assert_eq!(app.explorer.dir, d.path());
    assert!(app.explorer.gone.is_some());
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    assert!(
        app.explorer.gone.is_none(),
        "the notice goes with the next move"
    );
}

#[test]
fn the_folder_is_read_again_when_the_program_tab_opens_and_on_refresh() {
    let d = church();
    let mut app = at(d.path());
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Refresh));
    assert_eq!(app.explorer.seq, seq + 1);
    assert!(
        matches!(app.explorer.body, Body::Listed(_)),
        "the old tiles stay until the new ones land"
    );
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Tab(Tab::Program));
    assert_eq!(app.explorer.seq, seq + 2);
}

#[test]
fn a_file_lumen_cannot_open_is_never_added() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("notes.txt"))));
    assert_eq!(app.program.deck.len(), 0);
    assert_eq!(
        app.program.skipped, 0,
        "the explorer shows no such tile so no skipped count either"
    );
}
