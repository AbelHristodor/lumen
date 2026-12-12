use iced::window;
use sda_app::msg::TourMsg;
use sda_app::msg::settings::Section;
use sda_app::state::tour::STEPS;
use sda_app::{App, Msg, Tab};
use sda_core::i18n::TOUR_LEN;

fn t(m: TourMsg) -> Msg {
    Msg::Tour(m)
}

fn at(app: &App) -> Option<usize> {
    app.tour.as_ref().map(|t| t.at)
}

#[test]
fn a_test_app_has_no_tour() {
    assert!(App::for_test().tour.is_none());
}

#[test]
fn the_first_start_opens_the_tour_once() {
    let mut app = App::for_test();
    let _ = app.first_run_tour();
    assert_eq!(at(&app), Some(0));
    assert!(app.core.cfg.tour_seen);
    let _ = app.update(t(TourMsg::Close));
    let _ = app.first_run_tour();
    assert!(app.tour.is_none());
}

#[test]
fn next_walks_every_step_on_its_tab_and_the_last_next_closes() {
    let mut app = App::for_test();
    // Start away from General so a section step must set it.
    app.settings.section = Section::About;
    let _ = app.update(t(TourMsg::Open));
    for (i, step) in STEPS.iter().enumerate() {
        assert_eq!(at(&app), Some(i));
        assert_eq!(app.tab, step.tab, "step {i}");
        if let Some(s) = step.section {
            assert_eq!(app.settings.section, s, "step {i}");
        }
        let _ = app.update(t(TourMsg::Next));
    }
    assert!(app.tour.is_none());
    assert_eq!(STEPS.len(), TOUR_LEN);
}

#[test]
fn back_on_the_first_step_stays_and_back_later_returns_to_the_tab_before() {
    let mut app = App::for_test();
    let _ = app.update(t(TourMsg::Open));
    let _ = app.update(t(TourMsg::Back));
    assert_eq!(at(&app), Some(0));
    while app.tab != Tab::Hymns {
        let _ = app.update(t(TourMsg::Next));
    }
    let _ = app.update(t(TourMsg::Back));
    assert_eq!(app.tab, Tab::Program);
}

#[test]
fn close_goes_back_to_the_tab_the_tour_started_on() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(t(TourMsg::Open));
    for _ in 0..12 {
        let _ = app.update(t(TourMsg::Next));
    }
    assert_eq!(app.tab, Tab::Hymns);
    let _ = app.update(t(TourMsg::Close));
    assert_eq!(app.tab, Tab::Settings);
    assert!(app.tour.is_none());
}

#[test]
fn open_does_nothing_while_a_projector_window_is_open() {
    let mut app = App::for_test();
    app.projectors.push((window::Id::unique(), 0));
    let _ = app.update(t(TourMsg::Open));
    assert!(app.tour.is_none());
}

#[test]
fn open_twice_keeps_the_step() {
    let mut app = App::for_test();
    let _ = app.update(t(TourMsg::Open));
    let _ = app.update(t(TourMsg::Next));
    let _ = app.update(t(TourMsg::Open));
    assert_eq!(at(&app), Some(1));
}

#[test]
fn the_tour_leaves_the_live_state_alone() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Hymns));
    let _ = app.update(Msg::Select(0));
    let _ = app.update(Msg::GoLiveAt(1));
    assert_eq!(app.live.present.index, 1);
    let shown = app.live.shown;
    let _ = app.update(t(TourMsg::Open));
    for _ in 0..TOUR_LEN {
        let _ = app.update(t(TourMsg::Next));
    }
    assert!(app.tour.is_none());
    assert_eq!(app.live.present.index, 1);
    assert_eq!(app.live.shown, shown);
}
