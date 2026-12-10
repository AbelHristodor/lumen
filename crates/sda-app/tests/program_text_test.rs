//! A text point is one typed slide in the program list.

use iced_test::Simulator;
use sda_app::msg::ProgramMsg;
use sda_app::msg::ThemesMsg;
use sda_app::state::program;
use sda_app::{App, Msg, Tab};
use sda_core::program::{Look, Point};
use sda_core::resolve::SlideContent;
use sda_core::richtext::Block;
use sda_core::theme::Background;
use std::path::{Path, PathBuf};

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn text_point(title: &str, body: &str, look: Look) -> Point {
    Point::Text {
        title: Block {
            text: title.into(),
            spans: vec![],
        },
        body: Block {
            text: body.into(),
            spans: vec![],
        },
        look,
    }
}

fn with(points: Vec<Point>) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    for p in points {
        let _ = app.update(v(ProgramMsg::AddPoint(p)));
    }
    app
}

#[test]
fn a_text_point_has_one_slide_a_row_and_goes_live() {
    let mut app = with(vec![text_point("Anunț", "Ora 10", Look::LiveTheme)]);
    let item = &app.program.deck.items()[0];
    assert!(matches!(item.slides[..], [SlideContent::Text { .. }]));
    assert!(program::ready(&app.program.deck, 0));
    let s = app.core.strings.clone();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find("Anunț").is_ok());
        let line = format!("{} · {}", s.program_kind_text, s.bg_live_theme);
        assert!(ui.find(line.as_str()).is_ok());
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert_eq!(app.live.present.title, "Anunț");
    assert_eq!(app.live.present.slides.len(), 1);
}

#[test]
fn an_empty_text_point_cannot_go_live() {
    let mut app = with(vec![text_point("", "", Look::LiveTheme)]);
    assert!(!program::ready(&app.program.deck, 0));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(!app.live.present.is_loaded());
}

#[test]
fn a_text_point_is_saved_with_the_program_and_is_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themes");
    let point = text_point("Anunț", "Ora 10", Look::LiveTheme);
    let mut app = App::for_test_with_dirs(themes.clone());
    let _ = app.update(v(ProgramMsg::AddPoint(point.clone())));
    let app = App::for_test_with_dirs(themes);
    let item = &app.program.deck.items()[0];
    assert_eq!(item.point, point);
    assert!(matches!(item.slides[..], [SlideContent::Text { .. }]));
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn next_point_walks_over_text_points_like_any_other() {
    let mut app = with(vec![
        text_point("Unu", "", Look::LiveTheme),
        text_point("Doi", "", Look::LiveTheme),
    ]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.title, "Doi");
}

#[test]
fn a_text_point_with_no_title_is_named_by_its_body_or_text_slide() {
    let app = with(vec![
        text_point("", "Ora 10\nSala mare", Look::LiveTheme),
        text_point("", "", Look::LiveTheme),
    ]);
    let s = &app.core.strings;
    let items = app.program.deck.items();
    assert_eq!(program::title(&app, &items[0]), "Ora 10");
    assert_eq!(program::title(&app, &items[1]), s.text_editor_title);
}

#[test]
fn a_missing_picture_warns_on_the_row_and_still_goes_live() {
    let gone = std::env::temp_dir().join("lumen-no-such-picture.png");
    let mut app = with(vec![
        text_point("Anunț", "", Look::Picture { path: gone }),
        text_point(
            "Doi",
            "",
            Look::Theme {
                name: "Aurora".into(),
            },
        ),
    ]);
    let s = app.core.strings.clone();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(s.picture_missing_row.as_str()).is_ok());
        let line = format!("{} · Aurora", s.program_kind_text);
        assert!(ui.find(line.as_str()).is_ok());
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.title, "Anunț");
}

fn picture(dir: &Path) -> PathBuf {
    let p = dir.join("bg.png");
    image::RgbaImage::new(16, 9).save(&p).unwrap();
    p
}

/// A loaded theme that is not the active one and differs from it in text.
fn other_theme_name(app: &App) -> String {
    let active = &app.live.theme;
    app.core
        .themes
        .iter()
        .find(|t| t.name != active.name && t.text != active.text)
        .expect("a second theme")
        .name
        .clone()
}

fn activate_theme(app: &mut App, name: &str) {
    let _ = app.update(Msg::Themes(ThemesMsg::SetActive(name.into())));
}

#[test]
fn a_text_point_with_a_picture_shows_over_it_and_keeps_the_active_theme() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "Anunț",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    let active = app.core.cfg.active_theme.clone();
    let live_bg = app.live.theme.background.clone();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
    assert_eq!(app.live.theme.background, live_bg);
    assert_eq!(app.core.cfg.active_theme, active);
}

#[test]
fn a_text_point_with_a_named_theme_shows_under_it() {
    let mut app = with(vec![]);
    let other = other_theme_name(&app);
    let _ = app.update(v(ProgramMsg::AddPoint(text_point(
        "A",
        "",
        Look::Theme {
            name: other.clone(),
        },
    ))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.shown_theme().name, other);
    assert_ne!(app.live.theme.name, other);
}

#[test]
fn the_point_after_a_text_point_shows_under_the_active_theme_again() {
    let d = tempfile::tempdir().unwrap();
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture {
            path: picture(d.path()),
        },
    )]);
    let hymn = {
        let s = app.core.searcher.as_ref().unwrap();
        let path = (0..s.len())
            .map(|i| s.entry(i).unwrap().path.clone())
            .next()
            .unwrap();
        program::hymn_point(s.hymn_at(&path).unwrap())
    };
    let _ = app.update(v(ProgramMsg::AddPoint(hymn)));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.own.is_some(), "the picture look is live");
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.point, Some(app.program.deck.items()[1].id));
    assert!(app.live.own.is_none());
    assert_eq!(
        app.live.shown_theme().background,
        app.live.theme.background,
        "the hymn shows on the background of the active theme"
    );
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::GoLive);
    assert!(
        app.live.own.is_none(),
        "a hymn from the Hymns tab drops the look too"
    );
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveStop);
    assert!(app.live.own.is_none());
}

#[test]
fn a_change_of_the_active_theme_restyles_a_live_text_point_and_keeps_its_picture() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let other = other_theme_name(&app);
    activate_theme(&mut app, &other);
    assert_eq!(app.live.theme.name, other);
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
}

#[test]
fn a_missing_picture_warns_and_still_goes_live_on_the_live_theme() {
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture {
            path: "/gone/bg.png".into(),
        },
    )]);
    assert!(program::ready(&app.program.deck, 0));
    let s = app.core.strings.clone();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(s.picture_missing_row.as_str()).is_ok());
    }
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert!(app.live.own.is_none());
}

#[test]
fn a_deleted_theme_falls_back_to_the_live_theme() {
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Theme {
            name: "No such theme".into(),
        },
    )]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert!(app.live.own.is_none());
}

#[test]
fn a_deleted_theme_warns_on_the_row_and_the_point_stays_ready() {
    let mut app = with(vec![]);
    let _ = app.update(Msg::Themes(ThemesMsg::New));
    let name = app.themes.draft.name.clone();
    let _ = app.update(v(ProgramMsg::AddPoint(text_point(
        "A",
        "",
        Look::Theme { name: name.clone() },
    ))));
    let warn = app.core.strings.theme_missing_row.clone();
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(
            ui.find(warn.as_str()).is_err(),
            "a theme that exists warns not"
        );
    }
    let _ = app.update(Msg::Themes(ThemesMsg::Delete));
    assert!(app.core.theme_named(&name).is_none());
    {
        let mut ui = Simulator::new(app.view_operator());
        assert!(ui.find(warn.as_str()).is_ok());
    }
    assert!(program::ready(&app.program.deck, 0));
}

#[test]
fn a_removed_live_text_point_still_follows_a_change_of_the_active_theme() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::Remove(0)));
    assert!(app.program.deck.is_empty());
    let other = other_theme_name(&app);
    activate_theme(&mut app, &other);
    assert_eq!(app.live.theme.name, other);
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
}

#[test]
fn a_cleared_program_still_restyles_its_live_text_point() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(v(ProgramMsg::Clear));
    let _ = app.update(v(ProgramMsg::Clear));
    assert!(app.program.deck.is_empty());
    assert!(app.live.present.is_loaded(), "a clear keeps the projector");
    let other = other_theme_name(&app);
    activate_theme(&mut app, &other);
    assert_eq!(app.live.shown_theme().background, Background::Image(pic));
    assert_eq!(app.live.shown_theme().text, app.live.theme.text);
}

#[test]
fn an_edit_of_the_named_theme_of_a_live_text_point_shows_at_once() {
    use sda_app::msg::themes::DraftEdit;
    use sda_core::theme::{Prop, Rgba};
    let mut app = with(vec![]);
    let _ = app.update(Msg::Themes(ThemesMsg::New));
    let name = app.themes.draft.name.clone();
    let _ = app.update(v(ProgramMsg::AddPoint(text_point(
        "A",
        "",
        Look::Theme { name: name.clone() },
    ))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.shown_theme().name, name);
    let red = Rgba::new(255, 0, 0, 255);
    let _ = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::ColorInherit(
        false,
    ))));
    let _ = app.update(Msg::Themes(ThemesMsg::Draft(DraftEdit::Color(red))));
    let _ = app.update(Msg::Themes(ThemesMsg::Save));
    assert_eq!(
        app.core.theme_named(&name).unwrap().text.color,
        Prop::Set(red)
    );
    assert_eq!(app.live.shown_theme().text.color, Prop::Set(red));
}

/// What `workers::load_picture` hands back for `path`.
fn loaded(path: &Path) -> Msg {
    let img = std::sync::Arc::new(image::open(path).unwrap().to_rgba8());
    v(ProgramMsg::PictureLoaded(
        path.to_path_buf(),
        Ok(sda_app::msg::program::LoadedImage {
            full: img.clone(),
            thumb: img,
        }),
    ))
}

fn preview_shows_picture(app: &App) -> bool {
    let scene = program::preview_scene(app).expect("a preview");
    matches!(scene.background, sda_render::BackgroundState::Image(_))
}

#[test]
fn the_preview_of_a_text_point_shows_its_picture_before_it_is_live() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    assert_eq!(app.program.selected, Some(0));
    assert!(app.live.present.point.is_none(), "not live");
    assert!(!preview_shows_picture(&app), "not decoded yet");
    let _ = app.update(loaded(&pic));
    assert!(preview_shows_picture(&app));
}

#[test]
fn a_late_picture_for_a_point_that_is_gone_is_dropped() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![]);
    let _ = app.update(loaded(&pic));
    assert!(!app.program.images.contains_key(&pic));
}

#[test]
fn the_preview_reads_no_disk_and_a_tab_open_checks_the_picture_again() {
    let d = tempfile::tempdir().unwrap();
    let pic = picture(d.path());
    let mut app = with(vec![text_point(
        "A",
        "",
        Look::Picture { path: pic.clone() },
    )]);
    let _ = app.update(loaded(&pic));
    assert!(preview_shows_picture(&app));
    std::fs::remove_file(&pic).unwrap();
    assert!(
        preview_shows_picture(&app),
        "no event, so the view keeps the answer it had"
    );
    let _ = app.update(Msg::Tab(Tab::Program));
    assert!(!preview_shows_picture(&app), "the tab open saw it is gone");
    let note = app.program.deck.items()[0].note.clone();
    assert_eq!(note, Some(app.core.strings.picture_missing_row.clone()));
}

#[test]
fn a_language_switch_keeps_the_locate_of_a_missing_picture() {
    use sda_core::i18n::Language;
    let gone = std::env::temp_dir().join("lumen-no-such-picture.png");
    let mut app = with(vec![text_point("A", "", Look::Picture { path: gone })]);
    let _ = app.update(Msg::Settings(sda_app::msg::SettingsMsg::Language(
        Language::Ro,
    )));
    let s = app.core.strings.clone();
    assert_eq!(
        app.program.deck.items()[0].note,
        Some(s.picture_missing_row.clone()),
        "the note is in the new language"
    );
    let size = iced::Size::new(1280.0, 800.0);
    let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
    assert!(ui.find(s.program_locate.as_str()).is_ok());
}
