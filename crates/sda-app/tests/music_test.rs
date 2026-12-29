//! The music slot of the Program tab: a sound point plays in it on Go Live.
#![cfg(unix)]

use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::msg::ProgramMsg;
use sda_app::state::program::play_sound;
use sda_app::view::live_strip::{MUSIC_CLOSE_ID, MUSIC_ID, MUSIC_MUTED_ID, MUSIC_TOGGLE_ID};
use sda_app::{App, Msg, Tab};
use sda_core::present::{Presentation, Source};
use sda_core::program::{Point, Screen};
use sda_core::resolve::SlideContent;
use sda_media::{Player, State};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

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

/// Rows a.jpg, song.mp3, clip.mp4. The sound row went live, so it is
/// selected and its player is open and plays. The caller holds `ENV`.
fn music_app() -> (App, Arc<Player>) {
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3", "clip.mp4"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    let p = player("song.mp3");
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    (app, p)
}

fn music_id(app: &App) -> Option<u64> {
    app.program.music.as_ref().and_then(|m| m.id)
}

#[test]
fn selecting_a_sound_point_loads_nothing() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(ProgramMsg::Select(1)));
    assert!(app.program.music.is_none());
    let _ = app.update(v(ProgramMsg::MoveSelection(-1)));
    let _ = app.update(v(ProgramMsg::Press(1)));
    assert!(app.program.music.is_none());
}

#[test]
fn go_live_on_a_sound_point_loads_the_music_and_blanks_the_screen() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    app.live.go(hymn(&app));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    assert_eq!(music_id(&app), Some(id));
    assert!(app.live.present.blank);
    assert_eq!(app.live.present.point, Some(id));
    assert_eq!(app.live.present.title, "song.mp3");
    assert_eq!(app.program.place, Some(id));
    let p = player("song.mp3");
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    assert_eq!(p.state(), State::Playing, "it plays once it opens");
}

#[test]
fn a_live_sound_plays_and_opens_no_preview_player() {
    let _env = lock();
    let (app, p) = music_app();
    assert_eq!(music_id(&app), Some(app.program.deck.items()[1].id));
    assert_eq!(p.state(), State::Playing);
    assert!(app.program.player.is_none());
    assert!(!app.program.opening);
    assert!(!sda_app::state::program::preview_waiting(&app));
}

#[test]
fn a_sound_added_first_loads_nothing() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    assert_eq!(
        app.program.selected,
        Some(0),
        "the first row is selected at once"
    );
    assert!(app.program.music.is_none());
}

#[test]
fn another_kind_of_row_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    for row in [0, 2] {
        let _ = app.update(v(ProgramMsg::Select(row)));
        assert!(app.program.music.as_ref().unwrap().player.is_some());
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(
        p.state(),
        State::Playing,
        "a slide point going live keeps it"
    );
}

#[test]
fn another_sound_row_swaps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(m.id, Some(app.program.deck.items()[2].id));
    assert!(m.player.is_none(), "the new sound still opens");
}

#[test]
fn a_late_result_for_a_slot_that_was_replaced_is_dropped() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3", "other.mp3"]);
    let old = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::MusicOpened(old, Ok(player("song.mp3")))));
    assert!(app.program.music.as_ref().unwrap().player.is_none());
}

#[test]
fn a_failed_open_shows_on_the_row_and_unloads_the_music() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Err("Invalid data".into()))));
    assert!(app.program.music.is_none());
    assert_eq!(
        app.program.deck.items()[0].error.as_deref(),
        Some("Invalid data")
    );
}

#[test]
fn removing_a_playing_sound_row_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let m = app.program.music.as_ref().expect("the slot stays loaded");
    assert_eq!(m.id, None, "it no longer belongs to a row");
    assert!(m.player.is_some());
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn removing_a_row_never_swaps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let id = music_id(&app);
    // From the last row the add lands at the end.
    let _ = app.update(v(ProgramMsg::Select(2)));
    add(&mut app, &["other.mp3"]);
    let _ = app.update(v(ProgramMsg::Select(2)));
    let _ = app.update(v(ProgramMsg::Remove(2)));
    assert_eq!(
        sda_app::state::program::title(&app, &app.program.deck.items()[2]),
        "other.mp3"
    );
    assert_eq!(app.program.selected, Some(2), "the next row is selected");
    assert_eq!(
        music_id(&app),
        id,
        "the operator did not choose the other sound"
    );
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn removing_the_music_row_loads_no_next_sound() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3", "other.mp3"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(player("song.mp3")))));
    let _ = app.update(v(ProgramMsg::Remove(1)));
    assert_eq!(app.program.selected, Some(1), "other.mp3 is selected");
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(
        m.path,
        PathBuf::from("song.mp3"),
        "the slot keeps its sound"
    );
}

#[test]
fn the_music_belongs_to_one_row_of_a_file_added_twice() {
    let _env = lock();
    let (mut app, _p) = music_app();
    add(&mut app, &["song.mp3"]);
    let _ = app.update(v(ProgramMsg::Remove(2)));
    assert_eq!(music_id(&app), Some(app.program.deck.items()[1].id));
}

#[test]
fn moving_the_music_row_keeps_the_music() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let id = music_id(&app);
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::MoveSelected(1)));
    assert_eq!(
        sda_app::state::program::title(&app, &app.program.deck.items()[2]),
        "song.mp3"
    );
    assert_eq!(music_id(&app), id);
    assert!(app.program.music.as_ref().unwrap().player.is_some());
}

#[test]
fn a_deck_of_a_photo_and_a_sound_goes_live_with_one_slide() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    assert_eq!(
        app.live.present.slide_count(),
        1,
        "a sound shows one empty slide"
    );
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.slide_count(), 1);
}

#[test]
fn a_failed_sound_row_does_not_take_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    add(&mut app, &["bad.mp3"]);
    let bad = app.program.deck.items()[2].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let _ = app.update(v(ProgramMsg::MusicOpened(bad, Err("Invalid data".into()))));
    assert!(app.program.music.is_none(), "a failed open unloads");
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    assert_eq!(
        music_id(&app),
        Some(id),
        "a failed row cannot load, so the music stays"
    );
}

/// The body of `three_slides` of `views_test.rs`.
fn hymn(app: &App) -> Presentation {
    let hymn = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .entry(0)
        .unwrap()
        .clone();
    let slides: Vec<SlideContent> = hymn
        .slides
        .iter()
        .take(3)
        .cloned()
        .map(SlideContent::Styled)
        .collect();
    assert_eq!(slides.len(), 3, "fixture hymn needs three slides");
    let mut p = Presentation::default();
    p.load(
        hymn.title.clone(),
        None,
        slides,
        Source::Hymn(hymn.path.clone()),
    );
    p
}

#[test]
fn live_controls_never_touch_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    assert_eq!(p.state(), State::Playing);
    app.live.go(hymn(&app));
    for m in [
        Msg::LiveNext,
        Msg::LivePrev,
        Msg::LiveBlank,
        Msg::LiveBlank,
        Msg::Tab(Tab::Hymns),
        Msg::LiveStop,
    ] {
        let _ = app.update(m);
        assert_eq!(p.state(), State::Playing);
    }
}

#[test]
fn play_on_the_preview_video_pauses_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::Select(2)));
    let clip = player("clip.mp4");
    let _ = app.update(v(ProgramMsg::Opened(Ok(clip.clone()))));
    assert_eq!(p.state(), State::Playing, "a paused video changes nothing");
    let _ = app.update(v(ProgramMsg::Toggle));
    assert_eq!(clip.state(), State::Playing);
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn a_live_video_that_opens_late_pauses_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    assert_eq!(p.state(), State::Playing, "the video is still opening");
    let _ = app.update(Msg::LiveVideoOpened(
        "clip.mp4".into(),
        Ok(player("clip.mp4")),
    ));
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn play_on_the_music_pauses_a_playing_video() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let clip = player("clip.mp4");
    let _ = app.update(Msg::LiveVideoOpened("clip.mp4".into(), Ok(clip.clone())));
    assert_eq!(clip.state(), State::Playing);
    let _ = app.update(v(ProgramMsg::MusicToggle));
    assert_eq!(clip.state(), State::Paused);
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn space_and_the_end_of_a_blank_start_the_video_and_pause_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let clip = player("clip.mp4");
    let _ = app.update(Msg::LiveVideoOpened("clip.mp4".into(), Ok(clip.clone())));
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let _ = app.update(Msg::LiveSpace);
    assert_eq!((clip.state(), p.state()), (State::Playing, State::Paused));
    let _ = app.update(Msg::LiveBlank);
    let _ = app.update(v(ProgramMsg::MusicToggle));
    assert_eq!(p.state(), State::Playing);
    let _ = app.update(Msg::LiveBlank);
    assert_eq!((clip.state(), p.state()), (State::Playing, State::Paused));
}

#[test]
fn the_music_pause_keeps_its_position() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let _ = app.update(v(ProgramMsg::MusicSeek(1.0)));
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let _ = app.update(v(ProgramMsg::MusicToggle));
    assert_eq!(p.state(), State::Paused);
    assert!(p.position() >= Duration::from_secs(1));
}

#[test]
fn the_music_seek_bar_seeks_only_the_music_on_release() {
    let _env = lock();
    let (mut app, p) = music_app();
    // Paused, so the position holds still.
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let at = p.position();
    let _ = app.update(v(ProgramMsg::MusicScrub(1.5)));
    assert_eq!(p.position(), at, "a drag only stores the value");
    assert_eq!(app.program.scrub, None, "the video scrub is another field");
    let _ = app.update(v(ProgramMsg::MusicSeek(0.2)));
    assert_eq!(
        p.position(),
        Duration::from_millis(1500),
        "the last drag wins"
    );
}

#[test]
fn a_volume_change_reaches_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::Volume(0.3)));
    assert_eq!(p.volume(), 0.3);
}

#[test]
fn the_song_ends_stays_loaded_and_plays_again_from_zero() {
    let _env = lock();
    unsafe { std::env::set_var("FAKE_DURATION", "1") };
    let (mut app, p) = music_app();
    unsafe { std::env::remove_var("FAKE_DURATION") };
    std::thread::sleep(Duration::from_millis(1100));
    let _ = app.update(v(ProgramMsg::MusicTick));
    assert_eq!(p.state(), State::Ended);
    assert!(app.program.music.is_some());
    let _ = app.update(v(ProgramMsg::MusicToggle));
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() < Duration::from_millis(500));
}

#[test]
fn playing_music_needs_no_frame_clock() {
    let _env = lock();
    let (app, _p) = music_app();
    assert!(sda_app::state::program::music_playing(&app));
    assert!(!sda_app::state::program::preview_playing(&app));
}

#[test]
fn a_late_failed_open_leaves_the_loaded_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let id = music_id(&app);
    add(&mut app, &["bad.mp3"]);
    let bad = app.program.deck.items()[2].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(v(ProgramMsg::MusicOpened(id.unwrap(), Ok(p.clone()))));
    let _ = app.update(v(ProgramMsg::MusicOpened(bad, Err("Invalid data".into()))));
    assert_eq!(
        music_id(&app),
        id,
        "the late failure belongs to another row"
    );
    assert!(app.program.music.as_ref().unwrap().player.is_some());
}

#[test]
fn the_strip_shows_the_player_on_every_tab_only_while_a_sound_is_loaded() {
    let _env = lock();
    let (mut app, _p) = music_app();
    for tab in [
        Tab::Hymns,
        Tab::Bible,
        Tab::Program,
        Tab::Themes,
        Tab::Settings,
    ] {
        let _ = app.update(Msg::Tab(tab));
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_ok());
        assert!(ui.find("song.mp3").is_ok());
    }
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let shown = Simulator::new(app.view_operator())
        .find(selector::id(Id::new(MUSIC_ID)))
        .is_ok();
    assert!(shown, "it outlives its row");
    let _ = app.update(v(ProgramMsg::MusicClose));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_err());
}

#[test]
fn the_player_is_hidden_while_the_sound_still_opens() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.program.music.is_some());
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_err());
}

#[test]
fn the_play_button_of_the_strip_toggles_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        ui.click(selector::id(Id::new(MUSIC_TOGGLE_ID))).unwrap();
        ui.into_messages().collect()
    };
    for m in msgs {
        let _ = app.update(m);
    }
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn the_media_preview_names_a_sound_row_and_no_other_row() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let sound = || selector::id(Id::new(sda_app::view::program::SOUND_PREVIEW_ID));
    assert!(Simulator::new(app.view_operator()).find(sound()).is_ok());
    let _ = app.update(v(ProgramMsg::Select(0)));
    assert!(Simulator::new(app.view_operator()).find(sound()).is_err());
}

#[test]
fn the_strip_shows_a_hint_when_the_music_has_no_sound_device() {
    let _env = lock();
    let (app, p) = music_app();
    assert!(p.muted(), "LUMEN_NO_AUDIO opens no device");
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_MUTED_ID))).is_ok());
}

#[test]
fn the_close_button_puts_the_player_away_and_keeps_the_row() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        ui.click(selector::id(Id::new(MUSIC_CLOSE_ID))).unwrap();
        ui.into_messages().collect()
    };
    for m in msgs {
        let _ = app.update(m);
    }
    assert!(app.program.music.is_none());
    assert_eq!(
        Arc::strong_count(&p),
        1,
        "nothing else holds the player, so the sound stops"
    );
    assert_eq!(app.program.deck.len(), 3, "the file stays in the deck");
    assert_eq!(app.program.selected, Some(1));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_err());
}

#[test]
fn go_live_loads_a_closed_sound_again() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let id = music_id(&app);
    let _ = app.update(v(ProgramMsg::MusicClose));
    assert!(app.program.music.is_none(), "the close unloads the slot");
    let _ = app.update(v(ProgramMsg::Select(1)));
    assert!(app.program.music.is_none(), "a click loads nothing");
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    assert_eq!(music_id(&app), id);
}

#[test]
fn the_strip_has_no_close_button_without_a_sound() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_CLOSE_ID))).is_err());
}

#[test]
fn keep_screen_leaves_the_live_slide() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::Screen(Screen::Keep)));
    let live = hymn(&app);
    let title = live.title.clone();
    app.live.go(live);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    assert_eq!(app.live.present.title, title);
    assert!(!app.live.present.blank);
    assert!(app.program.music.is_some(), "the sound still plays");
}

#[test]
fn theme_background_shows_an_unblanked_empty_slide() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let _ = app.update(v(ProgramMsg::Screen(Screen::Theme)));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let id = app.program.deck.items()[0].id;
    assert!(!app.live.present.blank);
    assert_eq!(app.live.present.slide_count(), 1);
    assert_eq!(app.live.present.point, Some(id));
    assert!(
        matches!(&app.live.present.slides[0], SlideContent::Styled(s) if s.boxes.is_empty()),
        "the theme shows with no text"
    );
}

#[test]
fn the_screen_choice_is_saved() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::Screen(Screen::Theme)));
    let saved = sda_core::program::load_all(&app.core.paths.programs);
    assert!(matches!(
        saved[0].points[1],
        Point::File {
            screen: Screen::Theme,
            ..
        }
    ));
    let _ = app.update(v(ProgramMsg::Select(0)));
    let _ = app.update(v(ProgramMsg::Screen(Screen::Keep)));
    let saved = sda_core::program::load_all(&app.core.paths.programs);
    assert!(
        matches!(
            saved[0].points[0],
            Point::File {
                screen: Screen::Black,
                ..
            }
        ),
        "an image point has no screen choice"
    );
}

#[test]
fn switching_the_program_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::New));
    let m = app.program.music.as_ref().expect("the slot stays loaded");
    assert_eq!(m.id, None, "no row of the new program owns it");
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn clear_keeps_the_music() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.deck.is_empty());
    let m = app.program.music.as_ref().expect("the slot stays loaded");
    assert_eq!(m.id, None);
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn next_point_walks_onto_a_sound_point_and_plays_it() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.program.place, Some(app.program.deck.items()[0].id));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.program.place, Some(id));
    assert_eq!(app.program.selected, Some(1));
    assert_eq!(music_id(&app), Some(id));
    let p = player("song.mp3");
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn going_live_on_the_same_sound_point_again_starts_it_from_the_beginning() {
    let _env = lock();
    let (mut app, p) = music_app();
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let _ = app.update(v(ProgramMsg::MusicSeek(1.5)));
    assert_eq!(p.state(), State::Paused);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let m = app.program.music.as_ref().unwrap();
    assert!(
        m.player.as_ref().is_some_and(|q| Arc::ptr_eq(q, &p)),
        "the open player is kept"
    );
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() < Duration::from_millis(500));
}

#[test]
fn an_open_result_reaches_the_slot_after_its_row_is_gone() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    let p = player("song.mp3");
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    assert!(app.program.music.as_ref().unwrap().player.is_some());
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn the_screen_switch_shows_for_a_sound_point_and_not_for_an_image_point() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    let s = app.core.strings.clone();
    let _ = app.update(v(ProgramMsg::Select(1)));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*s.program_screen).is_ok());
        assert!(ui.find(&*s.screen_black).is_ok());
        ui.click(&*s.screen_theme).unwrap();
        ui.into_messages().collect()
    };
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::Screen(Screen::Theme))))
    );
    let _ = app.update(v(ProgramMsg::Select(0)));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*s.program_screen).is_err());
    assert!(ui.find(&*s.screen_keep).is_err());
}

#[test]
fn go_live_is_enabled_for_a_lone_sound_point() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let label = app.core.strings.go_live.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).unwrap();
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::GoLive)))
    );
}

#[test]
fn a_playing_sound_row_shows_the_live_mark_with_keep_screen() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3"]);
    // The LIVE tag of the row, found by its container id.
    let live = || selector::id(Id::new(sda_app::view::program::LIVE_TAG_ID));
    let _ = app.update(v(ProgramMsg::Select(1)));
    let _ = app.update(v(ProgramMsg::Screen(Screen::Keep)));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    let p = player("song.mp3");
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    assert!(Simulator::new(app.view_operator()).find(live()).is_ok());
    let _ = app.update(v(ProgramMsg::MusicToggle));
    assert!(
        Simulator::new(app.view_operator()).find(live()).is_err(),
        "a paused sound under the kept screen is not live"
    );
}

/// Rows a.jpg, song.mp3, clip.mp4 and a playing sound that no row owns.
/// The caller holds `ENV`.
fn loose_app() -> (App, Arc<Player>) {
    let mut app = app();
    add(&mut app, &["a.jpg", "song.mp3", "clip.mp4"]);
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    let (p, id) = (player("track.mp3"), opened(&app));
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    (app, p)
}

fn opened(app: &App) -> u64 {
    app.program.music.as_ref().unwrap().opened
}

#[test]
fn a_sound_with_no_row_loads_and_plays_once_it_opens() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    let m = app.program.music.as_ref().expect("the slot is loaded");
    assert_eq!((m.id, m.path.as_path()), (None, Path::new("track.mp3")));
    assert!(m.player.is_none(), "it still opens");
    assert!(
        app.program.deck.index_of(m.opened).is_none(),
        "its id is no row's id"
    );
    let (p, id) = (player("track.mp3"), opened(&app));
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    assert_eq!(p.state(), State::Playing);
}

#[test]
fn the_strip_shows_the_name_of_a_sound_with_no_row() {
    let _env = lock();
    let (mut app, _p) = loose_app();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("Hymn 12").is_ok());
        assert!(ui.find("track.mp3").is_err());
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let id = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(player("song.mp3")))));
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(selector::id(Id::new(MUSIC_ID))).is_ok());
    assert!(ui.find("song.mp3").is_ok(), "a sound point shows its file");
    assert!(ui.find("Hymn 12").is_err());
}

#[test]
fn the_same_sound_again_restarts_it_with_no_second_open() {
    let _env = lock();
    let (mut app, p) = loose_app();
    let first = opened(&app);
    let _ = app.update(v(ProgramMsg::MusicToggle));
    let _ = app.update(v(ProgramMsg::MusicSeek(1.5)));
    assert_eq!(p.position(), Duration::from_millis(1500));
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(m.opened, first, "no new open");
    assert!(m.player.as_ref().is_some_and(|q| Arc::ptr_eq(q, &p)));
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() < Duration::from_millis(500));
}

#[test]
fn another_sound_with_no_row_swaps_the_slot_and_drops_the_late_open() {
    let _env = lock();
    let mut app = app();
    let _ = play_sound(&mut app, "One".into(), "one.mp3".into());
    let first = opened(&app);
    let _ = play_sound(&mut app, "Two".into(), "two.mp3".into());
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(m.path, PathBuf::from("two.mp3"));
    assert_ne!(m.opened, first);
    let _ = app.update(v(ProgramMsg::MusicOpened(first, Ok(player("one.mp3")))));
    assert!(app.program.music.as_ref().unwrap().player.is_none());
}

#[test]
fn a_sound_with_no_row_and_a_sound_point_replace_each_other() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    let m = app.program.music.as_ref().unwrap();
    assert_eq!((m.id, m.path.as_path()), (None, Path::new("track.mp3")));
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(m.id, Some(app.program.deck.items()[1].id));
    assert_eq!(m.path, PathBuf::from("song.mp3"));
}

#[test]
fn row_edits_keep_a_sound_with_no_row() {
    let _env = lock();
    for m in [
        vec![ProgramMsg::Remove(1)],
        vec![ProgramMsg::Clear, ProgramMsg::Clear],
        vec![ProgramMsg::New],
    ] {
        let (mut app, p) = loose_app();
        let id = opened(&app);
        for msg in m {
            let _ = app.update(v(msg));
        }
        assert_eq!(opened(&app), id);
        assert_eq!(p.state(), State::Playing);
    }
}

#[test]
fn a_playing_preview_video_pauses_a_sound_with_no_row() {
    let _env = lock();
    let (mut app, p) = loose_app();
    let _ = app.update(v(ProgramMsg::Select(2)));
    let clip = player("clip.mp4");
    let _ = app.update(v(ProgramMsg::Opened(Ok(clip.clone()))));
    let _ = app.update(v(ProgramMsg::Toggle));
    assert_eq!((clip.state(), p.state()), (State::Playing, State::Paused));
}

#[test]
fn a_playing_live_video_pauses_a_sound_with_no_row() {
    let _env = lock();
    let (mut app, p) = loose_app();
    let _ = app.update(v(ProgramMsg::GoLiveAt(2)));
    assert_eq!(p.state(), State::Playing);
    let _ = app.update(Msg::LiveVideoOpened(
        "clip.mp4".into(),
        Ok(player("clip.mp4")),
    ));
    assert_eq!(p.state(), State::Paused);
}

#[test]
fn a_sound_with_no_row_never_changes_what_is_live() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["a.jpg"]);
    app.live.go(hymn(&app));
    let _ = app.update(Msg::LiveNext);
    let (live, place, selected) = (
        app.live.present.clone(),
        app.program.place,
        app.program.selected,
    );
    assert_eq!(live.index, 1);
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    let id = opened(&app);
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Ok(player("track.mp3")))));
    assert_eq!(app.live.present, live);
    assert_eq!((app.program.place, app.program.selected), (place, selected));
    assert!(app.program.done.is_empty());
}

#[test]
fn a_failed_open_of_a_sound_with_no_row_keeps_its_error_off_the_rows() {
    let _env = lock();
    let mut app = app();
    add(&mut app, &["song.mp3"]);
    let _ = play_sound(&mut app, "Hymn 12".into(), "bad.mp3".into());
    let id = opened(&app);
    let _ = app.update(v(ProgramMsg::MusicOpened(id, Err("Invalid data".into()))));
    assert!(app.program.music.is_none());
    assert_eq!(
        app.program.music_error,
        Some((PathBuf::from("bad.mp3"), "Invalid data".to_string()))
    );
    assert!(app.program.deck.items().iter().all(|i| i.error.is_none()));
    let _ = play_sound(&mut app, "Hymn 12".into(), "track.mp3".into());
    assert_eq!(app.program.music_error, None);
}

#[test]
fn a_sound_point_whose_row_is_gone_is_not_the_same_sound() {
    let _env = lock();
    let (mut app, _p) = music_app();
    let _ = app.update(v(ProgramMsg::Remove(1)));
    let (first, path) = (
        opened(&app),
        app.program.music.as_ref().unwrap().path.clone(),
    );
    let _ = play_sound(&mut app, "Hymn 12".into(), path);
    let m = app.program.music.as_ref().unwrap();
    assert_ne!(m.opened, first, "it opens again under its own name");
    assert_eq!(m.name.as_deref(), Some("Hymn 12"));
}
