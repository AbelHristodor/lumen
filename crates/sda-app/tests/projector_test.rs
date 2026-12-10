use iced::{event, keyboard, window};
use sda_app::displays::Display;
use sda_app::state::projector::{self, Target};
use sda_app::{App, Msg, Tab};
use sda_core::library::{OutputPreset, ScreenRef};
use std::time::{Duration, Instant};

fn two_displays() -> Vec<Display> {
    vec![
        Display {
            index: 0,
            name: "Built in".into(),
            label: "Display 1 · 1440x900".into(),
            rect: (0, 0, 1440, 900),
            scale: 2.0,
            is_primary: true,
        },
        Display {
            index: 1,
            name: "BenQ".into(),
            label: "Display 2 1920x1080".into(),
            rect: (1440, 0, 1920, 1080),
            scale: 1.0,
            is_primary: false,
        },
    ]
}

fn app() -> App {
    let mut app = App::for_test();
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(two_displays()));
    app
}

#[test]
fn toggle_without_a_gpu_does_nothing() {
    let mut app = app();
    app.gpu_ok = false;
    let _ = app.update(Msg::ProjectorToggle);
    assert!(app.projectors.is_empty());
}

#[test]
fn displays_listed_picks_the_second_screen() {
    let app = app();
    assert_eq!(app.displays.len(), 2);
    assert_eq!(app.projector_display, Some(1));
}

#[test]
fn toggle_opens_the_projector_and_the_close_event_clears_it() {
    let mut app = app();
    let _ = app.update(Msg::ProjectorToggle);
    let id = app.projectors[0].0;
    assert_ne!(id, app.operator);
    assert_eq!(app.core.cfg.output_display, Some(1));
    assert_eq!(app.title(id), "Lumen Projector");

    let _ = app.update(Msg::ProjectorClosed(id));
    assert!(app.projectors.is_empty());
}

#[test]
fn toggle_closes_an_open_projector() {
    let mut app = app();
    let _ = app.update(Msg::ProjectorToggle);
    assert!(!app.projectors.is_empty());
    let _ = app.update(Msg::ProjectorToggle);
    assert!(app.projectors.is_empty());
}

#[test]
fn toggle_without_a_display_does_nothing() {
    let mut app = App::for_test();
    app.displays.clear();
    app.projector_display = None;
    let _ = app.update(Msg::ProjectorToggle);
    assert!(app.projectors.is_empty());
}

#[test]
fn stop_closes_the_projector() {
    let mut app = app();
    let _ = app.update(Msg::ProjectorToggle);
    let _ = app.update(Msg::LiveStop);
    assert!(app.projectors.is_empty());
}

#[test]
fn escape_clears_and_cmd_period_stops() {
    let key = |k: keyboard::Key, m: keyboard::Modifiers| {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: k.clone(),
            modified_key: k,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: m,
            text: None,
            repeat: false,
        })
    };
    let esc = key(
        keyboard::Key::Named(keyboard::key::Named::Escape),
        keyboard::Modifiers::default(),
    );
    assert!(matches!(
        sda_app::shortcuts::filter(
            esc,
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Hymns,
            None
        ),
        Some(Msg::Clear)
    ));
    let stop = key(
        keyboard::Key::Character(".".into()),
        keyboard::Modifiers::COMMAND,
    );
    assert!(matches!(
        sda_app::shortcuts::filter(
            stop,
            event::Status::Ignored,
            window::Id::unique(),
            Tab::Bible,
            None
        ),
        Some(Msg::LiveStop)
    ));
}

#[test]
fn identify_opens_one_window_per_display_then_closes_them() {
    let mut app = app();
    let _ = app.update(Msg::Identify);
    assert_eq!(app.identify.len(), 2);
    assert_ne!(app.identify[0], app.identify[1]);
    assert!(!app.identify.contains(&app.operator));

    let first = app.identify[0];
    let _ = app.update(Msg::ProjectorClosed(first));
    assert_eq!(app.identify.len(), 1, "a closed identify window drops out");

    let stale = app.identify_seq - 1;
    let _ = app.update(Msg::IdentifyDone(stale));
    assert_eq!(
        app.identify.len(),
        1,
        "an old timer does not close new windows"
    );
    let _ = app.update(Msg::IdentifyDone(app.identify_seq));
    assert!(app.identify.is_empty());
}

#[test]
fn identify_twice_does_not_stack_windows() {
    let mut app = app();
    let _ = app.update(Msg::Identify);
    let _ = app.update(Msg::Identify);
    assert_eq!(app.identify.len(), 2);
}

#[test]
fn tick_stores_the_clock_and_settles_the_transition() {
    let mut app = app();
    let _ = app.update(Msg::GoLive);
    assert!(app.live.present.is_loaded());
    let _ = app.update(Msg::LiveNext);
    assert!(app.live.started.is_some());

    let now = Instant::now();
    let _ = app.update(Msg::Tick(now));
    assert_eq!(app.now, now);
    assert!(app.live.started.is_some(), "mid transition stays running");

    let later = now + Duration::from_millis(app.live.theme.transition.duration_ms as u64 + 50);
    let _ = app.update(Msg::Tick(later));
    assert_eq!(app.now, later);
    assert!(app.live.started.is_none(), "a finished transition settles");
    assert!(app.live.outgoing.is_none());
}

#[test]
fn blank_and_stop_do_not_start_a_transition_when_nothing_is_loaded() {
    let mut app = App::for_test();
    let _ = app.update(Msg::LiveBlank);
    assert!(app.live.started.is_none());
    let _ = app.update(Msg::LiveStop);
    assert!(app.live.started.is_none());
}

fn three_displays() -> Vec<Display> {
    let mut d = two_displays();
    d.push(Display {
        index: 2,
        name: "BenQ".into(),
        label: "Display 3 · 1920x1080".into(),
        rect: (3360, 0, 1920, 1080),
        scale: 1.0,
        is_primary: false,
    });
    d
}

/// Three displays and an active preset Both with displays 2 and 3.
fn preset_app() -> App {
    let mut app = App::for_test();
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(three_displays()));
    app.core.cfg.output_presets = vec![OutputPreset {
        name: "Both".into(),
        screens: vec![app.displays[1].screen_ref(), app.displays[2].screen_ref()],
    }];
    app.core.cfg.output_preset = Some(0);
    app
}

fn shown_on(app: &App) -> Vec<usize> {
    app.projectors.iter().map(|(_, d)| *d).collect()
}

fn epson() -> ScreenRef {
    ScreenRef {
        name: "Epson".into(),
        rect: (0, 0, 1280, 800),
    }
}

#[test]
fn a_preset_opens_one_window_per_screen() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1, 2]);
    assert_ne!(app.projectors[0].0, app.projectors[1].0);
    for (id, _) in &app.projectors {
        assert_eq!(app.title(*id), "Lumen Projector");
    }
    assert_eq!(
        app.core.cfg.output_display,
        Some(1),
        "the single choice is kept"
    );
}

#[test]
fn a_window_the_os_closed_leaves_the_others_open() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let first = app.projectors[0].0;
    let _ = app.update(Msg::ProjectorClosed(first));
    assert_eq!(shown_on(&app), vec![2]);
    let _ = app.update(Msg::ProjectorToggle);
    assert!(app.projectors.is_empty(), "toggle closes what is left");
}

#[test]
fn a_new_pick_while_live_keeps_the_window_both_picks_share() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let keep = app.projectors[0];
    let _ = app.update(Msg::ProjectorDisplay(1));
    assert_eq!(app.projectors, vec![keep]);
    assert_eq!(app.core.cfg.output_preset, None);
    let _ = app.update(Msg::ProjectorPreset(0));
    assert_eq!(shown_on(&app), vec![1, 2]);
    assert!(app.projectors.contains(&keep), "display 2 never closed");
}

#[test]
fn a_pick_while_off_opens_nothing() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorDisplay(2));
    let _ = app.update(Msg::ProjectorPreset(0));
    assert!(app.projectors.is_empty());
}

#[test]
fn a_preset_skips_missing_screens_and_falls_back_when_all_are_missing() {
    let mut app = preset_app();
    app.core.cfg.output_presets[0].screens.push(epson());
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1, 2]);
    let _ = app.update(Msg::ProjectorToggle);

    app.core.cfg.output_presets[0].screens = vec![epson()];
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1], "the single display choice");
    assert_eq!(
        app.core.cfg.output_preset,
        Some(0),
        "the preset stays saved"
    );
}

#[test]
fn stop_closes_every_window() {
    let mut app = preset_app();
    let _ = app.update(Msg::ProjectorToggle);
    let _ = app.update(Msg::LiveStop);
    assert!(app.projectors.is_empty());
}

#[test]
fn video_size_is_the_largest_output() {
    let mut app = preset_app();
    app.displays[2].rect = (3360, 0, 3840, 2160);
    app.core.cfg.output_presets[0].screens[1] = app.displays[2].screen_ref();
    assert_eq!(sda_app::state::program::projector_size(&app), (3840, 2160));
}

#[test]
fn the_pick_list_holds_every_display_then_the_presets_that_can_show() {
    let mut app = preset_app();
    let half = vec![app.displays[2].screen_ref(), epson()];
    app.core.cfg.output_presets.push(OutputPreset {
        name: "Gone".into(),
        screens: vec![epson()],
    });
    app.core.cfg.output_presets.push(OutputPreset {
        name: "Half".into(),
        screens: half,
    });
    let t = projector::targets(&app);
    assert_eq!(t.len(), 5);
    assert_eq!(t[2], Target::Screen(2, "Display 3 · 1920x1080".into()));
    assert_eq!(t[3], Target::Preset(0, "Both · 2/2".into()));
    assert_eq!(t[4], Target::Preset(2, "Half · 1/2".into()));
    assert_eq!(t[4].to_string(), "Half · 1/2");
}

#[test]
fn the_selected_pick_is_the_preset_or_the_display_it_fell_back_to() {
    let mut app = preset_app();
    let active = projector::active_target(&app).unwrap();
    assert_eq!(active, Target::Preset(0, "Both · 2/2".into()));
    assert!(projector::targets(&app).contains(&active));

    app.core.cfg.output_presets[0].screens = vec![epson()];
    assert!(matches!(
        projector::active_target(&app),
        Some(Target::Screen(1, _))
    ));
    app.core.cfg.output_preset = None;
    assert!(matches!(
        projector::active_target(&app),
        Some(Target::Screen(1, _))
    ));
}

#[test]
fn two_displays_and_no_preset_list_two_displays() {
    let app = app();
    assert_eq!(projector::targets(&app).len(), 2);
}
