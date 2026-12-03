//! The music slot of the Media tab: a sound row loads it and no slide.
#![cfg(unix)]

use sda_app::msg::VideosMsg;
use sda_app::{App, Msg, Tab};
use sda_media::{Player, State};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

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

/// A paused player on the fake ffmpeg. The caller holds `ENV`.
fn player(name: &str) -> Arc<Player> {
    let fake = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
    ));
    // SAFETY: every test in this file holds `ENV`.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    unsafe { std::env::set_var("FAKE_FRAMES", "60") };
    let p = Arc::new(Player::open(&fake, Path::new(name), (320, 180)).unwrap());
    unsafe { std::env::remove_var("FAKE_FRAMES") };
    p
}

/// Rows a.jpg, song.mp3, clip.mp4. The sound row is selected and its
/// player is open and paused. The caller holds `ENV`.
fn music_app() -> (App, Arc<Player>) {
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3", "clip.mp4"]);
    let _ = app.update(v(VideosMsg::Select(1)));
    let id = app.videos.deck.items()[1].id;
    let p = player("song.mp3");
    let _ = app.update(v(VideosMsg::MusicOpened(id, Ok(p.clone()))));
    (app, p)
}

fn music_id(app: &App) -> Option<u64> {
    app.videos.music.as_ref().map(|m| m.id)
}

#[test]
fn a_selected_sound_loads_paused_and_opens_no_preview_player() {
    let _env = lock();
    let (app, p) = music_app();
    assert_eq!(music_id(&app), Some(app.videos.deck.items()[1].id));
    assert_eq!(p.state(), State::Paused);
    assert!(app.videos.player.is_none());
    assert!(!app.videos.opening);
    assert!(!sda_app::state::videos::preview_waiting(&app));
}

#[test]
fn a_sound_added_first_is_loaded_and_silent() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.videos.deck.items()[0].id;
    assert_eq!(
        music_id(&app),
        Some(id),
        "the first row is selected at once"
    );
    let p = player("song.mp3");
    let _ = app.update(v(VideosMsg::MusicOpened(id, Ok(p.clone()))));
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn another_kind_of_row_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    p.play();
    for row in [0, 2] {
        let _ = app.update(v(VideosMsg::Select(row)));
        assert!(app.videos.music.as_ref().unwrap().player.is_some());
    }
    let _ = app.update(v(VideosMsg::Select(0)));
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn another_sound_row_swaps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(VideosMsg::Select(3)));
    let m = app.videos.music.as_ref().unwrap();
    assert_eq!(m.id, app.videos.deck.items()[3].id);
    assert!(m.player.is_none(), "the new sound still opens");
}

#[test]
fn a_late_result_for_a_sound_that_is_not_loaded_is_dropped() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let old = app.videos.deck.items()[1].id;
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(VideosMsg::Select(3)));
    let _ = app.update(v(VideosMsg::MusicOpened(old, Ok(player("song.mp3")))));
    assert!(app.videos.music.as_ref().unwrap().player.is_none());
}

#[test]
fn a_failed_open_shows_on_the_row_and_unloads_the_music() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.videos.deck.items()[0].id;
    let _ = app.update(v(VideosMsg::MusicOpened(id, Err("Invalid data".into()))));
    assert!(app.videos.music.is_none());
    assert_eq!(
        app.videos.deck.items()[0].error.as_deref(),
        Some("Invalid data")
    );
}

#[test]
fn removing_the_music_row_or_clearing_unloads_it() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let _ = app.update(v(VideosMsg::Remove(1)));
    assert!(app.videos.music.is_none());
    let (mut app, _p) = music_app();
    let _ = app.update(v(VideosMsg::Clear));
    let _ = app.update(v(VideosMsg::Clear));
    assert!(app.videos.music.is_none());
}

#[test]
fn the_music_belongs_to_one_row_of_a_file_added_twice() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["song.mp3"]);
    let _ = app.update(v(VideosMsg::Remove(3)));
    assert_eq!(music_id(&app), Some(app.videos.deck.items()[1].id));
}

#[test]
fn moving_the_music_row_keeps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let id = music_id(&app);
    let _ = app.update(v(VideosMsg::Select(1)));
    let _ = app.update(v(VideosMsg::MoveSelected(1)));
    assert_eq!(app.videos.deck.items()[2].name(), "song.mp3");
    assert_eq!(music_id(&app), id);
    assert!(app.videos.music.as_ref().unwrap().player.is_some());
}

#[test]
fn a_deck_of_a_photo_and_a_sound_goes_live_with_one_slide() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(VideosMsg::PresentFrom(1)));
    assert!(
        !app.live.present.is_loaded(),
        "a sound row presents nothing"
    );
    let _ = app.update(v(VideosMsg::PresentFrom(0)));
    assert_eq!(app.live.present.slide_count(), 1);
}
