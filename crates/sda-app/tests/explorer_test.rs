use iced::{Settings, Size};
use iced_test::{Simulator, selector};
use sda_app::msg::explorer::Picture;
use sda_app::msg::{ExplorerMsg, ProgramMsg, SettingsMsg};
use sda_app::state::explorer::{self, Body, Tile};
use sda_app::state::program;
use sda_app::workers;
use sda_app::{App, Msg, Tab};
use sda_core::asis::Converter;
use sda_core::media;
use std::path::{Path, PathBuf};
use std::sync::Arc;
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

/// Feed the result of the first opening as its worker gives it.
fn started(app: &mut App) {
    let seq = app.explorer.seq;
    let saved = app.core.cfg.media_dir.clone().map(PathBuf::from);
    let _ = app.update(e(ExplorerMsg::Started(
        seq,
        workers::start_folder(saved, &app.core.paths.inbox),
    )));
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
fn a_file_that_vanished_right_after_its_add_is_noticed_on_a_quick_second_click() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    std::fs::remove_file(d.path().join("a.jpg")).unwrap();
    let seq = app.explorer.seq;
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    assert_eq!(app.program.deck.len(), 1);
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
    started(&mut app);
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

fn ui(app: &App) -> Simulator<'_, Msg> {
    Simulator::with_size(
        Settings::default(),
        Size::new(1280.0, 800.0),
        app.view_operator(),
    )
}

#[test]
fn the_explorer_lists_folders_and_media_files_only() {
    let d = church();
    let app = at(d.path());
    let mut ui = ui(&app);
    assert!(ui.find("Videos").is_ok());
    assert!(ui.find("a.jpg").is_ok());
    assert!(ui.find("notes.txt").is_err());
    assert!(
        ui.find(app.core.strings.media_hidden_one.as_str()).is_err(),
        "media files exist so no hidden line"
    );
}

#[test]
fn a_click_on_a_folder_opens_it_and_a_click_on_a_file_adds_it() {
    let d = church();
    let app = at(d.path());
    let mut sim = ui(&app);
    sim.click("Videos").unwrap();
    sim.click("a.jpg").unwrap();
    let msgs: Vec<Msg> = sim.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Explorer(ExplorerMsg::Open(p)) if p.ends_with("Videos")))
    );
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Explorer(ExplorerMsg::Add(p)) if p.ends_with("a.jpg")))
    );
}

#[test]
fn an_empty_folder_says_so_and_names_hidden_files() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("notes.txt"), b"x").unwrap();
    let app = at(d.path());
    let s = app.core.strings.clone();
    let mut ui = ui(&app);
    assert!(ui.find(s.media_empty.as_str()).is_ok());
    assert!(ui.find(s.media_hidden_one.as_str()).is_ok());
}

#[test]
fn an_unreadable_folder_and_an_opening_folder_each_say_so() {
    let d = church();
    let app = at(&d.path().join("gone"));
    assert!(
        ui(&app)
            .find(app.core.strings.media_unreadable.as_str())
            .is_ok()
    );
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    let mut ui = ui(&app);
    assert!(ui.find(app.core.strings.videos_opening.as_str()).is_ok());
    assert!(
        ui.find("a.jpg").is_err(),
        "the old folder is not shown under the new path"
    );
}

#[test]
fn a_folder_with_many_files_draws_200_tiles_and_tells_the_total() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..230 {
        std::fs::write(d.path().join(format!("p{i:03}.jpg")), b"x").unwrap();
    }
    let app = at(d.path());
    let mut ui = ui(&app);
    assert!(ui.find("p199.jpg").is_ok());
    assert!(ui.find("p200.jpg").is_err());
    let line = app
        .core
        .strings
        .media_more_fmt
        .replacen("{}", "200", 1)
        .replacen("{}", "230", 1);
    assert!(ui.find(line.as_str()).is_ok());
}

#[test]
fn the_gone_notice_names_the_folder_shown() {
    let d = church();
    let mut app = App::for_test();
    app.core.cfg.media_dir = Some(d.path().join("sabbath").to_string_lossy().into_owned());
    let _ = app.update(Msg::Tab(Tab::Program));
    started(&mut app);
    let name = d.path().file_name().unwrap().to_string_lossy().into_owned();
    let line = app.core.strings.media_gone_fmt.replace("{}", &name);
    assert!(ui(&app).find(line.as_str()).is_ok());
}

#[test]
fn up_is_off_at_the_root() {
    let d = church();
    let root = d.path().ancestors().last().unwrap().to_path_buf();
    let app = at(&root);
    let mut sim = ui(&app);
    assert!(sim.find(selector::id("explorer-up")).is_ok(), "Up is drawn");
    let _ = sim.click(selector::id("explorer-up"));
    assert!(
        sim.into_messages()
            .all(|m| !matches!(m, Msg::Explorer(ExplorerMsg::Up)))
    );
}

#[test]
fn a_file_in_the_program_carries_the_badge_and_another_does_not() {
    let d = church();
    let mut app = at(d.path());
    let _ = app.update(e(ExplorerMsg::Add(d.path().join("a.jpg"))));
    let mut ui = ui(&app);
    assert!(
        ui.find(selector::id("explorer-in-program-a.jpg")).is_ok(),
        "the added file is marked"
    );
    assert!(
        ui.find(selector::id("explorer-in-program-b.jpg")).is_err(),
        "a file not in the program has no mark"
    );
}

#[test]
fn the_narrow_window_still_shows_the_explorer_and_its_tiles() {
    let d = church();
    let app = at(d.path());
    let mut ui = Simulator::with_size(
        Settings::default(),
        Size::new(960.0, 640.0),
        app.view_operator(),
    );
    assert!(ui.find(selector::id("program-explorer")).is_ok());
    assert!(ui.find("a.jpg").is_ok());
}

#[test]
fn a_ppt_tile_warns_only_when_no_converter_was_found() {
    let d = church();
    std::fs::write(d.path().join("deck.ppt"), b"x").unwrap();
    let mut app = at(d.path());
    let badge = "explorer-needs-converter-deck.ppt";
    app.core.converter_checked = false;
    assert!(
        ui(&app).find(selector::id(badge)).is_err(),
        "no warning before the first check ends"
    );
    app.core.converter_checked = true;
    assert!(ui(&app).find(selector::id(badge)).is_ok());
    app.core.converter = Some(sda_core::asis::Converter::LibreOffice("soffice".into()));
    assert!(ui(&app).find(selector::id(badge)).is_err());
}

#[test]
fn the_first_opening_shows_the_lumen_folder_and_makes_it() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    started(&mut app);
    assert_eq!(app.explorer.dir, app.core.paths.inbox);
    assert!(app.core.paths.inbox.is_dir());
    assert!(app.explorer.gone.is_none());
    assert_eq!(app.core.cfg.media_dir, None);
}

#[test]
fn a_saved_folder_still_wins_over_the_lumen_folder() {
    let d = church();
    let s = workers::start_folder(Some(d.path().to_path_buf()), &d.path().join("Lumen"));
    assert_eq!(s.dir, d.path());
    assert!(!d.path().join("Lumen").exists());
}

#[test]
fn a_folder_with_only_sub_folders_shows_them_and_no_message() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir(d.path().join("Easter")).unwrap();
    std::fs::create_dir(d.path().join("Sabbath")).unwrap();
    std::fs::write(d.path().join("notes.txt"), b"x").unwrap();
    let app = at(d.path());
    let s = app.core.strings.clone();
    let mut ui = ui(&app);
    assert!(ui.find("Easter").is_ok());
    assert!(ui.find("Sabbath").is_ok());
    assert!(ui.find(s.media_empty.as_str()).is_err());
    assert!(ui.find(s.media_hidden_one.as_str()).is_err());
}

fn picture(w: u32, h: u32) -> Picture {
    Picture::Image(Arc::new(image::RgbaImage::new(w, h)))
}

#[test]
fn pictures_load_one_at_a_time_and_only_for_the_first_200_files() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..230 {
        std::fs::write(d.path().join(format!("p{i:03}.jpg")), b"x").unwrap();
    }
    let mut app = at(d.path());
    assert_eq!(explorer::loads(&app), (true, 199));
    let first = d.path().join("p000.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(first.clone(), Ok(picture(16, 9)))));
    assert!(matches!(app.explorer.pictures[&first], Tile::Image(_)));
    assert_eq!(explorer::loads(&app), (true, 198));
}

#[test]
fn a_failed_picture_keeps_the_tile_and_goes_on() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Err("bad".into()))));
    assert!(matches!(app.explorer.pictures[&a], Tile::Failed));
    assert_eq!(explorer::loads(&app), (true, 0));
    let _ = app.update(e(ExplorerMsg::Add(a)));
    assert_eq!(app.program.deck.len(), 1, "a click still adds");
}

#[test]
fn a_picture_that_does_not_decode_fails_its_tile_and_the_next_one_loads() {
    let d = tempfile::tempdir().unwrap();
    let bad = d.path().join("a.jpg");
    let good = d.path().join("b.png");
    std::fs::write(&bad, b"not a picture").unwrap();
    image::RgbaImage::new(1000, 1000).save(&good).unwrap();
    let mut app = at(d.path());
    let cache = d.path().join("cache");
    let r = workers::tile_picture(&bad, None, &cache);
    assert!(r.is_err());
    let _ = app.update(e(ExplorerMsg::Pictured(bad.clone(), r)));
    assert!(matches!(app.explorer.pictures[&bad], Tile::Failed));
    assert_eq!(explorer::loads(&app), (true, 0), "b.png loads now");
    let r = workers::tile_picture(&good, None, &cache);
    assert!(
        matches!(&r, Ok(Picture::Image(i)) if i.width() <= explorer::TILE_PX.0 && i.height() <= explorer::TILE_PX.1)
    );
    let _ = app.update(e(ExplorerMsg::Pictured(good.clone(), r)));
    assert!(matches!(app.explorer.pictures[&good], Tile::Image(_)));
    assert_eq!(explorer::loads(&app), (false, 0));
}

#[test]
fn refresh_keeps_the_pictures_of_listed_files_and_does_not_load_them_again() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let b = d.path().join("b.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Ok(picture(16, 9)))));
    let _ = app.update(e(ExplorerMsg::Pictured(b.clone(), Ok(picture(16, 9)))));
    std::fs::remove_file(&b).unwrap();
    let _ = app.update(e(ExplorerMsg::Refresh));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert!(matches!(app.explorer.pictures[&a], Tile::Image(_)));
    assert!(!app.explorer.pictures.contains_key(&b), "b is gone");
    assert_eq!(explorer::loads(&app), (false, 0));
}

#[test]
fn a_new_folder_forgets_the_pictures_and_drops_late_ones() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let _ = app.update(e(ExplorerMsg::Open(d.path().join("Videos"))));
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Ok(picture(16, 9)))));
    assert!(!app.explorer.pictures.contains_key(&a));
}

#[test]
fn a_sound_file_gets_no_picture_load() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("song.mp3"), b"x").unwrap();
    let app = at(d.path());
    assert_eq!(explorer::loads(&app), (false, 0));
}

fn detected(app: &mut App, found: bool) {
    let conv = found.then(|| Converter::LibreOffice("/nonexistent/soffice".into()));
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(conv)));
}

fn pptx() -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/001.pptx"
    ))
}

#[test]
fn no_converter_starts_for_a_tile_while_a_deck_render_runs_or_a_live_video_plays() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let mut app = App::for_test();
    detected(&mut app, true);
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![pptx()])));
    let id = app.program.deck.items()[0].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let _ = app.update(Msg::Program(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert!(program::renders(&app).0, "the deck render holds the gate");
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert_eq!(
        explorer::loads(&app),
        (false, 1),
        "the tile waits for the gate"
    );
    assert!(!explorer::converts(&app));
    let _ = app.update(Msg::Program(ProgramMsg::PptxRendered(id, Err("x".into()))));
    assert_eq!(
        explorer::loads(&app),
        (true, 0),
        "the tile takes the gate once the deck is done"
    );
    assert!(explorer::converts(&app));
    assert_eq!(program::renders(&app), (false, 0));
}

#[test]
fn a_deck_render_waits_while_a_tile_converts() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let mut app = App::for_test();
    detected(&mut app, true);
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert!(explorer::converts(&app), "the tile holds the gate");
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![pptx()])));
    let id = app.program.deck.items()[0].id;
    let slides = sda_core::pptx::extract(&pptx()).unwrap().slides;
    let _ = app.update(Msg::Program(ProgramMsg::PptxParsed(id, Ok(slides))));
    assert_eq!(program::renders(&app), (false, 1), "the deck waits");
    let old = d.path().join("old.ppt");
    let _ = app.update(e(ExplorerMsg::Pictured(old, Err("x".into()))));
    assert!(!explorer::converts(&app));
    assert_eq!(program::renders(&app), (true, 0), "the deck goes first");
}

#[cfg(unix)]
#[test]
fn a_slide_tile_waits_while_a_live_video_plays() {
    use sda_core::present::{Presentation, Source};
    use sda_core::resolve::SlideContent;
    let fake = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
    ));
    // SAFETY: no other test of this binary reads these variables.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    unsafe { std::env::set_var("FAKE_FRAMES", "60") };
    let p = Arc::new(sda_media::Player::open(&fake, Path::new("clip.mp4"), (320, 180)).unwrap());
    unsafe { std::env::remove_var("FAKE_FRAMES") };
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let mut app = App::for_test();
    detected(&mut app, true);
    let mut deck = Presentation::default();
    let slides = vec![
        SlideContent::Video(PathBuf::from("clip.mp4")),
        SlideContent::Image(PathBuf::from("a.png")),
    ];
    deck.load("deck".into(), None, slides, Source::Program);
    app.live.go_deck(deck, Some(p));
    assert!(app.live.video_playing());
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert_eq!(
        explorer::loads(&app),
        (false, 1),
        "the tile waits for the video"
    );
    let _ = app.update(Msg::LiveNext);
    assert!(!app.live.video_playing());
    assert_eq!(
        explorer::loads(&app),
        (true, 0),
        "the tile goes once the video stops"
    );
    assert!(explorer::converts(&app));
}

#[test]
fn a_replaced_file_loads_its_picture_again_after_refresh() {
    let d = church();
    let mut app = at(d.path());
    let a = d.path().join("a.jpg");
    let _ = app.update(e(ExplorerMsg::Pictured(a.clone(), Ok(picture(16, 9)))));
    assert!(matches!(app.explorer.pictures[&a], Tile::Image(_)));
    std::fs::write(&a, b"another picture").unwrap();
    let later = std::time::SystemTime::now() + Duration::from_secs(120);
    std::fs::File::options()
        .write(true)
        .open(&a)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let _ = app.update(e(ExplorerMsg::Refresh));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert!(
        !app.explorer.pictures.contains_key(&a),
        "the old picture is gone"
    );
    assert_eq!(explorer::loads(&app), (true, 1), "a waits behind b");
}

#[test]
fn with_no_converter_found_no_slide_tile_stays_queued() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let song = d.path().join("song.pptx");
    std::fs::copy(pptx(), &song).unwrap();
    let mut app = at(d.path());
    assert!(!app.core.converter_checked);
    assert_eq!(
        explorer::loads(&app),
        (true, 1),
        "the pptx parses, the ppt waits"
    );
    let page = sda_core::pptx::extract(&song).unwrap().slides.remove(0);
    let _ = app.update(e(ExplorerMsg::Pictured(
        song.clone(),
        Ok(Picture::Slide(Box::new(page))),
    )));
    assert_eq!(
        explorer::loads(&app),
        (false, 2),
        "both wait for the converter check"
    );
    detected(&mut app, false);
    assert!(matches!(app.explorer.pictures[&song], Tile::Slide(_)));
    assert!(
        !app.explorer
            .pictures
            .contains_key(&d.path().join("old.ppt"))
    );
    assert_eq!(explorer::loads(&app), (false, 0));
}

#[test]
fn the_first_opening_waits_for_its_worker_before_it_shows_a_folder() {
    let mut app = App::for_test();
    app.core.cfg.media_dir = Some("/no/such/share/sabbath".into());
    let _ = app.update(Msg::Tab(Tab::Program));
    assert!(matches!(app.explorer.body, Body::Opening));
    assert!(
        app.explorer.dir.as_os_str().is_empty(),
        "no folder was picked"
    );
    assert!(app.explorer.gone.is_none());
    started(&mut app);
    assert!(app.explorer.gone.is_some());
    assert!(!matches!(app.explorer.body, Body::Opening));
}

#[test]
fn the_path_row_names_the_home_folder_the_worker_gave() {
    let d = church();
    let mut app = at(d.path());
    app.explorer.home = d.path().to_path_buf();
    let word = app.core.strings.media_home.clone();
    assert!(ui(&app).find(word.as_str()).is_ok());
}

#[test]
fn a_folder_with_many_sub_folders_draws_200_rows_and_tells_the_total() {
    let d = tempfile::tempdir().unwrap();
    for i in 0..230 {
        std::fs::create_dir(d.path().join(format!("f{i:03}"))).unwrap();
    }
    std::fs::write(d.path().join("a.jpg"), b"x").unwrap();
    let app = at(d.path());
    let mut ui = ui(&app);
    assert!(ui.find("f199").is_ok());
    assert!(ui.find("f200").is_err());
    assert!(ui.find("a.jpg").is_err(), "the folders fill the cap");
    let line = app
        .core
        .strings
        .media_more_fmt
        .replacen("{}", "200", 1)
        .replacen("{}", "231", 1);
    assert!(ui.find(line.as_str()).is_ok());
    assert_eq!(explorer::loads(&app), (false, 0), "no hidden tile loads");
}

#[test]
fn with_powerpoint_a_tile_never_runs_the_converter() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("old.ppt"), b"x").unwrap();
    let song = d.path().join("song.pptx");
    std::fs::copy(pptx(), &song).unwrap();
    let mut app = App::for_test();
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(
        Converter::PowerPoint("/Applications/Microsoft PowerPoint.app".into()),
    ))));
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(e(ExplorerMsg::Open(d.path().to_path_buf())));
    let seq = app.explorer.seq;
    let _ = app.update(listed(seq, d.path()));
    assert!(!explorer::converts(&app));
    let page = sda_core::pptx::extract(&song).unwrap().slides.remove(0);
    let _ = app.update(e(ExplorerMsg::Pictured(
        song.clone(),
        Ok(Picture::Slide(Box::new(page))),
    )));
    assert!(!explorer::converts(&app));
    assert!(matches!(app.explorer.pictures[&song], Tile::Slide(_)));
    assert!(
        !app.explorer
            .pictures
            .contains_key(&d.path().join("old.ppt"))
    );
    assert_eq!(explorer::loads(&app), (false, 0));
}
