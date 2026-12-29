use iced::{Settings, Size, event, keyboard, window};
use iced_test::{Simulator, selector};
use sda_app::{App, Msg, Tab};
use sda_core::present::{Presentation, Source};
use sda_core::resolve::SlideContent;
use std::time::{Duration, Instant};

/// Tests that set env vars hold this lock, because env vars are process wide.
#[cfg(unix)]
static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(unix)]
fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

fn app() -> App {
    App::for_test()
}

fn press(k: keyboard::Key, modifiers: keyboard::Modifiers) -> iced::Event {
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers,
        text: None,
        repeat: false,
    })
}

fn plain(k: keyboard::Key) -> iced::Event {
    press(k, keyboard::Modifiers::default())
}

fn three_slides(app: &App) -> Presentation {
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
fn for_test_indexes_the_four_fixture_hymns() {
    let app = app();
    assert_eq!(app.core.searcher.as_ref().unwrap().len(), 4);
    assert!(!app.gpu_ok);
    assert_eq!(app.displays.len(), 1);
    assert_eq!(app.tab, Tab::Hymns);
}

#[test]
fn tab_buttons_switch_and_strip_stays() {
    let mut app = app();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.tab_program).unwrap();
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.tab, Tab::Program);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.nothing_live).is_ok());
}

#[test]
fn shortcut_filter_ignores_captured_and_maps_keys() {
    use keyboard::{Key, key::Named};
    assert!(matches!(
        sda_app::shortcuts::filter(
            plain(Key::Named(Named::ArrowRight)),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::LiveNext)
    ));
    assert!(
        sda_app::shortcuts::filter(
            plain(Key::Named(Named::ArrowRight)),
            event::Status::Captured,
            window::Id::unique(),
            Tab::Hymns,
            None
        )
        .is_none()
    );
    assert!(matches!(
        sda_app::shortcuts::filter(
            plain(Key::Character("3".into())),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::LiveJump(3))
    ));
    let cmd = keyboard::Modifiers::COMMAND;
    assert!(matches!(
        sda_app::shortcuts::filter(
            press(Key::Character("3".into()), cmd),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::Tab(Tab::Bible))
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(
            press(Key::Character("k".into()), cmd),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::FocusSearch)
    ));
    assert!(
        sda_app::shortcuts::filter(
            plain(Key::Character("x".into())),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        )
        .is_none()
    );
}

#[test]
fn enter_presents_on_present_and_bible_only() {
    use keyboard::{Key, key::Named};
    use sda_app::msg::BibleMsg;
    let enter = || plain(Key::Named(Named::Enter));
    assert!(matches!(
        sda_app::shortcuts::filter(
            enter(),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::GoLive)
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(
            enter(),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Bible,
            None
        ),
        Some(Msg::Bible(BibleMsg::Present))
    ));
    assert!(matches!(
        sda_app::shortcuts::filter(
            enter(),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Program,
            None
        ),
        Some(Msg::Program(sda_app::msg::ProgramMsg::GoLive))
    ));
    for tab in [Tab::Themes, Tab::Settings] {
        assert!(
            sda_app::shortcuts::filter(
                enter(),
                event::Status::Ignored,
                window::Id::unique(),
                tab,
                None
            )
            .is_none(),
            "{tab:?} ignores Enter"
        );
    }
    assert!(matches!(
        sda_app::shortcuts::filter(
            plain(Key::Named(Named::ArrowRight)),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Bible,
            None
        ),
        Some(Msg::LiveNext)
    ));
}

#[test]
fn live_messages_drive_the_presentation_and_strip() {
    let mut app = app();
    let p = three_slides(&app);
    let title = p.title.clone();
    app.live.go(p);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.index, 1);
    let _ = app.update(Msg::LiveJump(3));
    assert_eq!(app.live.present.index, 2);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(app.live.present.index, 1);
    let _ = app.update(Msg::LiveBlank);
    assert!(app.live.present.blank);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*title).is_ok());
        assert!(ui.find("2 / 3").is_ok());
    }
    let _ = app.update(Msg::LiveStop);
    assert!(!app.live.present.is_loaded());
}

#[test]
fn live_scene_runs_a_transition_then_settles() {
    let mut app = app();
    app.live.go(three_slides(&app));
    app.live.next();
    let now = Instant::now();
    let scene = app.live.scene((160, 90), now);
    assert_eq!(scene.size, (160, 90));
    assert!(scene.current.is_some());
    assert!(
        scene.outgoing.is_some(),
        "a fresh step has an outgoing slide"
    );
    assert!(app.live.animating());
    let later = now + Duration::from_millis(app.live.theme.transition.duration_ms as u64 + 50);
    let scene = app.live.scene((160, 90), later);
    assert!(
        scene.outgoing.is_none(),
        "outgoing drops after the duration"
    );
    let later_again = Instant::now() + Duration::from_secs(5);
    let scene = app.live.scene((160, 90), later_again);
    assert!(scene.outgoing.is_none());
}

#[test]
fn move_selection_only_acts_on_present_tab() {
    let mut app = app();
    let _ = app.update(Msg::Search(String::new()));
    let before = app.present.selected;
    let _ = app.update(Msg::Tab(Tab::Themes));
    let _ = app.update(Msg::MoveSelection(1));
    assert_eq!(app.present.selected, before);
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::MoveSelection(1));
    assert_ne!(app.present.selected, before);
}

#[test]
fn default_display_prefers_a_non_primary_screen() {
    use sda_app::displays::{Display, default_display};
    let d = |i: usize, primary: bool| Display {
        index: i,
        name: String::new(),
        label: format!("Display {}", i + 1),
        rect: (0, 0, 100, 100),
        scale: 1.0,
        is_primary: primary,
    };
    assert_eq!(default_display(&[d(0, true), d(1, false)]), Some(1));
    assert_eq!(default_display(&[d(0, true)]), None);
    assert_eq!(default_display(&[]), None);
}

#[test]
fn settings_detected_and_themes_set_active_update_state() {
    use sda_app::msg::{SettingsMsg, ThemesMsg};
    use sda_core::asis::Converter;
    let mut app = app();
    let conv = Converter::LibreOffice("/usr/bin/soffice".into());
    let _ = app.update(Msg::Settings(SettingsMsg::Detected(Some(conv.clone()))));
    assert_eq!(app.core.converter, Some(conv));
    let _ = app.update(Msg::Themes(ThemesMsg::SetActive("Default".into())));
    assert_eq!(app.core.active_theme.name, "Default");
    assert_eq!(app.live.theme.name, "Default");
    assert_eq!(app.core.cfg.active_theme.as_deref(), Some("Default"));
}

#[test]
fn gpu_banner_shows_only_when_the_probe_failed() {
    let mut app = app();
    let _ = app.update(Msg::GpuProbed(false));
    assert!(!app.gpu_ok);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*app.core.strings.gpu_unavailable).is_ok());
    }
    let _ = app.update(Msg::GpuProbed(true));
    assert!(app.gpu_ok);
}

#[test]
fn live_scene_resolves_a_preloaded_bitmap_slide() {
    use sda_render::Layer;
    use std::path::PathBuf;
    use std::sync::Arc;
    let mut app = app();
    let png = PathBuf::from("/tmp/asis/1.png");
    let img = Arc::new(image::RgbaImage::new(4, 4));
    app.live.bitmaps.insert(png.clone(), img.clone());
    let mut p = Presentation::default();
    p.load(
        "150 Test".into(),
        None,
        vec![SlideContent::Bitmap(png)],
        Source::Hymn(PathBuf::from("/tmp/150.pptx")),
    );
    app.live.go(p);
    let scene = app.live.scene((160, 90), Instant::now());
    match &scene.current {
        Some(Layer::Bitmap(b)) => assert!(Arc::ptr_eq(b, &img)),
        other => panic!("expected a bitmap layer, got {other:?}"),
    }
}

#[test]
fn video_background_installs_for_the_matching_theme_and_drops_on_change() {
    use sda_app::msg::{BackgroundAsset, BgTarget};
    use sda_core::theme::{Background, Theme};
    use sda_render::{BackgroundState, FrameSource};
    use std::path::PathBuf;
    let mut app = app();
    let theme = Theme {
        background: Background::Video {
            path: PathBuf::from("/tmp/bg.mp4"),
        },
        ..Theme::default()
    };
    app.live.set_theme(theme.clone());
    assert!(app.live.background_pending());

    let stale = Background::Video {
        path: PathBuf::from("/tmp/other.mp4"),
    };
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        stale,
        Ok(BackgroundAsset::Video(FrameSource::new((16, 9)))),
    ));
    assert!(
        app.live.video.is_none(),
        "a late result for another file is dropped"
    );

    let src = FrameSource::new((16, 9));
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        theme.background.clone(),
        Ok(BackgroundAsset::Video(src.clone())),
    ));
    assert!(!app.live.background_pending());
    let shows_video = matches!(
        app.live.scene((160, 90), Instant::now()).background,
        BackgroundState::Video(_)
    );
    assert!(shows_video);

    app.live.set_theme(Theme::default());
    assert!(
        app.live.video.is_none(),
        "a new background drops the decoder"
    );

    let library = app.status.library.clone();
    app.live.set_theme(theme.clone());
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        theme.background.clone(),
        Err("ffmpeg not found".into()),
    ));
    assert!(
        !app.status.library_error,
        "a background error is not a library error"
    );
    assert_eq!(
        app.status.library, library,
        "the hymn count stays in the chip"
    );
    let notice = app.status.notice.clone().expect("notice set");
    assert!(notice.contains("ffmpeg not found"));
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*notice).is_ok());
    }

    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        theme.background.clone(),
        Ok(BackgroundAsset::Video(FrameSource::new((16, 9)))),
    ));
    assert!(
        app.status.notice.is_none(),
        "a later success clears the notice"
    );
}

#[test]
fn preview_and_live_share_one_decoder_for_the_same_video() {
    use sda_app::msg::{BackgroundAsset, BgTarget, ThemesMsg};
    use sda_core::theme::{Background, Theme, store};
    use sda_render::FrameSource;
    use std::path::PathBuf;
    use std::sync::Arc;
    let mut app = app();
    let theme = Theme {
        name: "Clip".into(),
        background: Background::Video {
            path: PathBuf::from("/tmp/bg.mp4"),
        },
        ..Theme::default()
    };
    store::save_theme(&app.core.paths.themes_dir, &theme).unwrap();
    app.core.reload_themes();
    let _ = app.update(Msg::Themes(ThemesMsg::SetActive("Clip".into())));
    let src = FrameSource::new((16, 9));
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        theme.background.clone(),
        Ok(BackgroundAsset::Video(src.clone())),
    ));
    let i = sda_app::state::themes::sorted_themes(&app.core)
        .iter()
        .position(|t| t.name == "Clip")
        .unwrap();
    let _ = app.update(Msg::Themes(ThemesMsg::Select(i)));
    let shared = app
        .themes
        .preview
        .video
        .as_ref()
        .expect("preview adopted the live decoder");
    assert!(Arc::ptr_eq(shared, &src));
    assert!(!app.themes.preview.background_pending());

    let other = FrameSource::new((16, 9));
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::ThemePreview,
        theme.background.clone(),
        Ok(BackgroundAsset::Video(other)),
    ));
    assert!(
        Arc::ptr_eq(app.themes.preview.video.as_ref().unwrap(), &src),
        "a second decoder for the same file is dropped"
    );
}

#[test]
fn one_video_worker_in_flight_and_no_retry_after_a_failure() {
    use sda_app::msg::themes::DraftEdit;
    use sda_app::msg::{BgTarget, ThemesMsg};
    use sda_core::theme::{Background, Theme};
    use std::path::PathBuf;
    let mut app = app();
    let bg = Background::Video {
        path: PathBuf::from("/tmp/bg.mp4"),
    };
    app.themes.draft = Theme {
        background: bg.clone(),
        ..Theme::default()
    };
    // Off the Themes tab the preview clock stays idle, so every task unit
    // the update returns is one background worker.
    let first = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::BgOpacity(0.9))));
    assert_eq!(first.units(), 1, "the first message spawns one worker");
    assert!(!app.themes.preview.background_pending());
    let second = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::BgOpacity(0.8))));
    assert_eq!(second.units(), 0, "a worker in flight blocks a second one");

    let _ = app.update(Msg::BackgroundReady(
        BgTarget::ThemePreview,
        bg.clone(),
        Err("ffmpeg not found".into()),
    ));
    assert!(
        app.status.notice.is_none(),
        "a preview error is not a notice"
    );
    let third = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::BgOpacity(0.7))));
    assert_eq!(third.units(), 0, "a failed file is not retried");

    app.themes.draft.background = Background::Video {
        path: PathBuf::from("/tmp/other.mp4"),
    };
    let fourth = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::BgOpacity(0.6))));
    assert_eq!(fourth.units(), 1, "a new file gets its own worker");
}

#[test]
fn window_geometry_saves_only_the_latest_change_and_loads_back() {
    use iced::{Point, Size};
    use sda_app::app::WindowGeom;
    use sda_core::store::json_load;
    let mut app = app();
    let path = app.core.paths.window.clone();
    let other = iced::window::Id::unique();
    let _ = app.update(Msg::WindowMoved(other, Point::new(5.0, 5.0)));
    assert!(app.window_geom.is_none(), "other windows are ignored");
    assert_eq!(app.window_geom_seq, 0);

    let _ = app.update(Msg::WindowMoved(app.operator, Point::new(40.0, 60.0)));
    let first = app.window_geom_seq;
    let _ = app.update(Msg::WindowResized(app.operator, Size::new(1000.0, 700.0)));
    let second = app.window_geom_seq;
    assert!(second > first);

    let _ = app.update(Msg::SaveWindow(first));
    assert!(!path.exists(), "a stale debounce timer writes nothing");
    let _ = app.update(Msg::SaveWindow(second));
    let saved: Option<WindowGeom> = json_load(&path);
    assert_eq!(
        saved,
        Some(WindowGeom {
            x: 40.0,
            y: 60.0,
            w: 1000.0,
            h: 700.0,
        })
    );
}

#[test]
fn a_minimized_window_does_not_save_its_geometry() {
    use iced::{Point, Size};
    use sda_app::app::WindowGeom;
    use sda_core::store::json_load;
    let mut app = app();
    let path = app.core.paths.window.clone();
    let _ = app.update(Msg::WindowMoved(app.operator, Point::new(40.0, 60.0)));
    let _ = app.update(Msg::WindowResized(app.operator, Size::new(1000.0, 700.0)));
    let _ = app.update(Msg::SaveWindow(app.window_geom_seq));
    let before: Option<WindowGeom> = json_load(&path);

    // What Windows reports for a minimized window.
    let _ = app.update(Msg::WindowMoved(
        app.operator,
        Point::new(-32000.0, -32000.0),
    ));
    let _ = app.update(Msg::WindowResized(app.operator, Size::new(0.0, 0.0)));
    let _ = app.update(Msg::SaveWindow(app.window_geom_seq));
    let after: Option<WindowGeom> = json_load(&path);
    assert_eq!(after, before);
    assert_eq!(after.map(|g| g.x), Some(40.0));
}

#[test]
fn a_saved_window_off_every_display_is_not_used() {
    use sda_app::app::WindowGeom;
    use sda_app::displays::Display;
    let d = |i: usize, x: i32| Display {
        index: i,
        name: String::new(),
        label: String::new(),
        rect: (x, 0, 1920, 1080),
        scale: 1.0,
        is_primary: i == 0,
    };
    let at = |x: f32, y: f32| WindowGeom {
        x,
        y,
        w: 1280.0,
        h: 800.0,
    };
    let one = [d(0, 0)];
    assert!(at(100.0, 100.0).on_a_display(&one));
    assert!(!at(-32000.0, -32000.0).on_a_display(&one));
    // A maximized window on Windows sits a few points past the edge.
    assert!(at(-8.0, -8.0).on_a_display(&one));
    // Saved on a second screen that is unplugged now.
    assert!(!at(2000.0, 100.0).on_a_display(&one));
    assert!(at(2000.0, 100.0).on_a_display(&[d(0, 0), d(1, 1920)]));
    // Only a corner still shows. The title bar cannot be reached.
    assert!(!at(1900.0, 1070.0).on_a_display(&one));
    // A failed display query must not throw the position away.
    assert!(at(-32000.0, -32000.0).on_a_display(&[]));
}

#[test]
fn status_chip_colors_follow_the_library_state_and_cuts_long_text() {
    use sda_app::view::shell::{CHIP_CHARS, shorten};
    let mut app = app();
    let long = "x".repeat(CHIP_CHARS + 20);
    let _ = app.update(Msg::Synced(0, Err(long.clone())));
    let short = shorten(&app.status.library, CHIP_CHARS);
    assert_eq!(short.chars().count(), CHIP_CHARS);
    assert!(short.ends_with('…'));
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*short).is_ok(), "the chip shows the cut text");
    }
    let _ = app.update(Msg::UpdateChecked("3.1.0".into(), true, false));
    assert!(app.status.library_error);
    let _ = app.update(Msg::ForceSync);
    assert!(app.status.sync_busy);
    assert!(!app.status.library_error, "a new sync clears the error");
    let mut ui = Simulator::new(app.view_operator());
    assert!(
        ui.find(&*app.core.strings.update_available).is_ok(),
        "update button shows once the library is fine"
    );
}

/// Messages from a click on the restart chip of the top bar.
fn click_restart(app: &App) -> Vec<Msg> {
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*app.core.strings.update_restart)
        .expect("the restart chip shows");
    ui.into_messages().collect()
}

#[test]
fn an_installed_update_shows_a_restart_chip() {
    let mut app = app();
    let _ = app.update(Msg::UpdateChecked("3.1.0".into(), true, true));
    let msgs = click_restart(&app);
    assert!(
        matches!(msgs.as_slice(), [Msg::RestartForUpdate]),
        "{msgs:?}"
    );
}

#[test]
fn the_restart_chip_does_nothing_while_the_projector_is_on() {
    use sda_app::displays::Display;
    let mut app = app();
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(vec![
        Display {
            index: 0,
            name: "Built in".into(),
            label: "Display 1".into(),
            rect: (0, 0, 1440, 900),
            scale: 2.0,
            is_primary: true,
        },
        Display {
            index: 1,
            name: "BenQ".into(),
            label: "Display 2".into(),
            rect: (1440, 0, 1920, 1080),
            scale: 1.0,
            is_primary: false,
        },
    ]));
    let _ = app.update(Msg::ProjectorToggle);
    assert!(!app.projectors.is_empty());
    let _ = app.update(Msg::UpdateChecked("3.1.0".into(), true, true));
    // Never feed RestartForUpdate with the projector off: it would exec the test binary.
    let msgs = click_restart(&app);
    assert!(msgs.is_empty(), "{msgs:?}");
}

#[test]
fn sync_error_chip_shows_a_short_reason_and_keeps_the_full_error() {
    let mut app = app();
    let chain = "HEAD https://github.com/x/hymns.zip: http status: 404";
    let _ = app.update(Msg::Synced(0, Err(chain.into())));
    assert_eq!(
        app.status.library,
        app.core
            .strings
            .status_sync_failed_fmt
            .replace("{}", "HTTP 404")
    );
    assert!(!app.status.library.contains("https"));
    assert_eq!(app.status.library_detail.as_deref(), Some(chain));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.status.library).is_ok());
}

#[test]
fn a_healthy_idle_library_shows_no_chip_in_the_top_bar() {
    let app = app();
    assert!(!app.status.library_error && !app.status.sync_busy);
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.status.library).is_err());
}

#[test]
fn sync_error_marks_the_chip_and_hides_the_update_chip() {
    let mut app = app();
    let up_to_date = app.core.strings.update_up_to_date.clone();
    let _ = app.update(Msg::UpdateChecked(up_to_date.clone(), false, false));
    let _ = app.update(Msg::Synced(0, Err("HEAD failed".into())));
    assert!(app.status.library_error);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*app.status.library).is_ok());
        assert!(ui.find(&*up_to_date).is_err());
    }
    let _ = app.update(Msg::Synced(0, Ok(None)));
    assert!(
        app.status.library_error,
        "unchanged sync keeps the last state"
    );
}

#[test]
fn shortcut_table_backs_hints_sheet_and_scopes() {
    use keyboard::{Key, key::Named};
    use sda_app::msg::BibleMsg;
    use sda_app::shortcuts::{self, Action};
    // Every action has a key label and a translated description.
    let s = sda_core::i18n::Strings::for_language(sda_core::i18n::Language::En);
    for a in shortcuts::actions() {
        assert!(!shortcuts::hint(a).is_empty(), "{a:?} hint");
        assert!(!shortcuts::label(a, &s).is_empty(), "{a:?} label");
    }
    assert_eq!(shortcuts::hint(Action::Present), "⏎");
    assert_eq!(shortcuts::hint(Action::Clear), "Esc");
    // Escape reaches the filter even when a text field captured it.
    assert!(matches!(
        shortcuts::filter(
            plain(Key::Named(Named::Escape)),
            event::Status::Captured,
            window::Id::unique(),
            Tab::Bible,
            None
        ),
        Some(Msg::Clear)
    ));
    // Bracket keys step the Bible preview and do nothing elsewhere.
    assert!(matches!(
        shortcuts::filter(
            plain(Key::Character("]".into())),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Bible,
            None
        ),
        Some(Msg::Bible(BibleMsg::PreviewStep(1)))
    ));
    assert!(
        shortcuts::filter(
            plain(Key::Character("]".into())),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        )
        .is_none()
    );
    // Up and down move the hymn selection on Present only.
    assert!(
        shortcuts::filter(
            plain(Key::Named(Named::ArrowDown)),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Bible,
            None
        )
        .is_none()
    );
    let cmd = keyboard::Modifiers::COMMAND;
    assert!(matches!(
        shortcuts::filter(
            press(Key::Character("/".into()), cmd),
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Themes,
            None
        ),
        Some(Msg::ToggleShortcuts)
    ));
}

#[test]
fn shortcut_sheet_opens_lists_and_closes_on_escape() {
    let mut app = app();
    let _ = app.update(Msg::ToggleShortcuts);
    assert!(app.show_shortcuts);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(&*app.core.strings.shortcuts_title).is_ok());
        assert!(ui.find(&*app.core.strings.sc_blank).is_ok());
    }
    let _ = app.update(Msg::Clear);
    assert!(!app.show_shortcuts);
    // A second Clear on Present empties the search.
    let _ = app.update(Msg::Search("abc".into()));
    let _ = app.update(Msg::Clear);
    assert!(app.present.query.is_empty());
}

#[test]
fn a_video_presentation_has_one_slide_and_a_black_background() {
    let mut app = app();
    let path = std::path::PathBuf::from("/clips/intro.mp4");
    app.live.go(Presentation {
        title: "intro.mp4".into(),
        subtitle: None,
        slides: vec![SlideContent::Video(path)],
        index: 0,
        blank: false,
        source: Source::Program,
        point: None,
    });
    assert!(app.live.present.is_loaded());
    assert_eq!(app.live.present.slide_count(), 1);
    // No player yet, so the scene draws nothing in the current slot and
    // a black background whatever the theme says.
    let scene = app.live.scene((160, 90), Instant::now());
    assert!(scene.current.is_none());
    assert!(matches!(
        scene.background,
        sda_render::BackgroundState::Solid(c) if c == sda_core::theme::Rgba::BLACK
    ));
}

#[cfg(unix)]
#[test]
fn live_video_plays_on_go_and_pauses_on_blank() {
    use sda_media::{Player, State};
    use std::sync::Arc;
    let _env = env_lock();
    let fake = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-media/tests/fixtures/fake_ffmpeg.sh"
    ));
    // SAFETY: every test that touches env vars holds the env lock.
    unsafe { std::env::set_var("LUMEN_NO_AUDIO", "1") };
    unsafe { std::env::set_var("FAKE_FRAMES", "60") };
    let player =
        Arc::new(Player::open(&fake, std::path::Path::new("clip.mp4"), (320, 180)).unwrap());
    unsafe { std::env::remove_var("FAKE_FRAMES") };
    let mut app = app();
    let mut one = Presentation::default();
    one.load(
        "clip.mp4".into(),
        None,
        vec![SlideContent::Video("clip.mp4".into())],
        Source::Program,
    );
    app.live.go_deck(one, Some(player.clone()));
    assert_eq!(player.state(), State::Playing, "going live starts playback");
    assert!(
        app.live.animating(),
        "a playing video keeps the frame clock on"
    );
    // One slide. Next has nowhere to go and the player stays.
    let _ = app.update(Msg::LiveNext);
    assert!(Arc::ptr_eq(app.live.player.as_ref().unwrap(), &player));
    let _ = app.update(Msg::LiveBlank);
    assert_eq!(player.state(), State::Paused, "blank pauses the video");
    let _ = app.update(Msg::LiveBlank);
    assert_eq!(player.state(), State::Playing, "unblank resumes it");
    let _ = app.update(Msg::LiveStop);
    assert_eq!(player.state(), State::Paused);
    assert!(app.live.player.is_none());
}

#[test]
fn the_tabs_are_program_hymns_bible_themes_settings() {
    assert_eq!(
        Tab::ALL,
        [
            Tab::Program,
            Tab::Hymns,
            Tab::Bible,
            Tab::Themes,
            Tab::Settings
        ]
    );
    assert_eq!(Tab::Hymns.label(&App::for_test().core.strings), "Hymns");
}

#[test]
fn an_empty_program_starts_on_the_hymns_tab() {
    assert_eq!(App::for_test().tab, Tab::Hymns);
}

#[test]
fn a_dropped_file_opens_the_program_tab() {
    let mut app = app();
    let operator = app.operator;
    let _ = app.update(Msg::FileDropped(
        operator,
        std::path::PathBuf::from("a.jpg"),
    ));
    assert_eq!(app.tab, Tab::Program);
}

#[test]
fn settings_shows_the_downloader() {
    use sda_app::msg::settings::{Section, SettingsMsg};
    let mut app = app();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::Downloads)));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*s.settings_downloads).is_ok());
    assert!(ui.find(&*s.videos_fetch).is_ok(), "the downloader card");
    assert!(ui.find(&*s.downloads_empty).is_ok(), "the history card");
}

fn program_at(app: &App, w: f32, h: f32) -> Simulator<'_, Msg> {
    Simulator::with_size(Settings::default(), Size::new(w, h), app.view_operator())
}

#[test]
fn the_program_tab_shows_a_live_pane_in_a_wide_window() {
    let mut app = app();
    let _ = app.update(Msg::Tab(Tab::Program));
    let empty = app.core.strings.live_pane_empty.clone();
    assert!(program_at(&app, 1280.0, 800.0).find(empty.as_str()).is_ok());
    assert!(program_at(&app, 960.0, 640.0).find(empty.as_str()).is_err());
}

/// The first text equal to `want` that lies inside `area`.
fn text_inside(
    want: String,
    area: iced::Rectangle,
) -> impl FnMut(selector::Candidate<'_>) -> Option<iced::Rectangle> {
    move |c| match c {
        selector::Candidate::Text {
            content, bounds, ..
        } if content == want && area.contains(bounds.center()) => Some(bounds),
        _ => None,
    }
}

fn hymn_live_and_in_the_program() -> App {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::AddToProgram);
    let _ = app.update(Msg::Tab(Tab::Program));
    app
}

#[test]
fn the_live_pane_stops_saying_nothing_is_live_once_a_slide_is_live() {
    use sda_app::view::program::{LIVE_PANE_ID, LIVE_TEXT_ID};
    let mut app = app();
    let _ = app.update(Msg::Tab(Tab::Program));
    assert!(
        program_at(&app, 1280.0, 800.0)
            .find(selector::id(LIVE_TEXT_ID))
            .is_err()
    );
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let s = app.core.strings.clone();
    let mut ui = program_at(&app, 1280.0, 800.0);
    assert!(ui.find(s.live_pane_empty.as_str()).is_err());
    assert!(
        ui.find(s.projector_off_tag.as_str()).is_ok(),
        "no projector window is open in a test"
    );
    // The test app has no GPU, so the pane shows the title and the counter.
    let pane = ui.find(selector::id(LIVE_PANE_ID)).unwrap().bounds();
    let fallback = ui.find(selector::id(LIVE_TEXT_ID)).unwrap().bounds();
    assert!(pane.contains(fallback.center()));
    let p = &app.live.present;
    let counter = format!("{} / {}", p.index + 1, p.slide_count());
    assert!(
        ui.find(text_inside(p.title.clone(), fallback)).is_ok(),
        "the pane names the live hymn"
    );
    assert!(
        ui.find(text_inside(counter, fallback)).is_ok(),
        "the pane counts the slides"
    );
}

#[test]
fn the_narrow_program_tab_keeps_a_right_column_and_a_whole_preview() {
    use sda_app::view::program::{LIVE_PANE_ID, PREVIEW_ID, RIGHT_COLUMN_ID, UNDER_STAGE_ID};
    let app = hymn_live_and_in_the_program();
    let (w, h) = (960.0, 640.0);
    let mut ui = program_at(&app, w, h);
    assert!(
        ui.find(app.live.present.title.as_str()).is_ok(),
        "the strip names the live hymn"
    );
    let right = ui
        .find(selector::id(RIGHT_COLUMN_ID))
        .expect("the right column shows")
        .bounds();
    assert_eq!(right.width, 240.0);
    assert!(
        right.x + right.width <= w,
        "the right column is inside the window"
    );
    assert!(
        ui.find(selector::id(LIVE_PANE_ID)).is_err(),
        "no Live pane under 1128"
    );
    let preview = ui.find(selector::id(PREVIEW_ID)).unwrap().bounds();
    // 960 less the page padding, the deck, the right column and two gaps.
    assert!(
        preview.width >= 292.0 - 0.5,
        "the preview is {}",
        preview.width
    );
    assert!(preview.x + preview.width <= right.x);
    let under = ui
        .find(selector::id(UNDER_STAGE_ID))
        .expect("the thumbnails show")
        .bounds();
    assert!(preview.contains(under.center()));
    let go = app.core.strings.go_live.clone();
    assert!(
        ui.find(text_inside(go, preview)).is_ok(),
        "the Go Live button of the preview shows"
    );
}

#[test]
fn the_live_pane_shows_the_blank_chip_while_blank() {
    let mut app = app();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    let _ = app.update(Msg::Tab(Tab::Program));
    let chip = || selector::id(sda_app::view::program::LIVE_BLANK_ID);
    assert!(program_at(&app, 1280.0, 800.0).find(chip()).is_err());
    let _ = app.update(Msg::LiveBlank);
    assert!(program_at(&app, 1280.0, 800.0).find(chip()).is_ok());
}

#[test]
fn a_quit_starts_no_new_video_background() {
    use sda_app::msg::{BackgroundAsset, BgTarget};
    use sda_core::theme::{Background, Theme};
    use sda_render::FrameSource;
    let mut app = app();
    let theme = Theme {
        background: Background::Video {
            path: "/tmp/bg.mp4".into(),
        },
        ..Theme::default()
    };
    app.live.set_theme(theme.clone());
    let _ = app.update(Msg::BackgroundReady(
        BgTarget::Live,
        theme.background,
        Ok(BackgroundAsset::Video(FrameSource::new((16, 9)))),
    ));
    assert!(app.live.video.is_some());
    let _ = app.update(Msg::CloseRequested(app.operator));
    assert!(app.live.video.is_none(), "the quit released the decoder");
    // Pending means no worker was started for it, so no ffmpeg child.
    assert!(app.live.background_pending(), "a new decoder was started");
}
