use iced::widget::Id;
use iced_test::{Simulator, selector};
use sda_app::displays::Display;
use sda_app::msg::settings::{Section, SettingsMsg};
use sda_app::ui_theme::{self, AppTheme};
use sda_app::view::settings::preset_screen_id;
use sda_app::{App, Msg, Tab};
use sda_core::i18n::Language;
use sda_core::library::OutputPreset;

fn settings_app(section: Section) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(section)));
    app
}

fn drain(app: &mut App, msgs: &[Msg]) {
    for m in msgs.iter().cloned() {
        // Clicking Add folder would open a native dialog, so only apply the rest.
        if !matches!(m, Msg::Settings(SettingsMsg::AddFolder)) {
            let _ = app.update(m);
        }
    }
}

#[test]
fn add_folder_button_emits_message() {
    let mut app = settings_app(Section::Library);
    let label = app.core.strings.add_folder_button.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).expect("add folder button");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, &msgs);
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Settings(SettingsMsg::AddFolder))),
        "got {msgs:?}"
    );
}

#[test]
fn language_pick_updates_strings() {
    let mut app = settings_app(Section::General);
    let _ = app.update(Msg::Settings(SettingsMsg::Language(Language::It)));
    assert_eq!(app.core.strings.tab_settings, "Impostazioni");
    assert_eq!(app.core.cfg.language.as_deref(), Some("it"));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Impostazioni").is_ok());
}

#[test]
fn app_theme_pick_applies_and_persists() {
    let mut app = settings_app(Section::Appearance);
    let mut ui = Simulator::new(app.view_operator());
    ui.click("Ember").expect("ember theme row");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, &msgs);
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Settings(SettingsMsg::AppTheme(AppTheme::Ember)))),
        "got {msgs:?}"
    );
    assert_eq!(app.core.cfg.app_theme.as_deref(), Some("ember"));
    assert_eq!(ui_theme::app_theme(), AppTheme::Ember);
    assert_eq!(ui_theme::theme().to_string(), "Ember");
    let _ = app.update(Msg::Settings(SettingsMsg::AppTheme(AppTheme::Lumen)));
}

#[test]
fn app_theme_code_round_trips() {
    for t in AppTheme::ALL {
        assert_eq!(AppTheme::from_code(Some(t.code())), t);
    }
    assert_eq!(AppTheme::from_code(None), AppTheme::Lumen);
    assert_eq!(AppTheme::from_code(Some("neon")), AppTheme::Lumen);
}

#[test]
fn section_buttons_switch_sections() {
    let mut app = settings_app(Section::General);
    let label = app.core.strings.settings_about.clone();
    let mut ui = Simulator::new(app.view_operator());
    ui.click(&*label).expect("about section button");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    drain(&mut app, &msgs);
    assert_eq!(app.settings.section, Section::About);
    let version = format!(
        "{}{}",
        app.core.strings.version_prefix,
        env!("CARGO_PKG_VERSION")
    );
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*version).is_ok(), "about shows the version");
}

#[test]
fn folder_add_remove_and_enable_persist_in_config() {
    let mut app = settings_app(Section::Library);
    let dir = tempfile::tempdir().unwrap();
    let _ = app.update(Msg::Settings(SettingsMsg::FolderPicked(Some(
        dir.path().to_path_buf(),
    ))));
    assert_eq!(app.core.cfg.libraries.len(), 1);
    let path = app.core.cfg.libraries[0].path.clone();
    assert!(app.core.cfg.libraries[0].enabled);
    let _ = app.update(Msg::Settings(SettingsMsg::EnableFolder(
        path.clone(),
        false,
    )));
    assert!(!app.core.cfg.libraries[0].enabled);
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(
            ui.find(&*app.core.strings.remove).is_ok(),
            "row shows Remove"
        );
    }
    let _ = app.update(Msg::Settings(SettingsMsg::RemoveFolder(path)));
    assert!(app.core.cfg.libraries.is_empty());
    let mut ui = Simulator::new(app.view_operator());
    assert!(
        ui.find(&*app.core.strings.user_libraries_description)
            .is_ok(),
        "empty state shows the description"
    );
}

#[test]
fn display_and_presenting_messages_update_config() {
    let mut app = settings_app(Section::Display);
    let _ = app.update(Msg::Settings(SettingsMsg::DefaultDisplay(0)));
    assert_eq!(app.core.cfg.output_display, Some(0));
    assert_eq!(app.projector_display, Some(0));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::Presenting)));
    let _ = app.update(Msg::Settings(SettingsMsg::BibleDefault("en_kjv".into())));
    assert_eq!(app.core.cfg.bible_version.as_deref(), Some("en_kjv"));
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(&*app.core.strings.converter_missing).is_ok());
    assert!(ui.find(&*app.core.strings.detect_again).is_ok());
}

#[test]
fn installed_bibles_lists_json_codes_without_the_index() {
    use sda_app::state::settings::installed_bibles;
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "index.json",
        "ro_cornilescu.json",
        "en_kjv.json",
        "en_kjv.etag",
    ] {
        std::fs::write(dir.path().join(name), "{}").unwrap();
    }
    assert_eq!(
        installed_bibles(dir.path()),
        vec!["en_kjv", "ro_cornilescu"]
    );
    assert!(installed_bibles(&dir.path().join("missing")).is_empty());
}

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

fn shown_on(app: &App) -> Vec<usize> {
    app.projectors.iter().map(|(_, d)| *d).collect()
}

fn display_app() -> App {
    let mut app = settings_app(Section::Display);
    app.gpu_ok = true;
    let _ = app.update(Msg::DisplaysListed(three_displays()));
    app
}

fn s(m: SettingsMsg) -> Msg {
    Msg::Settings(m)
}

#[test]
fn the_presets_group_hides_until_a_third_display_or_a_preset() {
    let mut app = settings_app(Section::Display);
    let _ = app.update(Msg::DisplaysListed(two_displays()));
    let new = app.core.strings.preset_new.clone();
    assert!(Simulator::new(app.view_operator()).find(&*new).is_err());

    let _ = app.update(Msg::DisplaysListed(three_displays()));
    assert!(Simulator::new(app.view_operator()).find(&*new).is_ok());

    let _ = app.update(s(SettingsMsg::PresetAdd));
    let _ = app.update(Msg::DisplaysListed(two_displays()));
    assert!(Simulator::new(app.view_operator()).find(&*new).is_ok());
}

#[test]
fn preset_edits_reach_the_config() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    assert_eq!(
        app.core.cfg.output_presets[0].name,
        app.core.strings.preset_new
    );
    assert!(app.core.cfg.output_presets[0].screens.is_empty());

    let _ = app.update(s(SettingsMsg::PresetName(0, "Both".into())));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 2)));
    let p = &app.core.cfg.output_presets[0];
    assert_eq!(p.name, "Both");
    assert_eq!(
        p.screens,
        vec![app.displays[1].screen_ref(), app.displays[2].screen_ref()]
    );

    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(
        app.core.cfg.output_presets[0].screens,
        vec![app.displays[2].screen_ref()]
    );
}

#[test]
fn a_toggle_keeps_a_missing_screen_of_the_preset() {
    let mut app = display_app();
    let gone = sda_core::library::ScreenRef {
        name: "Epson".into(),
        rect: (0, 0, 1280, 800),
    };
    app.core.cfg.output_presets = vec![OutputPreset {
        name: "Hall".into(),
        screens: vec![gone.clone()],
    }];
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(app.core.cfg.output_presets[0].screens, vec![gone]);
    let missing = app.core.strings.preset_missing.clone();
    assert!(Simulator::new(app.view_operator()).find(&*missing).is_ok());
}

#[test]
fn a_removed_preset_keeps_the_active_index_on_the_same_preset() {
    let mut app = display_app();
    for name in ["A", "B", "C"] {
        app.core.cfg.output_presets.push(OutputPreset {
            name: name.into(),
            screens: vec![],
        });
    }
    app.core.cfg.output_preset = Some(2);
    let _ = app.update(s(SettingsMsg::PresetRemove(0)));
    assert_eq!(app.core.cfg.output_preset, Some(1));
    assert_eq!(app.core.cfg.output_presets[1].name, "C");
    let _ = app.update(s(SettingsMsg::PresetRemove(1)));
    assert_eq!(app.core.cfg.output_preset, None);
    let _ = app.update(s(SettingsMsg::PresetRemove(7)));
    assert_eq!(
        app.core.cfg.output_presets.len(),
        1,
        "a stale index does nothing"
    );
}

#[test]
fn an_edit_of_the_live_preset_moves_the_windows() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    let _ = app.update(Msg::ProjectorPreset(0));
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1]);
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 2)));
    assert_eq!(shown_on(&app), vec![1, 2]);
    let _ = app.update(s(SettingsMsg::PresetScreen(0, 1)));
    assert_eq!(shown_on(&app), vec![2]);
}

#[test]
fn a_click_on_a_screen_button_toggles_that_display() {
    let mut app = display_app();
    let _ = app.update(s(SettingsMsg::PresetAdd));
    let msgs: Vec<Msg> = {
        let mut ui = Simulator::new(app.view_operator());
        ui.click(selector::id(Id::from(preset_screen_id(0, 2))))
            .expect("screen button");
        ui.into_messages().collect()
    };
    drain(&mut app, &msgs);
    assert_eq!(
        app.core.cfg.output_presets[0].screens,
        vec![app.displays[2].screen_ref()]
    );
}

#[test]
fn a_default_display_pick_moves_the_open_window() {
    let mut app = display_app();
    let _ = app.update(Msg::ProjectorToggle);
    assert_eq!(shown_on(&app), vec![1]);
    let _ = app.update(s(SettingsMsg::DefaultDisplay(2)));
    assert_eq!(shown_on(&app), vec![2]);
}
