//! Live state with a program point: one player, opened when its slide is
//! current.

use sda_app::{App, Msg};
use sda_core::present::{Presentation, Source};
use sda_core::resolve::SlideContent;
use sda_core::theme::Rgba;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

fn deck(slides: Vec<SlideContent>) -> Presentation {
    let mut p = Presentation::default();
    p.load("deck".into(), None, slides, Source::Program);
    p
}

fn image(name: &str) -> SlideContent {
    SlideContent::Image(PathBuf::from(name))
}

fn video(name: &str) -> SlideContent {
    SlideContent::Video(PathBuf::from(name))
}

#[test]
fn a_video_slide_without_a_player_is_pending_until_a_worker_starts() {
    let mut app = App::for_test();
    app.live
        .go_deck(deck(vec![image("a.png"), video("b.mp4")]), None);
    assert_eq!(app.live.video_pending(), None, "an image needs no player");
    app.live.next();
    assert_eq!(app.live.video_pending(), Some(PathBuf::from("b.mp4")));
    app.live.video_started(PathBuf::from("b.mp4"));
    assert_eq!(app.live.video_pending(), None);
}

#[test]
fn a_failed_open_is_not_retried_until_the_slide_is_entered_again() {
    let mut app = App::for_test();
    app.live
        .go_deck(deck(vec![image("a.png"), video("b.mp4")]), None);
    app.live.next();
    app.live.video_started(PathBuf::from("b.mp4"));
    let e = app
        .live
        .install_player(Path::new("b.mp4"), Err("Invalid data".into()));
    assert_eq!(e.as_deref(), Some("Invalid data"));
    assert_eq!(app.live.video_pending(), None);
    app.live.prev();
    app.live.next();
    assert_eq!(app.live.video_pending(), Some(PathBuf::from("b.mp4")));
}

/// A live deck on `a.mp4`, then `b.png`, whose open failed.
fn failed_video() -> App {
    let mut app = App::for_test();
    app.live
        .go_deck(deck(vec![video("a.mp4"), image("b.png")]), None);
    app.live.video_started(PathBuf::from("a.mp4"));
    let _ = app
        .live
        .install_player(Path::new("a.mp4"), Err("Invalid data".into()));
    app
}

#[test]
fn a_deck_edit_does_not_retry_a_failed_open() {
    let mut app = failed_video();
    app.live
        .replace_slides(vec![video("a.mp4"), image("b.png")], 0);
    assert_eq!(app.live.video_pending(), None);
}

#[test]
fn space_on_a_video_that_failed_to_open_goes_to_the_next_slide() {
    let mut app = failed_video();
    let _ = app.update(Msg::LiveSpace);
    assert_eq!(app.live.present.index, 1);
}

#[test]
fn arrows_change_the_slide_and_space_waits_for_an_opening_video() {
    let mut app = App::for_test();
    app.live
        .go_deck(deck(vec![video("a.mp4"), image("b.png")]), None);
    let _ = app.update(Msg::LiveSpace);
    assert_eq!(app.live.present.index, 0, "space never skips a video");
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.index, 0);
}

#[test]
fn image_slides_draw_on_black_whatever_the_theme_says() {
    let mut app = App::for_test();
    app.live.bitmaps.insert(
        PathBuf::from("a.png"),
        Arc::new(image::RgbaImage::new(4, 4)),
    );
    app.live.go_deck(deck(vec![image("a.png")]), None);
    let scene = app.live.scene((160, 90), Instant::now());
    assert!(matches!(scene.current, Some(sda_render::Layer::Image(_))));
    assert!(matches!(
        scene.background,
        sda_render::BackgroundState::Solid(c) if c == Rgba::BLACK
    ));
    assert_eq!(scene.background_opacity, 1.0);
}

#[test]
fn replace_slides_keeps_the_index_in_range_and_stops_on_empty() {
    let mut app = App::for_test();
    app.live.go_deck(
        deck(vec![image("a.png"), image("b.png"), image("c.png")]),
        None,
    );
    app.live.jump(3);
    app.live
        .replace_slides(vec![image("a.png"), image("b.png")], 5);
    assert_eq!(app.live.present.index, 1);
    app.live.replace_slides(Vec::new(), 0);
    assert!(!app.live.present.is_loaded());
}

#[cfg(unix)]
mod with_fake_ffmpeg {
    use super::*;
    use sda_media::{Player, State};

    static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// A paused player on the fake ffmpeg. The caller holds `ENV`.
    fn player(name: &str) -> Arc<Player> {
        let fake = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
        ));
        // SAFETY: every test in this module holds `ENV`.
        unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
        unsafe { std::env::set_var("FAKE_FRAMES", "60") };
        let p = Arc::new(Player::open(&fake, Path::new(name), (320, 180)).unwrap());
        unsafe { std::env::remove_var("FAKE_FRAMES") };
        p
    }

    #[test]
    fn right_on_a_live_video_goes_to_the_next_slide_and_drops_the_player() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(
            deck(vec![video("clip.mp4"), image("a.png")]),
            Some(p.clone()),
        );
        assert_eq!(p.state(), State::Playing, "going live starts the video");
        let _ = app.update(Msg::LiveNext);
        assert_eq!(app.live.present.index, 1);
        assert!(app.live.player.is_none());
        assert_eq!(p.state(), State::Paused);
    }

    #[test]
    fn a_late_player_for_another_slide_is_dropped() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live
            .go_deck(deck(vec![video("clip.mp4"), image("a.png")]), None);
        app.live.video_started(PathBuf::from("clip.mp4"));
        app.live.next();
        assert_eq!(app.live.install_player(Path::new("clip.mp4"), Ok(p)), None);
        assert!(app.live.player.is_none());
    }

    #[test]
    fn a_player_installed_on_its_slide_plays() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(deck(vec![video("clip.mp4")]), None);
        app.live.video_started(PathBuf::from("clip.mp4"));
        let _ = app.update(Msg::LiveVideoOpened(
            PathBuf::from("clip.mp4"),
            Ok(p.clone()),
        ));
        assert!(Arc::ptr_eq(app.live.player.as_ref().unwrap(), &p));
        assert_eq!(p.state(), State::Playing);
    }

    #[test]
    fn a_player_that_lands_on_a_blank_screen_waits_for_unblank() {
        let _env = ENV.lock().unwrap_or_else(|e| e.into_inner());
        let p = player("clip.mp4");
        let mut app = App::for_test();
        app.live.go_deck(deck(vec![video("clip.mp4")]), None);
        app.live.blank();
        app.live
            .install_player(Path::new("clip.mp4"), Ok(p.clone()));
        assert_eq!(p.state(), State::Paused);
        app.live.blank();
        assert_eq!(p.state(), State::Playing);
    }
}
