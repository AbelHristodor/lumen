//! A text point is one typed slide in the program list.

use iced_test::Simulator;
use sda_app::msg::ProgramMsg;
use sda_app::state::program;
use sda_app::{App, Msg, Tab};
use sda_core::program::{Look, Point};
use sda_core::resolve::SlideContent;
use sda_core::richtext::Block;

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
