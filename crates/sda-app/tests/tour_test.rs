use iced::keyboard::key::Named;
use iced::{Event, event, keyboard, window};
use sda_app::msg::settings::Section;
use sda_app::msg::{EditorMsg, TourMsg};
use sda_app::state::tour::STEPS;
use sda_app::{App, Msg, Tab, shortcuts};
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

fn key(k: keyboard::Key, m: keyboard::Modifiers) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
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
}

fn named(n: Named) -> Event {
    key(keyboard::Key::Named(n), keyboard::Modifiers::default())
}

fn ch(c: &str, m: keyboard::Modifiers) -> Event {
    key(keyboard::Key::Character(c.into()), m)
}

const TABS: [Tab; 5] = [
    Tab::Program,
    Tab::Hymns,
    Tab::Bible,
    Tab::Themes,
    Tab::Settings,
];

fn on_tour(e: Event, status: event::Status, tab: Tab) -> Option<Msg> {
    shortcuts::route(e, status, window::Id::unique(), tab, None, true)
}

#[test]
fn the_tour_keys_move_the_tour() {
    let ignored = event::Status::Ignored;
    for tab in TABS {
        for n in [Named::ArrowRight, Named::Enter, Named::Space] {
            let got = on_tour(named(n), ignored, tab);
            assert!(
                matches!(got, Some(Msg::Tour(TourMsg::Next))),
                "{n:?} gave {got:?}"
            );
        }
        let got = on_tour(named(Named::ArrowLeft), ignored, tab);
        assert!(matches!(got, Some(Msg::Tour(TourMsg::Back))), "{got:?}");
        let got = on_tour(named(Named::Escape), ignored, tab);
        assert!(matches!(got, Some(Msg::Tour(TourMsg::Close))), "{got:?}");
    }
}

#[test]
fn no_live_key_passes_the_tour() {
    for s in shortcuts::TABLE {
        for tab in TABS {
            let got = on_tour(s.press(), event::Status::Ignored, tab);
            assert!(
                matches!(got, None | Some(Msg::Tour(_))),
                "{:?} on {tab:?} gave {got:?}",
                s.action
            );
        }
    }
    let none = keyboard::Modifiers::default();
    let cmd = keyboard::Modifiers::COMMAND;
    for e in [ch("b", none), ch("1", none), ch(".", cmd), ch("o", cmd)] {
        let got = on_tour(e.clone(), event::Status::Ignored, Tab::Hymns);
        assert!(got.is_none(), "{e:?} gave {got:?}");
    }
}

#[test]
fn the_tour_keys_win_over_a_focused_field() {
    let captured = event::Status::Captured;
    let got = on_tour(named(Named::Enter), captured, Tab::Hymns);
    assert!(matches!(got, Some(Msg::Tour(TourMsg::Next))), "{got:?}");
    let got = on_tour(
        ch("a", keyboard::Modifiers::default()),
        captured,
        Tab::Hymns,
    );
    assert!(got.is_none(), "{got:?}");
}

#[test]
fn the_editor_window_keeps_its_keys_during_the_tour() {
    let editor = window::Id::unique();
    let got = shortcuts::route(
        ch("s", keyboard::Modifiers::COMMAND),
        event::Status::Ignored,
        editor,
        Tab::Hymns,
        Some(editor),
        true,
    );
    assert!(matches!(got, Some(Msg::Editor(EditorMsg::Save))), "{got:?}");
}

#[test]
fn with_no_tour_route_is_filter() {
    let got = shortcuts::route(
        named(Named::Space),
        event::Status::Ignored,
        window::Id::unique(),
        Tab::Hymns,
        None,
        false,
    );
    assert!(matches!(got, Some(Msg::LiveSpace)), "{got:?}");
}
