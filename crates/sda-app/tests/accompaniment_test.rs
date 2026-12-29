//! Play accompaniment: the recording of a hymn on disk plays in the music
//! slot from the Hymns tab and from a hymn point.
#![cfg(unix)]

use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::msg::{HymnalsMsg, PresentMsg, ProgramMsg};
use sda_app::view::present::note_id;
use sda_app::{App, Msg, Tab};
use sda_core::accompaniment;
use sda_core::library::Library;
use sda_core::model::Hymn;
use sda_core::program::Point;
use sda_media::{Player, State};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

static ENV: Mutex<()> = Mutex::new(());

fn lock() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

/// A paused player on the fake ffmpeg. The caller holds `ENV`.
fn player(name: &str) -> Arc<Player> {
    let fake = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
    ));
    // SAFETY: every test that opens a player holds `ENV`.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    unsafe { std::env::set_var("FAKE_FRAMES", "60") };
    let p = Arc::new(Player::open(&fake, Path::new(name), (320, 180)).unwrap());
    unsafe { std::env::remove_var("FAKE_FRAMES") };
    p
}

fn drain(app: &mut App, msgs: Vec<Msg>) {
    for m in msgs {
        let _ = app.update(m);
    }
}

/// The fixture hymns as the hymnal `ro_ic`. Its index lists 150 on disk
/// and 001 and 664b not on disk. 356 has none.
fn app() -> App {
    let mut app = App::for_test();
    let root = app.core.paths.accompaniments_dir.clone();
    let hymnals = app.core.paths.hymnals_dir.join("ro_ic");
    app.core.cfg.libraries.push(Library {
        name: "test".into(),
        path: hymnals.to_string_lossy().into_owned(),
        enabled: true,
        code: Some("ro_ic".into()),
        ..Library::default()
    });
    fs::create_dir_all(accompaniment::dir(&root, "ro_ic")).unwrap();
    fs::write(
        accompaniment::index_path(&root, "ro_ic"),
        r#"{"code":"ro_ic","files":[{"name":"001","bytes":3},{"name":"150","bytes":3},{"name":"664b","bytes":4}]}"#,
    )
    .unwrap();
    fs::write(accompaniment::file_path(&root, "ro_ic", "150"), b"mp3").unwrap();
    let set = accompaniment::load(&root, "ro_ic").unwrap();
    let _ = app.update(Msg::Hymnals(HymnalsMsg::Accompaniments(vec![set])));
    app
}

fn file_150(app: &App) -> PathBuf {
    accompaniment::file_path(&app.core.paths.accompaniments_dir, "ro_ic", "150")
}

fn fixture(app: &App, number: &str) -> Hymn {
    let s = app.core.searcher.as_ref().unwrap();
    (0..s.len())
        .filter_map(|i| s.entry(i))
        .find(|h| h.number.as_deref() == Some(number))
        .unwrap()
        .clone()
}

/// The result row of the hymn with this number in the full list.
fn pos(app: &App, number: &str) -> usize {
    let s = app.core.searcher.as_ref().unwrap();
    app.present
        .hits
        .iter()
        .position(|&i| s.entry(i).unwrap().number.as_deref() == Some(number))
        .unwrap()
}

fn select(app: &mut App, number: &str) {
    let _ = app.update(Msg::Search(String::new()));
    let at = pos(app, number);
    let _ = app.update(Msg::Select(at));
}

fn click_play(app: &App) -> Vec<Msg> {
    let mut ui = Simulator::new(app.view_operator());
    ui.click(app.core.strings.play_accompaniment.as_str())
        .unwrap();
    ui.into_messages().collect()
}

fn play(app: &mut App) {
    let _ = app.update(Msg::Present(PresentMsg::PlayAccompaniment));
}

fn open(app: &mut App) -> Arc<Player> {
    let p = player("150.mp3");
    let id = app.program.music.as_ref().unwrap().opened;
    let _ = app.update(Msg::Program(ProgramMsg::MusicOpened(id, Ok(p.clone()))));
    p
}

#[test]
fn the_button_loads_the_file_under_the_number_and_the_title() {
    let mut app = app();
    select(&mut app, "150");
    let msgs = click_play(&app);
    drain(&mut app, msgs);
    let m = app.program.music.as_ref().expect("the slot is loaded");
    assert_eq!(m.path, file_150(&app));
    let title = fixture(&app, "150").title;
    assert_eq!(m.name.as_deref(), Some(format!("150 {title}").as_str()));
    assert_eq!(m.id, None, "no row owns it");
}

#[test]
fn another_live_hymn_stays_as_it_is() {
    let mut app = app();
    select(&mut app, "356");
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::LiveNext);
    let live = app.live.present.clone();
    assert_eq!(live.index, 1);
    select(&mut app, "150");
    let (selected, slide) = (app.present.selected, app.present.preview_slide);
    play(&mut app);
    assert!(app.program.music.is_some());
    assert_eq!(app.live.present, live);
    assert_eq!(
        (app.present.selected, app.present.preview_slide),
        (selected, slide)
    );
}

#[test]
fn go_live_starts_no_accompaniment() {
    let mut app = app();
    select(&mut app, "150");
    let _ = app.update(Msg::GoLive);
    assert!(app.live.present.is_loaded());
    assert!(app.program.music.is_none());
}

#[test]
fn a_second_press_restarts_with_no_second_open() {
    let _env = lock();
    let mut app = app();
    select(&mut app, "150");
    play(&mut app);
    let p = open(&mut app);
    let first = app.program.music.as_ref().unwrap().opened;
    let _ = app.update(Msg::Program(ProgramMsg::MusicToggle));
    let _ = app.update(Msg::Program(ProgramMsg::MusicSeek(1.5)));
    assert_eq!(p.position(), Duration::from_millis(1500));
    play(&mut app);
    let m = app.program.music.as_ref().unwrap();
    assert_eq!(m.opened, first);
    assert!(m.player.as_ref().is_some_and(|q| Arc::ptr_eq(q, &p)));
    assert_eq!(p.state(), State::Playing);
    assert!(p.position() < Duration::from_millis(500));
}

#[test]
fn it_replaces_a_loaded_sound_point() {
    let mut app = app();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![
        "song.mp3".into(),
    ])));
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    assert!(app.program.music.as_ref().unwrap().id.is_some());
    let _ = app.update(Msg::Tab(Tab::Hymns));
    select(&mut app, "150");
    play(&mut app);
    let m = app.program.music.as_ref().unwrap();
    assert_eq!((m.id, &m.path), (None, &file_150(&app)));
}

#[test]
fn the_button_is_off_for_a_hymn_with_none_and_for_a_user_folder() {
    let mut app = app();
    select(&mut app, "356");
    assert!(click_play(&app).is_empty(), "356 sends nothing");
    play(&mut app);
    assert!(app.program.music.is_none());
    assert!(app.hymnals.fetch.is_none());
    // The same name as a user folder, with the set still loaded.
    app.core.cfg.libraries[0].code = None;
    for number in ["150", "1"] {
        select(&mut app, number);
        assert!(click_play(&app).is_empty(), "{number}");
        play(&mut app);
        assert!(app.program.music.is_none());
        assert!(app.hymnals.fetch.is_none());
    }
}

#[test]
fn a_selected_hymn_point_plays_it_and_a_file_point_has_no_button() {
    let mut app = app();
    let h = fixture(&app, "150");
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec!["a.jpg".into()])));
    let label = app.core.strings.play_accompaniment.clone();
    assert!(
        Simulator::new(app.view_operator())
            .find(label.as_str())
            .is_err()
    );
    let _ = app.update(Msg::Program(ProgramMsg::AddPoint(Point::Hymn {
        path: h.path.clone(),
        number: h.number.clone(),
        title: h.title.clone(),
        library: h.library.clone(),
    })));
    assert_eq!(app.program.selected, Some(1));
    let live = app.live.present.clone();
    let msgs = click_play(&app);
    drain(&mut app, msgs);
    assert_eq!(app.program.music.as_ref().unwrap().path, file_150(&app));
    assert_eq!(app.live.present, live);
    assert_eq!(app.program.selected, Some(1));
}

#[test]
fn the_search_row_shows_the_note_for_a_hymn_in_the_index() {
    let mut app = app();
    let _ = app.update(Msg::Search(String::new()));
    let mut ui = Simulator::new(app.view_operator());
    for (n, shown) in [("150", true), ("1", true), ("356", false)] {
        let found = ui
            .find(selector::id(Id::from(note_id(pos(&app, n)))))
            .is_ok();
        assert_eq!(found, shown, "{n}");
    }
}

#[test]
fn removing_the_hymnal_deletes_its_accompaniments() {
    let mut app = app();
    let dir = accompaniment::dir(&app.core.paths.accompaniments_dir, "ro_ic");
    assert!(dir.is_dir());
    let _ = app.update(Msg::Hymnals(HymnalsMsg::Remove("ro_ic".into())));
    assert!(!dir.exists());
    assert!(app.core.accompaniments.is_empty());
}

#[test]
fn a_new_list_of_sets_replaces_the_old_one() {
    let mut app = app();
    assert!(app.core.accompaniments.contains_key("ro_ic"));
    let gone = accompaniment::Set {
        index: accompaniment::Index {
            code: "en_x".into(),
            files: Vec::new(),
        },
        ..Default::default()
    };
    let _ = app.update(Msg::Hymnals(HymnalsMsg::Accompaniments(vec![gone])));
    assert!(
        app.core.accompaniments.is_empty(),
        "ro_ic is replaced and en_x is no library"
    );
}

#[test]
fn every_action_button_shows_at_the_smallest_window_in_every_language() {
    use sda_core::i18n::{Language, Strings};
    let size = iced::Size::new(960.0, 640.0);
    for lang in [Language::En, Language::It, Language::Ro] {
        let mut app = app();
        select(&mut app, "150");
        app.core.strings = Strings::for_language(lang);
        let s = app.core.strings.clone();
        all_shown(&app, size, &s.play_accompaniment, lang);
        // The longest labels: the progress and the failure.
        select(&mut app, "664b");
        play(&mut app);
        let seq = fetch_seq(&app);
        let _ = app.update(fetched_progress(seq, 3));
        let label = s.accompaniment_progress_fmt.replace("{}", "75");
        all_shown(&app, size, &label, lang);
        let _ = app.update(fetched(seq, "664b", Err("boom".into())));
        all_shown(&app, size, &s.accompaniment_failed, lang);
    }
}

fn all_shown(app: &App, size: iced::Size, play: &str, lang: sda_core::i18n::Language) {
    let s = &app.core.strings;
    for label in [s.go_live.as_str(), &s.program_add_to, &s.edit, play] {
        let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
        ui.click(label).unwrap();
        assert!(
            ui.into_messages().next().is_some(),
            "{lang:?} {label} is cut"
        );
    }
}

fn fetch_seq(app: &App) -> u64 {
    app.hymnals.fetch.as_ref().expect("a fetch runs").seq
}

fn fetched_progress(seq: u64, bytes: u64) -> Msg {
    Msg::Hymnals(HymnalsMsg::AccompanimentProgress(seq, bytes))
}

fn fetched(seq: u64, name: &str, r: Result<(), String>) -> Msg {
    Msg::Hymnals(HymnalsMsg::AccompanimentFetched(
        seq,
        "ro_ic".into(),
        name.into(),
        r,
    ))
}

fn file(app: &App, name: &str) -> PathBuf {
    accompaniment::file_path(&app.core.paths.accompaniments_dir, "ro_ic", name)
}

fn on_disk(app: &App, name: &str) -> bool {
    app.core.accompaniments["ro_ic"].on_disk.contains(name)
}

fn shows(app: &App, label: &str) -> bool {
    Simulator::new(app.view_operator()).find(label).is_ok()
}

#[test]
fn a_press_on_a_hymn_not_on_disk_starts_a_fetch_and_plays_nothing() {
    let mut app = app();
    select(&mut app, "1");
    let msgs = click_play(&app);
    assert!(!msgs.is_empty(), "the button is on");
    drain(&mut app, msgs);
    let f = app.hymnals.fetch.as_ref().expect("a fetch runs");
    assert_eq!(
        (f.code.as_str(), f.name.as_str(), f.total),
        ("ro_ic", "001", 3)
    );
    assert!(app.program.music.is_none());
}

#[test]
fn the_fetch_result_puts_the_file_on_disk_and_loads_the_music() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let seq = fetch_seq(&app);
    let _ = app.update(fetched(seq, "001", Ok(())));
    assert!(on_disk(&app, "001"));
    assert!(app.hymnals.fetch.is_none());
    let m = app.program.music.as_ref().expect("the slot is loaded");
    assert_eq!(m.path, file(&app, "001"));
    let title = fixture(&app, "1").title;
    assert_eq!(m.name.as_deref(), Some(format!("1 {title}").as_str()));
}

#[test]
fn the_label_shows_the_percent() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let _ = app.update(fetched_progress(fetch_seq(&app), 1));
    assert!(shows(&app, "Downloading 33%"));
    assert!(!shows(&app, "Play accompaniment"));
    let _ = app.update(fetched_progress(fetch_seq(&app) + 1, 2));
    assert!(shows(&app, "Downloading 33%"), "another fetch is ignored");
}

#[test]
fn a_second_press_cancels_the_fetch_and_its_late_result_plays_nothing() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let seq = fetch_seq(&app);
    let stop = app.hymnals.fetch.as_ref().unwrap().stop.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click("Downloading 0%").unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, msgs);
    assert!(stop.load(std::sync::atomic::Ordering::SeqCst));
    assert!(app.hymnals.fetch.is_none());
    assert!(shows(&app, "Play accompaniment"));
    let _ = app.update(fetched(seq, "001", Ok(())));
    assert!(app.program.music.is_none());
    assert!(on_disk(&app, "001"), "the file landed anyway");
}

#[test]
fn a_press_on_another_hymn_wins_over_a_running_fetch() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let (first, stop) = (
        fetch_seq(&app),
        app.hymnals.fetch.as_ref().unwrap().stop.clone(),
    );
    select(&mut app, "664b");
    play(&mut app);
    let second = fetch_seq(&app);
    assert!(stop.load(std::sync::atomic::Ordering::SeqCst));
    let _ = app.update(fetched(first, "001", Ok(())));
    assert!(app.program.music.is_none());
    let _ = app.update(fetched(second, "664b", Ok(())));
    assert_eq!(app.program.music.as_ref().unwrap().path, file(&app, "664b"));
}

#[test]
fn a_failed_fetch_shows_and_the_next_press_tries_again() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let _ = app.update(fetched(fetch_seq(&app), "001", Err("HTTP 404".into())));
    assert!(app.hymnals.fetch.is_none());
    let failed = app.core.strings.accompaniment_failed.clone();
    assert!(shows(&app, &failed));
    let mut ui = Simulator::new(app.view_operator());
    ui.click(failed.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(!msgs.is_empty(), "the button stays on");
    drain(&mut app, msgs);
    assert!(app.hymnals.fetch.is_some());
    assert!(app.hymnals.fetch_failed.is_none());
    assert!(!shows(&app, &failed));
}

#[test]
fn a_late_failure_of_an_old_fetch_is_dropped() {
    let mut app = app();
    select(&mut app, "1");
    play(&mut app);
    let first = fetch_seq(&app);
    select(&mut app, "664b");
    play(&mut app);
    let _ = app.update(fetched(first, "001", Err("stopped".into())));
    assert!(app.hymnals.fetch_failed.is_none());
    assert!(app.hymnals.fetch.is_some());
}

#[test]
fn a_failed_open_shows_on_its_hymn_and_not_on_another() {
    let mut app = app();
    select(&mut app, "150");
    play(&mut app);
    let id = app.program.music.as_ref().unwrap().opened;
    let _ = app.update(Msg::Program(ProgramMsg::MusicOpened(
        id,
        Err("Invalid data".into()),
    )));
    let failed = app.core.strings.accompaniment_failed.clone();
    assert!(shows(&app, &failed));
    select(&mut app, "664b");
    assert!(!shows(&app, &failed));
    assert!(shows(&app, "Play accompaniment"));
}

#[test]
fn a_file_of_another_size_downloads_again() {
    let mut app = app();
    let root = app.core.paths.accompaniments_dir.clone();
    fs::write(file(&app, "150"), b"stale").unwrap();
    let set = accompaniment::load(&root, "ro_ic").unwrap();
    let _ = app.update(Msg::Hymnals(HymnalsMsg::Accompaniments(vec![set])));
    select(&mut app, "150");
    play(&mut app);
    assert!(app.program.music.is_none());
    assert_eq!(app.hymnals.fetch.as_ref().unwrap().name, "150");
}

#[test]
fn a_hymn_point_downloads_and_plays_the_same_way() {
    let mut app = app();
    let h = fixture(&app, "1");
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::Program(ProgramMsg::AddPoint(Point::Hymn {
        path: h.path.clone(),
        number: h.number.clone(),
        title: h.title.clone(),
        library: h.library.clone(),
    })));
    let msgs = click_play(&app);
    drain(&mut app, msgs);
    let seq = fetch_seq(&app);
    let _ = app.update(fetched_progress(seq, 3));
    assert!(shows(&app, "Downloading 100%"));
    let _ = app.update(fetched(seq, "001", Ok(())));
    assert_eq!(app.program.music.as_ref().unwrap().path, file(&app, "001"));
}
