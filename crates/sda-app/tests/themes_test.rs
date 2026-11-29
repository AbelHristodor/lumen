use iced::widget::Id;
use iced::{Settings, Size};
use iced_test::Simulator;
use sda_app::msg::themes::Sample;
use sda_app::msg::themes::{BgKind, ColorField, DraftEdit, ThemesMsg};
use sda_app::state::themes::{COLOR_INHERIT_ID, PICKER_SURFACE_ID, SCENE_COLOR_IDS, sorted_themes};
use sda_app::{App, Msg, Tab};
use sda_core::theme::VAlign;
use sda_core::theme::{Background, Prop, Rgba, SceneKind, Theme, TransitionKind};
use std::time::{Duration, Instant};

fn themes_app() -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Themes));
    app
}

fn send(app: &mut App, m: ThemesMsg) {
    let _ = app.update(Msg::Themes(m));
}

/// A tall simulator so the whole form is visible without scrolling.
fn tall(app: &App) -> Simulator<'_, Msg> {
    Simulator::with_size(
        Settings::default(),
        Size::new(1400.0, 3000.0),
        app.view_operator(),
    )
}

#[test]
fn inherit_checkbox_flips_prop() {
    let mut app = themes_app();
    assert_eq!(app.themes.draft.text.color, Prop::Inherit);
    {
        let mut ui = tall(&app);
        ui.click(Id::new(COLOR_INHERIT_ID)).unwrap();
        for m in ui.into_messages() {
            let _ = app.update(m);
        }
    }
    assert!(matches!(app.themes.draft.text.color, Prop::Set(_)));
    {
        let mut ui = tall(&app);
        ui.click(Id::new(COLOR_INHERIT_ID)).unwrap();
        for m in ui.into_messages() {
            let _ = app.update(m);
        }
    }
    assert_eq!(app.themes.draft.text.color, Prop::Inherit);
}

#[test]
fn save_persists_theme_file() {
    let dir = tempfile::tempdir().unwrap();
    let themes_dir = dir.path().join("themes");
    let mut app = App::for_test_with_dirs(themes_dir.clone());
    let _ = app.update(Msg::Tab(Tab::Themes));
    send(&mut app, ThemesMsg::New);
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("Blue".into())));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Gradient)),
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::TransitionKind(TransitionKind::Slide(
            sda_core::theme::Direction::Left,
        ))),
    );
    send(&mut app, ThemesMsg::Save);
    let path = themes_dir.join("Blue.json");
    assert!(path.exists(), "theme file written");
    let saved = Theme::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(matches!(saved.background, Background::Gradient { .. }));
    assert_eq!(
        saved.transition.kind,
        TransitionKind::Slide(sda_core::theme::Direction::Left)
    );
    assert!(app.core.themes.iter().any(|t| t.name == "Blue"));
    assert_eq!(app.themes.draft.name, "Blue");
    // Renaming on save removes the old file.
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("Navy".into())));
    send(&mut app, ThemesMsg::Save);
    assert!(themes_dir.join("Navy.json").exists());
    assert!(!themes_dir.join("Blue.json").exists());
}

#[test]
fn new_and_duplicate_create_saved_themes() {
    let mut app = themes_app();
    let before = app.core.themes.len();
    send(&mut app, ThemesMsg::New);
    assert_eq!(app.core.themes.len(), before + 1);
    assert_ne!(app.themes.draft.name, "Default");
    let first = app.themes.draft.name.clone();
    send(&mut app, ThemesMsg::Duplicate);
    assert_eq!(app.core.themes.len(), before + 2);
    assert_ne!(app.themes.draft.name, first);
    assert!(
        app.core
            .paths
            .themes_dir
            .join(format!("{first}.json"))
            .exists(),
        "new theme is on disk"
    );
}

#[test]
fn delete_refuses_default_and_removes_others() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Select(0));
    assert!(app.themes.draft.is_builtin_default());
    send(&mut app, ThemesMsg::Delete);
    assert!(app.core.themes.iter().any(|t| t.is_builtin_default()));
    send(&mut app, ThemesMsg::New);
    let name = app.themes.draft.name.clone();
    send(&mut app, ThemesMsg::SetActive(name.clone()));
    assert_eq!(app.core.active_theme.name, name);
    send(&mut app, ThemesMsg::Delete);
    assert!(!app.core.themes.iter().any(|t| t.name == name));
    assert!(app.themes.draft.is_builtin_default());
    assert_eq!(app.core.active_theme.name, "Default", "active falls back");
    assert_eq!(app.live.theme.name, "Default");
}

#[test]
fn favorites_sort_first() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::New);
    let name = app.themes.draft.name.clone();
    assert_eq!(sorted_themes(&app.core)[0].name, "Default");
    send(&mut app, ThemesMsg::Favorite(true));
    let sorted = sorted_themes(&app.core);
    assert_eq!(sorted[0].name, name);
    assert!(sorted[0].favorite);
    assert_eq!(app.themes.draft_index, 0);
    send(&mut app, ThemesMsg::Favorite(false));
    assert_eq!(sorted_themes(&app.core)[0].name, "Default");
}

#[test]
fn hex_input_applies_only_valid_colors() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::ColorInherit(false)));
    send(&mut app, ThemesMsg::Hex(ColorField::Text, "#FF0000".into()));
    assert_eq!(
        app.themes.draft.text.color,
        Prop::Set(Rgba::new(255, 0, 0, 255))
    );
    send(&mut app, ThemesMsg::Hex(ColorField::Text, "#FF00".into()));
    assert_eq!(
        app.themes.draft.text.color,
        Prop::Set(Rgba::new(255, 0, 0, 255))
    );
    assert_eq!(
        app.themes.hex_edit,
        Some((ColorField::Text, "#FF00".to_string()))
    );
}

#[test]
fn tick_loops_the_preview_while_on_the_tab() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Select(0));
    assert!(app.themes.ticking, "a themes message starts the loop");
    let flip = app.themes.preview_flip;
    app.themes.preview_started = Instant::now() - Duration::from_secs(4);
    send(&mut app, ThemesMsg::Tick);
    assert_ne!(app.themes.preview_flip, flip);
    assert!(app.themes.preview.present.is_loaded());
    let _ = app.update(Msg::Tab(Tab::Present));
    send(&mut app, ThemesMsg::Tick);
    assert!(!app.themes.ticking, "the loop stops off the tab");
}

#[test]
fn draft_edits_change_the_background_and_transition() {
    let mut app = themes_app();
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Particles)),
    );
    assert!(matches!(
        app.themes.draft.background,
        Background::Particles { .. }
    ));
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgParticleCount(300)));
    assert!(matches!(
        app.themes.draft.background,
        Background::Particles { count: 300, .. }
    ));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Gradient)),
    );
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgAngle(90.0)));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgStop(1, Rgba::new(1, 2, 3, 255))),
    );
    match &app.themes.draft.background {
        Background::Gradient { stops, angle, .. } => {
            assert_eq!(*angle, 90.0);
            assert_eq!(stops[1].1, Rgba::new(1, 2, 3, 255));
        }
        other => panic!("expected a gradient, got {other:?}"),
    }
    send(&mut app, ThemesMsg::Draft(DraftEdit::Duration(900)));
    assert_eq!(app.themes.draft.transition.duration_ms, 900);
    assert_eq!(app.themes.preview.theme, app.themes.draft);
}

#[test]
fn save_refuses_rename_onto_another_theme() {
    let dir = tempfile::tempdir().unwrap();
    let themes_dir = dir.path().join("themes");
    let mut app = App::for_test_with_dirs(themes_dir.clone());
    let _ = app.update(Msg::Tab(Tab::Themes));
    send(&mut app, ThemesMsg::New);
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("A".into())));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Gradient)),
    );
    send(&mut app, ThemesMsg::Save);
    let path = themes_dir.join("A.json");
    let first = std::fs::read_to_string(&path).unwrap();

    send(&mut app, ThemesMsg::New);
    assert_ne!(app.themes.draft.name, "A");
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("A".into())));
    send(&mut app, ThemesMsg::Save);
    assert!(app.themes.error.is_some(), "rename onto A is refused");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    assert_eq!(app.core.themes.iter().filter(|t| t.name == "A").count(), 1);

    // Two names that differ only in a character the file stem replaces.
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("A/B".into())));
    send(&mut app, ThemesMsg::Save);
    let shared = themes_dir.join("A_B.json");
    let second = std::fs::read_to_string(&shared).unwrap();
    send(&mut app, ThemesMsg::New);
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("A?B".into())));
    send(&mut app, ThemesMsg::Save);
    assert!(app.themes.error.is_some(), "same file stem is refused");
    assert_eq!(std::fs::read_to_string(&shared).unwrap(), second);
    assert!(!app.core.themes.iter().any(|t| t.name == "A?B"));
}

#[test]
fn inherit_toggle_restores_last_set_value() {
    let mut app = themes_app();
    let red = Rgba::new(255, 0, 0, 255);
    send(&mut app, ThemesMsg::Draft(DraftEdit::ColorInherit(false)));
    send(&mut app, ThemesMsg::Hex(ColorField::Text, "#FF0000".into()));
    assert_eq!(app.themes.draft.text.color, Prop::Set(red));
    send(&mut app, ThemesMsg::Draft(DraftEdit::ColorInherit(true)));
    assert_eq!(app.themes.draft.text.color, Prop::Inherit);
    assert_eq!(app.themes.hex_edit, None, "inherit clears the hex text");
    send(&mut app, ThemesMsg::Draft(DraftEdit::ColorInherit(false)));
    assert_eq!(app.themes.draft.text.color, Prop::Set(red));
    send(&mut app, ThemesMsg::Hex(ColorField::BgSolid, "#12".into()));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Gradient)),
    );
    assert_eq!(app.themes.hex_edit, None, "kind change clears the hex text");
}

#[test]
fn thumbnail_clock_does_not_reset_on_flip() {
    let mut app = themes_app();
    let before = app.themes.clock;
    app.themes.preview_started = Instant::now() - Duration::from_secs(4);
    send(&mut app, ThemesMsg::Tick);
    assert_eq!(app.themes.clock, before);
}

#[test]
fn themes_tab_renders_list_and_form() {
    let app = themes_app();
    let s = &app.core.strings;
    let mut ui = tall(&app);
    assert!(ui.find(&*s.theme_new).is_ok());
    assert!(ui.find(&*s.theme_save).is_ok());
    assert!(ui.find(&*s.theme_background.to_uppercase()).is_ok());
    assert!(ui.find(&*s.theme_transition.to_uppercase()).is_ok());
    assert!(ui.find("Default").is_ok());
}

#[test]
fn save_enables_only_when_the_draft_changed() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Duplicate);
    assert!(!app.themes.draft.is_builtin_default());
    let save = app.core.strings.theme_save.clone();
    {
        let mut ui = tall(&app);
        ui.click(&*save).unwrap();
        assert_eq!(
            ui.into_messages().count(),
            0,
            "an unchanged draft has nothing to save"
        );
    }
    send(&mut app, ThemesMsg::Draft(DraftEdit::Footer(false)));
    let mut ui = tall(&app);
    ui.click(&*save).unwrap();
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Themes(ThemesMsg::Save))),
        "a changed draft can be saved"
    );
}

#[test]
fn inherit_rows_show_the_file_value_and_previews_follow_the_hymn() {
    let mut app = themes_app();
    let _ = app.update(Msg::Search("150".into()));
    let hymn = sda_app::state::present::selected_hymn(&app)
        .map(|(_, h)| h.clone())
        .expect("hymn 150 selected");
    let run = hymn.slides[0].boxes[0].paragraphs[0].runs[0].clone();
    let font = run.font.clone().expect("fixture carries a font");
    send(&mut app, ThemesMsg::Draft(DraftEdit::Footer(true)));
    {
        let mut ui = tall(&app);
        assert!(ui.find(&*format!("·  {font}")).is_ok());
    }
    let (content, title, _) = sda_app::state::themes::sample(&app);
    assert_eq!(title, sda_app::state::present::title_of(&hymn));
    assert!(matches!(
        content,
        sda_core::resolve::SlideContent::Styled(_)
    ));
    assert_eq!(
        app.themes.preview.present.source,
        sda_core::present::Source::Hymn(hymn.path.clone()),
        "the Themes preview plays the selected hymn"
    );

    let _ = app.update(Msg::Search("zzzz-no-such-hymn".into()));
    send(&mut app, ThemesMsg::Draft(DraftEdit::Footer(false)));
    let (_, title, key) = sda_app::state::themes::sample(&app);
    assert_eq!(title, app.core.strings.theme_preview_sample);
    assert!(key.1.is_none());
    assert_eq!(
        app.themes.preview.present.source,
        sda_core::present::Source::None
    );
}

#[test]
fn opening_themes_resyncs_the_preview_with_the_hymn_picked_in_present() {
    let mut app = themes_app();
    let _ = app.update(Msg::Tab(Tab::Present));
    let _ = app.update(Msg::Search("150".into()));
    let hymn = sda_app::state::present::selected_hymn(&app)
        .map(|(_, h)| h.clone())
        .expect("hymn 150 selected");
    let _ = app.update(Msg::PreviewSlide(1));
    assert_ne!(
        app.themes.preview.present.title,
        sda_app::state::present::title_of(&hymn),
        "nothing on the Themes tab ran yet"
    );

    let _ = app.update(Msg::Tab(Tab::Themes));
    assert_eq!(
        app.themes.preview.present.title,
        sda_app::state::present::title_of(&hymn)
    );
    assert_eq!(app.themes.preview.present.index, 1);
    let default_key = app.core.themes[0].cache_key();
    let thumb = app.themes.thumbs.get(&default_key).cloned().unwrap();

    let _ = app.update(Msg::Tab(Tab::Present));
    let _ = app.update(Msg::PreviewSlide(0));
    let _ = app.update(Msg::Tab(Tab::Themes));
    assert_eq!(app.themes.preview.present.index, 0);
    let again = app.themes.thumbs.get(&default_key).cloned().unwrap();
    assert!(
        !std::sync::Arc::ptr_eq(&thumb, &again),
        "a new preview slide rebuilds the thumbnails"
    );
}

#[test]
fn favorite_saves_only_the_flag_and_keeps_the_draft_edits() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::New);
    let name = app.themes.draft.name.clone();
    send(&mut app, ThemesMsg::Draft(DraftEdit::Footer(false)));
    send(&mut app, ThemesMsg::Favorite(true));
    assert!(app.themes.draft.favorite);
    assert!(
        !app.themes.draft.footer,
        "the unsaved edit stays in the form"
    );
    let saved = app.core.theme_named(&name).expect("saved theme");
    assert!(saved.favorite);
    assert!(saved.footer, "the unsaved edit was not written");
    assert_eq!(sorted_themes(&app.core)[0].name, name);
}

#[test]
fn reference_edits_target_the_reference_style() {
    let mut app = themes_app();
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::Reference(Box::new(DraftEdit::Color(Rgba::new(
            9, 8, 7, 255,
        ))))),
    );
    assert_eq!(
        app.themes.draft.reference.color,
        Prop::Set(Rgba::new(9, 8, 7, 255))
    );
    assert_eq!(
        app.themes.draft.text.color,
        Prop::Inherit,
        "verse text untouched"
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::Reference(Box::new(DraftEdit::VAlign(
            VAlign::Top,
        )))),
    );
    assert_eq!(app.themes.draft.reference.v_align, VAlign::Top);
}

#[test]
fn verse_edits_flip_the_preview_sample_to_bible() {
    let mut app = themes_app();
    assert_eq!(app.themes.sample, Sample::Hymn);
    send(&mut app, ThemesMsg::Draft(DraftEdit::MinSize(30.0)));
    assert_eq!(app.themes.sample, Sample::Bible);
    assert!(matches!(
        app.themes.preview.present.slides.first(),
        Some(sda_core::resolve::SlideContent::Verses { .. })
    ));
    send(&mut app, ThemesMsg::Sample(Sample::Hymn));
    assert_eq!(app.themes.sample, Sample::Hymn);
    assert!(matches!(
        app.themes.preview.present.slides.first(),
        Some(sda_core::resolve::SlideContent::Styled(_))
    ));
}

#[test]
fn reference_section_shows_in_the_form() {
    let app = themes_app();
    let mut ui = tall(&app);
    // Section headings render uppercased by `section_label`.
    assert!(ui.find("REFERENCE").is_ok());
    assert!(ui.find("Smallest text size").is_ok());
    assert!(ui.find("Per slide").is_err());
}

#[test]
fn reference_stash_does_not_leak_between_themes() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::New);
    let theme_a = app.themes.draft.name.clone();
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::Reference(Box::new(DraftEdit::Color(Rgba::new(
            9, 8, 7, 255,
        ))))),
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::Reference(Box::new(DraftEdit::ColorInherit(
            true,
        )))),
    );
    assert_eq!(app.themes.draft.reference.color, Prop::Inherit);
    send(&mut app, ThemesMsg::Select(0));
    assert_ne!(
        app.themes.draft.name, theme_a,
        "a different draft is loaded"
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::Reference(Box::new(DraftEdit::ColorInherit(
            false,
        )))),
    );
    assert_eq!(
        app.themes.draft.reference.color,
        Prop::Set(Rgba::WHITE),
        "fallback, not theme A's color"
    );
}

#[test]
fn scene_edits_change_the_draft() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    // The Default theme is solid black, so the Silk starts on black.
    assert!(matches!(
        app.themes.draft.background,
        Background::Scene {
            kind: SceneKind::Silk,
            colors: [Rgba::BLACK, ..],
            ..
        }
    ));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneColor(1, Rgba::new(1, 2, 3, 255))),
    );
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneKind(SceneKind::Rays)),
    );
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgSceneSpeed(0.5)));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneIntensity(0.25)),
    );
    match &app.themes.draft.background {
        Background::Scene {
            kind,
            colors,
            speed,
            intensity,
        } => {
            assert_eq!(*kind, SceneKind::Rays);
            // A new scene type keeps the colors.
            assert_eq!(colors[1], Rgba::new(1, 2, 3, 255));
            assert_eq!(*speed, 0.5);
            assert_eq!(*intensity, 0.25);
        }
        other => panic!("expected a scene, got {other:?}"),
    }
    assert_eq!(app.themes.preview.theme, app.themes.draft);
}

#[test]
fn a_hex_edit_reaches_a_scene_slot() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    send(
        &mut app,
        ThemesMsg::Hex(ColorField::BgScene(2), "#010203".into()),
    );
    assert!(matches!(
        &app.themes.draft.background,
        Background::Scene { colors, .. } if colors[2] == Rgba::new(1, 2, 3, 255)
    ));
}

#[test]
fn the_scene_form_builds_for_every_kind() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    let intensity = app.core.strings.intensity.clone();
    for kind in SceneKind::all() {
        send(&mut app, ThemesMsg::Draft(DraftEdit::BgSceneKind(kind)));
        let mut ui = tall(&app);
        assert!(ui.find(&*intensity).is_ok(), "{kind:?}");
        // One hex input per color slot the scene reads and none past it.
        for (i, id) in SCENE_COLOR_IDS.into_iter().enumerate() {
            assert_eq!(
                ui.find(Id::new(id)).is_ok(),
                i < kind.color_count(),
                "{kind:?} slot {i}"
            );
        }
    }
}

#[test]
fn a_saved_scene_theme_loads_back_equal() {
    let dir = tempfile::tempdir().unwrap();
    let themes_dir = dir.path().join("themes");
    let mut app = App::for_test_with_dirs(themes_dir.clone());
    let _ = app.update(Msg::Tab(Tab::Themes));
    send(&mut app, ThemesMsg::New);
    send(&mut app, ThemesMsg::Draft(DraftEdit::Name("Lights".into())));
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::BgSceneKind(SceneKind::Bokeh)),
    );
    send(&mut app, ThemesMsg::Save);
    let text = std::fs::read_to_string(themes_dir.join("Lights.json")).unwrap();
    let saved = Theme::from_json(&text).unwrap();
    assert_eq!(saved.background, app.themes.draft.background);
    assert!(matches!(
        saved.background,
        Background::Scene {
            kind: SceneKind::Bokeh,
            ..
        }
    ));
}

#[test]
fn a_click_on_a_swatch_opens_the_picker() {
    let mut app = themes_app();
    assert!(app.themes.picker.is_none());
    {
        let mut ui = tall(&app);
        ui.click(Id::from(ColorField::BgSolid.swatch_id())).unwrap();
        for m in ui.into_messages() {
            let _ = app.update(m);
        }
    }
    let p = app.themes.picker.as_ref().expect("the picker is open");
    assert_eq!(p.field, ColorField::BgSolid);
    assert_eq!(p.before, Rgba::BLACK);
    // The card draws and Escape closes it.
    let close = app.core.strings.close.clone();
    assert!(tall(&app).find(&*close).is_ok());
    let _ = app.update(Msg::Clear);
    assert!(app.themes.picker.is_none());
}

#[test]
fn a_picker_change_reaches_a_scene_slot() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::BgKind(BgKind::Scene)));
    let slot = ColorField::BgScene(2);
    send(&mut app, ThemesMsg::PickerOpen(slot, Rgba::BLACK));
    send(&mut app, ThemesMsg::PickerHsv(120.0, 1.0, 1.0));
    assert!(matches!(
        &app.themes.draft.background,
        Background::Scene { colors, .. } if colors[2] == Rgba::new(0, 255, 0, 255)
    ));
    assert_eq!(app.themes.preview.theme, app.themes.draft);
    // A typed hex moves the picker too.
    send(&mut app, ThemesMsg::Hex(slot, "#0000FF".into()));
    assert_eq!(app.themes.picker.as_ref().unwrap().hsv, (240.0, 1.0, 1.0));
    // Black has no hue of its own, so the picker keeps the one it had.
    send(&mut app, ThemesMsg::PickerSet(Rgba::BLACK));
    assert_eq!(app.themes.picker.as_ref().unwrap().hsv.0, 240.0);
    send(&mut app, ThemesMsg::PickerClose);
    assert!(app.themes.picker.is_none());
}

#[test]
fn the_picker_keeps_the_alpha_of_a_shadow() {
    let mut app = themes_app();
    send(&mut app, ThemesMsg::Draft(DraftEdit::ShadowOn(true)));
    send(
        &mut app,
        ThemesMsg::Draft(DraftEdit::ShadowColor(Rgba::new(0, 0, 0, 140))),
    );
    send(
        &mut app,
        ThemesMsg::PickerOpen(ColorField::Shadow, Rgba::new(0, 0, 0, 140)),
    );
    send(&mut app, ThemesMsg::PickerHsv(0.0, 1.0, 1.0));
    assert_eq!(
        app.themes.draft.text.shadow.unwrap().color,
        Rgba::new(255, 0, 0, 140)
    );
}

#[test]
fn a_press_on_the_picker_surface_picks_that_color() {
    let mut app = themes_app();
    send(
        &mut app,
        ThemesMsg::PickerOpen(ColorField::BgSolid, Rgba::new(255, 0, 0, 255)),
    );
    let picked = {
        let mut ui = tall(&app);
        let b = ui.find(Id::new(PICKER_SURFACE_ID)).unwrap().bounds();
        // Three quarters across and a quarter down the square, which is
        // 150 tall at the top of the surface.
        ui.point_at(iced::Point::new(b.x + b.width * 0.75, b.y + 37.5));
        ui.simulate(iced_test::simulator::click());
        ui.into_messages().collect::<Vec<_>>()
    };
    let hsv = picked.iter().find_map(|m| match m {
        Msg::Themes(ThemesMsg::PickerHsv(h, s, v)) => Some((*h, *s, *v)),
        _ => None,
    });
    assert_eq!(hsv, Some((0.0, 0.75, 0.75)), "{picked:?}");
    for m in picked {
        let _ = app.update(m);
    }
    assert_eq!(
        app.themes.draft.background,
        Background::Solid(Rgba::from_hsv(0.0, 0.75, 0.75))
    );
}

#[test]
fn a_click_outside_the_picker_closes_it_and_the_gap_does_not() {
    let mut app = themes_app();
    send(
        &mut app,
        ThemesMsg::PickerOpen(ColorField::BgSolid, Rgba::new(255, 0, 0, 255)),
    );
    let press = |app: &App, at: fn(iced::Rectangle) -> iced::Point| {
        let mut ui = tall(app);
        let b = ui.find(Id::new(PICKER_SURFACE_ID)).unwrap().bounds();
        ui.point_at(at(b));
        ui.simulate(iced_test::simulator::click());
        ui.into_messages().collect::<Vec<_>>()
    };
    // The gap between the square and the hue strip picks nothing and
    // keeps the card open.
    let gap = press(&app, |b| iced::Point::new(b.x + 20.0, b.y + 155.0));
    assert!(
        !gap.iter().any(|m| matches!(
            m,
            Msg::Themes(ThemesMsg::PickerClose | ThemesMsg::PickerHsv(..))
        )),
        "{gap:?}"
    );
    // A point on the tab well left of the card.
    let outside = press(&app, |b| iced::Point::new(b.x - 400.0, b.y));
    assert!(
        outside
            .iter()
            .any(|m| matches!(m, Msg::Themes(ThemesMsg::PickerClose))),
        "{outside:?}"
    );
}
