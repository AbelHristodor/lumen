use iced_test::Simulator;
use sda_app::msg::settings::{Section, SettingsMsg};
use sda_app::msg::{DownloadsMsg, ProgramMsg};
use sda_app::state::downloads::Phase;
use sda_app::{App, Msg, Tab};
use sda_core::downloader::{DownloadEvent, DownloadProgress, parse_probe};
use std::path::PathBuf;

fn downloads_app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::Downloads)));
    app
}

fn probed_app() -> App {
    let mut app = downloads_app();
    let probe = parse_probe(include_str!(
        "../../sda-core/tests/fixtures/ytdlp_probe.json"
    ))
    .unwrap();
    let _ = app.update(Msg::Downloads(DownloadsMsg::Url(
        "https://youtu.be/x".into(),
    )));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Probed(Ok(probe))));
    app
}

#[test]
fn quality_radio_sets_format_id() {
    let mut app = probed_app();
    assert_eq!(app.downloads.phase, Phase::Ready);
    let mut ui = Simulator::new(app.view_operator());
    ui.click("720p").unwrap();
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.downloads.format_id.as_deref(), Some("136"));
}

/// The downloader after a probe that offers `labels` as its qualities.
fn app_with_qualities(labels: &[&str]) -> App {
    use sda_core::downloader::{Probe, Quality};
    let mut app = downloads_app();
    let probe = Probe {
        title: "A long video".into(),
        thumbnail: None,
        duration_secs: None,
        qualities: labels
            .iter()
            .map(|l| Quality {
                label: (*l).into(),
                height: l.trim_end_matches('p').parse().unwrap(),
                format_id: (*l).into(),
                size_bytes: None,
            })
            .collect(),
    };
    let _ = app.update(Msg::Downloads(DownloadsMsg::Url(
        "https://youtu.be/x".into(),
    )));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Probed(Ok(probe))));
    app
}

/// A YouTube video offers up to eight qualities. The side panel fits about
/// four in a line, so the rest must wrap. A row that does not wrap squeezes
/// the last labels to no width and their text is then drawn over the edge.
#[test]
fn every_quality_of_a_long_list_is_whole_and_inside_the_panel() {
    const LABELS: [&str; 8] = [
        "2160p", "1440p", "1080p", "720p", "480p", "360p", "240p", "144p",
    ];
    let app = app_with_qualities(&LABELS);
    let mut ui = Simulator::new(app.view_operator());
    // The folder button sits at the right edge of the same card.
    let choose = ui.find(&*app.core.strings.choose).unwrap().bounds();
    let edge = choose.x + choose.width;
    for label in LABELS {
        let b = ui.find(label).unwrap().bounds();
        // The width the label takes when it is the only one.
        let alone = app_with_qualities(&[label]);
        let natural = Simulator::new(alone.view_operator())
            .find(label)
            .unwrap()
            .bounds()
            .width;
        assert!(
            (b.width - natural).abs() < 0.5,
            "{label} is {:.0} wide, it needs {natural:.0}",
            b.width
        );
        assert!(
            b.x + b.width <= edge,
            "{label} ends at {:.0}, past the panel content at {edge:.0}",
            b.x + b.width
        );
    }
}

#[test]
fn download_button_disabled_until_probed() {
    let app = downloads_app();
    let label = app.core.strings.videos_download.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).unwrap();
    assert!(ui.into_messages().next().is_none());
    assert_eq!(app.downloads.phase, Phase::Idle);

    let app = probed_app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).unwrap();
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Downloads(DownloadsMsg::Download)))
    );
}

#[test]
fn download_events_drive_phase_and_history() {
    let mut app = probed_app();
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(
        DownloadEvent::Resolving,
    )));
    assert_eq!(app.downloads.phase, Phase::Downloading);
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(
        DownloadEvent::Progress(DownloadProgress {
            percent: 42.0,
            speed: "1MiB/s".into(),
            eta: "00:10".into(),
            title: "Sample".into(),
        }),
    )));
    assert_eq!(app.downloads.percent, 42.0);
    assert_eq!(app.downloads.eta, "00:10");
    let dir = PathBuf::from("/tmp/vid");
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Done {
        path: dir.clone(),
    })));
    assert_eq!(app.downloads.phase, Phase::Done(dir.clone()));
    assert_eq!(app.core.downloads.len(), 1);
    assert_eq!(app.core.downloads[0].title, "Sample");
    assert_eq!(app.core.downloads[0].path, dir);
    assert!(app.core.paths.downloads.exists());
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("Sample").is_ok());
    }
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Done {
        path: dir.clone(),
    })));
    assert_eq!(
        app.core.downloads.len(),
        1,
        "the same file and title is one history row"
    );

    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Failed {
        message: "boom".into(),
    })));
    assert_eq!(app.downloads.phase, Phase::Failed);
    assert!(app.downloads.message.contains("boom"));
}

#[test]
fn opening_the_tab_drops_history_rows_whose_file_is_gone() {
    let mut app = probed_app();
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("kept.mp4");
    std::fs::write(&kept, b"x").unwrap();
    let gone = dir.path().join("gone.mp4");
    for path in [kept.clone(), gone] {
        let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Title(
            path.file_name().unwrap().to_string_lossy().into_owned(),
        ))));
        let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Done {
            path,
        })));
    }
    assert_eq!(app.core.downloads.len(), 2);
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Tab(Tab::Settings));
    assert_eq!(app.core.downloads.len(), 1);
    assert_eq!(app.core.downloads[0].path, kept);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("kept.mp4").is_ok());
    assert!(ui.find("gone.mp4").is_err());
}

#[test]
fn fetch_is_ignored_while_downloading() {
    let mut app = probed_app();
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(
        DownloadEvent::Resolving,
    )));
    assert_eq!(app.downloads.phase, Phase::Downloading);
    let _ = app.update(Msg::Downloads(DownloadsMsg::Url(
        "https://youtu.be/other".into(),
    )));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Fetch));
    assert_eq!(app.downloads.phase, Phase::Downloading);
    assert!(app.downloads.probe.is_some());
    assert_eq!(app.downloads.format_id.as_deref(), Some("299"));

    let label = app.core.strings.videos_fetch.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).unwrap();
    assert!(ui.into_messages().next().is_none());
}

#[test]
fn enter_in_the_url_field_is_fetch_while_probing() {
    let mut app = downloads_app();
    let url = "https://youtu.be/probing";
    let _ = app.update(Msg::Downloads(DownloadsMsg::Url(url.into())));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Fetch));
    assert_eq!(app.downloads.phase, Phase::Probing);
    let _ = app.update(Msg::Downloads(DownloadsMsg::Fetch));
    assert_eq!(app.downloads.phase, Phase::Probing);
    assert_eq!(app.downloads.url, url);
    assert!(app.downloads.probe.is_none());

    // The field must take Enter while busy. Else the shortcut filter turns
    // it into Present and the deck goes live.
    let mut ui = Simulator::new(app.view_operator());
    ui.click(url).unwrap();
    let _ = ui.tap_key(iced::keyboard::key::Named::Enter);
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Downloads(DownloadsMsg::Fetch)))
    );
}

#[test]
fn stream_end_without_done_fails_the_download() {
    let mut app = probed_app();
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(
        DownloadEvent::Resolving,
    )));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Ended));
    assert_eq!(app.downloads.phase, Phase::Failed);
    assert!(
        app.downloads
            .message
            .starts_with(&app.core.strings.download_failed_prefix)
    );

    let dir = PathBuf::from("/tmp/vid");
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(
        DownloadEvent::Resolving,
    )));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Event(DownloadEvent::Done {
        path: dir.clone(),
    })));
    let _ = app.update(Msg::Downloads(DownloadsMsg::Ended));
    assert_eq!(app.downloads.phase, Phase::Done(dir));
}

#[test]
fn thumbnail_bytes_are_shown_after_probe() {
    let mut app = probed_app();
    assert!(app.downloads.thumbnail.is_none());
    let png = {
        let mut buf = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]))
            .write_to(&mut buf, image::ImageFormat::Png)
            .unwrap();
        buf.into_inner()
    };
    let _ = app.update(Msg::Downloads(DownloadsMsg::Thumbnail(None)));
    assert!(app.downloads.thumbnail.is_none());
    let _ = app.update(Msg::Downloads(DownloadsMsg::Thumbnail(Some(png))));
    assert!(app.downloads.thumbnail.is_some());
    let _ = Simulator::new(app.view_operator());
    let _ = app.update(Msg::Downloads(DownloadsMsg::Fetch));
    assert!(app.downloads.thumbnail.is_none());
}

/// Guards the env vars the fake ffmpeg reads. Every test that sets
/// `LUMEN_NO_AUDIO` or `FAKE_FRAMES` holds it for its whole body.
#[cfg(unix)]
static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(unix)]
fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

fn app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

#[test]
fn choosing_a_file_marks_it_opening_and_a_failure_shows_the_reason() {
    let mut app = app();
    let path = PathBuf::from("/clips/intro.mp4");
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![path])));
    assert_eq!(app.program.selected, Some(0));
    assert!(app.program.opening);
    let _ = app.update(Msg::Program(ProgramMsg::Opened(Err("Invalid data".into()))));
    assert!(!app.program.opening);
    assert_eq!(app.program.error.as_deref(), Some("Invalid data"));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Invalid data").is_ok());
    assert!(ui.find("intro.mp4").is_ok());
}

#[test]
fn volume_is_saved_to_config() {
    let mut app = app();
    let _ = app.update(Msg::Program(ProgramMsg::Volume(0.3)));
    assert_eq!(app.program.volume, 0.3);
    assert_eq!(app.core.cfg.video_volume, 0.3);
}

#[cfg(unix)]
mod with_fake_ffmpeg {
    use super::*;
    use sda_media::{Player, State};
    use std::sync::Arc;
    use std::time::Duration;

    fn fake() -> PathBuf {
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
        ))
    }

    /// The caller must hold `env_lock` for its whole body.
    fn opened_app() -> (App, Arc<Player>) {
        unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
        unsafe { std::env::set_var("FAKE_FRAMES", "60") };
        let player =
            Arc::new(Player::open(&fake(), std::path::Path::new("clip.mp4"), (320, 180)).unwrap());
        unsafe { std::env::remove_var("FAKE_FRAMES") };
        let mut app = app();
        let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![PathBuf::from(
            "clip.mp4",
        )])));
        let _ = app.update(Msg::Program(ProgramMsg::Opened(Ok(player.clone()))));
        (app, player)
    }

    #[test]
    fn transport_drives_the_preview_player() {
        let _env = env_lock();
        let (mut app, player) = opened_app();
        assert!(!app.program.opening);
        assert_eq!(player.state(), State::Paused);
        let _ = app.update(Msg::Program(ProgramMsg::Toggle));
        assert_eq!(player.state(), State::Playing);
        assert!(sda_app::state::program::preview_playing(&app));
        let _ = app.update(Msg::Program(ProgramMsg::Toggle));
        assert_eq!(player.state(), State::Paused);
        let _ = app.update(Msg::Program(ProgramMsg::Seek(1.5)));
        assert_eq!(player.position(), Duration::from_millis(1500));
        let _ = app.update(Msg::Program(ProgramMsg::Step(-10)));
        assert_eq!(player.position(), Duration::ZERO);
        let _ = app.update(Msg::Program(ProgramMsg::Volume(0.5)));
        assert_eq!(player.volume(), 0.5);
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("0:00 / 0:02").is_ok());
    }

    #[test]
    fn a_paused_preview_ticks_until_its_first_frame() {
        use sda_app::state::program::{preview_playing, tick};
        let _env = env_lock();
        let (app, player) = opened_app();
        assert!(player.frames().latest().is_none());
        assert!(preview_playing(&app), "the clock runs for the first frame");
        let end = std::time::Instant::now() + Duration::from_secs(2);
        while player.frames().latest().is_none() && std::time::Instant::now() < end {
            tick(&app);
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(player.frames().latest().is_some());
        assert_eq!(player.state(), State::Paused);
        assert!(
            !preview_playing(&app),
            "a shown paused frame stops the clock"
        );
    }

    #[test]
    fn scrub_only_stores_and_release_seeks() {
        let _env = env_lock();
        let (mut app, player) = opened_app();
        let _ = app.update(Msg::Program(ProgramMsg::Scrub(1.0)));
        assert_eq!(app.program.scrub, Some(1.0));
        assert_eq!(player.position(), Duration::ZERO);
        let _ = app.update(Msg::Program(ProgramMsg::Seek(1.0)));
        assert_eq!(player.position(), Duration::from_secs(1));
        assert_eq!(app.program.scrub, None);
    }

    #[test]
    fn seek_uses_the_last_scrub_over_a_stale_release_value() {
        let _env = env_lock();
        let (mut app, player) = opened_app();
        let _ = app.update(Msg::Program(ProgramMsg::Scrub(1.0)));
        let _ = app.update(Msg::Program(ProgramMsg::Seek(0.2)));
        assert_eq!(player.position(), Duration::from_secs(1));
        assert_eq!(app.program.scrub, None);
    }

    #[test]
    fn a_late_open_for_an_older_pick_is_dropped() {
        let _env = env_lock();
        unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
        unsafe { std::env::set_var("FAKE_FRAMES", "60") };
        let player =
            Arc::new(Player::open(&fake(), std::path::Path::new("clip.mp4"), (320, 180)).unwrap());
        unsafe { std::env::remove_var("FAKE_FRAMES") };
        let mut app = app();
        let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec![
            PathBuf::from("clip.mp4"),
            PathBuf::from("other.mp4"),
        ])));
        let _ = app.update(Msg::Program(ProgramMsg::Select(1)));
        let _ = app.update(Msg::Program(ProgramMsg::Opened(Ok(player))));
        assert!(app.program.player.is_none());
        assert!(app.program.opening);
    }

    #[test]
    fn present_puts_the_same_player_live_and_enter_does_too() {
        let _env = env_lock();
        let (mut app, player) = opened_app();
        let _ = app.update(Msg::Program(ProgramMsg::GoLive));
        assert!(Arc::ptr_eq(app.live.player.as_ref().unwrap(), &player));
        assert_eq!(player.state(), State::Playing);
        assert_eq!(app.live.present.title, "clip.mp4");
        assert_eq!(app.live.present.source, sda_core::present::Source::Program);
        // Enter on the Program tab is the same action.
        use iced::keyboard::{self, Key, key::Named};
        let enter = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(Named::Enter),
            modified_key: Key::Named(Named::Enter),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
            repeat: false,
        });
        assert!(matches!(
            sda_app::shortcuts::filter(
                enter,
                iced::event::Status::Ignored,
                iced::window::Id::unique(),
                Tab::Program,
                None
            ),
            Some(Msg::Program(ProgramMsg::GoLive))
        ));
        // Space pauses the live video, a second Space resumes it.
        let _ = app.update(Msg::LiveSpace);
        assert_eq!(player.state(), State::Paused);
        let _ = app.update(Msg::LiveSpace);
        assert_eq!(player.state(), State::Playing);
    }
}
