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

use iced::{Settings, Size};
use iced_test::{Simulator, selector};
use sda_app::msg::SettingsMsg;
use sda_app::shortcuts::Action;
use sda_app::view::settings::TOUR_AGAIN_ID;
use sda_app::view::tour::{BACK_ID, CARD_ID, NEXT_ID, RING_ID, SKIP_ID};
use sda_core::i18n::Language;

fn ui(app: &App, w: f32, h: f32) -> Simulator<'_, Msg> {
    Simulator::with_size(Settings::default(), Size::new(w, h), app.view_operator())
}

fn open() -> App {
    let mut app = App::for_test();
    let _ = app.update(t(TourMsg::Open));
    app
}

fn click(app: &App, id: &'static str) -> Vec<Msg> {
    let mut ui = ui(app, 1280.0, 800.0);
    ui.click(selector::id(id)).expect(id);
    ui.into_messages().collect()
}

#[test]
fn the_card_shows_the_step_and_its_buttons() {
    let mut app = open();
    {
        let mut ui = ui(&app, 1280.0, 800.0);
        assert!(ui.find("Welcome to Lumen").is_ok());
        assert!(ui.find(format!("1 / {TOUR_LEN}").as_str()).is_ok());
        assert!(ui.find(app.core.strings.tour_next.as_str()).is_ok());
        assert!(ui.find(app.core.strings.tour_skip.as_str()).is_ok());
        assert!(ui.find(selector::id(BACK_ID)).is_err());
    }
    let got = click(&app, NEXT_ID);
    assert!(matches!(got[..], [Msg::Tour(TourMsg::Next)]), "{got:?}");
    let got = click(&app, SKIP_ID);
    assert!(matches!(got[..], [Msg::Tour(TourMsg::Close)]), "{got:?}");
    for _ in 1..TOUR_LEN {
        let _ = app.update(t(TourMsg::Next));
    }
    let mut ui = ui(&app, 1280.0, 800.0);
    assert!(ui.find(app.core.strings.tour_done.as_str()).is_ok());
    assert!(ui.find(selector::id(BACK_ID)).is_ok());
}

#[test]
fn a_step_lists_its_keys_with_the_labels_of_the_sheet() {
    let mut app = open();
    // Step 3 is the live_keys step.
    for _ in 0..3 {
        let _ = app.update(t(TourMsg::Next));
    }
    assert!(STEPS[3].keys.contains(&Action::Blank));
    let mut ui = ui(&app, 1280.0, 800.0);
    let label = shortcuts::label(Action::Blank, &app.core.strings);
    assert!(ui.find(shortcuts::hint(Action::Blank).as_str()).is_ok());
    assert!(ui.find(label).is_ok(), "{label}");
}

#[test]
fn a_click_on_the_page_under_the_tour_gives_no_message() {
    let app = open();
    let mut ui = ui(&app, 1280.0, 800.0);
    ui.click(Tab::Bible.label(&app.core.strings)).expect("tab");
    assert_eq!(ui.into_messages().count(), 0);
}

fn mini() -> std::sync::Arc<sda_core::bible::Bible> {
    let path = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/bible_mini.json"
    ));
    std::sync::Arc::new(sda_core::bible::load(path).expect("fixture bible"))
}

#[test]
fn every_step_rings_its_target() {
    let mut app = App::for_test();
    app.bible.bible = Some(mini());
    app.bible.version = Some("bible_mini".into());
    app.bible.installed = vec!["bible_mini".into()];
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(t(TourMsg::Open));
    for i in 0..TOUR_LEN {
        let mut ui = ui(&app, 1280.0, 800.0);
        assert!(ui.find(selector::id(RING_ID)).is_ok(), "step {i}");
        drop(ui);
        let _ = app.update(t(TourMsg::Next));
    }
}

#[test]
fn no_ring_shows_with_no_tour() {
    let mut app = App::for_test();
    for tab in TABS {
        let _ = app.update(Msg::Tab(tab));
        let mut ui = ui(&app, 1280.0, 800.0);
        assert!(ui.find(selector::id(RING_ID)).is_err(), "{tab:?}");
    }
}

#[test]
fn every_step_draws_with_an_empty_app() {
    let mut app = open();
    for i in 0..TOUR_LEN {
        let mut ui = ui(&app, 1280.0, 800.0);
        assert!(ui.find(selector::id(CARD_ID)).is_ok(), "step {i}");
        assert!(ui.find(selector::id(NEXT_ID)).is_ok(), "step {i}");
        drop(ui);
        let _ = app.update(t(TourMsg::Next));
    }
}

#[test]
fn the_card_keeps_its_buttons_at_the_smallest_window_in_every_language() {
    for lang in Language::all() {
        let mut app = App::for_test();
        let _ = app.update(Msg::Settings(SettingsMsg::Language(lang)));
        let _ = app.update(t(TourMsg::Open));
        for i in 0..TOUR_LEN {
            let mut ui = ui(&app, 960.0, 640.0);
            assert!(ui.find(selector::id(SKIP_ID)).is_ok(), "{lang:?} {i}");
            ui.click(selector::id(NEXT_ID)).expect("next");
            let got: Vec<_> = ui.into_messages().collect();
            assert!(
                matches!(got[..], [Msg::Tour(TourMsg::Next)]),
                "{lang:?} step {i}: {got:?}"
            );
            let _ = app.update(t(TourMsg::Next));
        }
    }
}

#[test]
fn the_settings_button_opens_the_tour_from_the_first_step() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::General)));
    let got = click(&app, TOUR_AGAIN_ID);
    assert!(matches!(got[..], [Msg::Tour(TourMsg::Open)]), "{got:?}");
    for m in got {
        let _ = app.update(m);
    }
    assert_eq!(at(&app), Some(0));
    assert_eq!(app.tab, Tab::Program);
}

#[test]
fn the_tour_button_is_off_while_the_projector_is_on() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Settings));
    let _ = app.update(Msg::Settings(SettingsMsg::Section(Section::General)));
    app.projectors.push((window::Id::unique(), 0));
    let got = click(&app, TOUR_AGAIN_ID);
    assert!(got.is_empty(), "{got:?}");
}

#[test]
fn the_last_step_rings_the_tour_button() {
    let mut app = open();
    for _ in 1..TOUR_LEN {
        let _ = app.update(t(TourMsg::Next));
    }
    assert_eq!(at(&app), Some(TOUR_LEN - 1));
    let mut ui = ui(&app, 1280.0, 800.0);
    let button = ui
        .find(selector::id(TOUR_AGAIN_ID))
        .expect("tour button")
        .bounds();
    let ring = ui.find(selector::id(RING_ID)).expect("ring").bounds();
    // The ring wraps the Tour group, so it holds the button.
    assert!(
        ring.contains(button.center()),
        "ring {ring:?} button {button:?}"
    );
}

#[test]
fn the_bible_versions_step_rings_the_bibles_button_too() {
    let mut app = App::for_test();
    app.bible.bible = Some(mini());
    app.bible.version = Some("bible_mini".into());
    app.bible.installed = vec!["bible_mini".into()];
    let _ = app.update(t(TourMsg::Open));
    // Step 14 is the bible_versions step.
    for _ in 0..14 {
        let _ = app.update(t(TourMsg::Next));
    }
    let mut ui = ui(&app, 1280.0, 800.0);
    let input = ui
        .find(selector::id(sda_app::view::bible::INPUT_ID))
        .expect("input")
        .bounds();
    let ring = iced::widget::Id::new(RING_ID);
    let mut rings = Vec::new();
    // A selector that never matches walks the whole tree and keeps every ring.
    let _ = ui.find(|c: iced_test::selector::Candidate<'_>| {
        if c.id() == Some(&ring) {
            rings.push(c.bounds());
        }
        None::<()>
    });
    assert_eq!(rings.len(), 2, "{rings:?}");
    // The Bibles button is the last widget of the row, right of the input.
    assert!(
        rings.iter().any(|r| r.x >= input.x + input.width),
        "{rings:?}"
    );
}

fn rings_of(ui: &mut Simulator<'_, Msg>) -> Vec<iced::Rectangle> {
    let ring = iced::widget::Id::new(RING_ID);
    let mut rings = Vec::new();
    // A selector that never matches walks the whole tree and keeps every ring.
    let _ = ui.find(|c: iced_test::selector::Candidate<'_>| {
        if c.id() == Some(&ring) {
            rings.push(c.bounds());
        }
        None::<()>
    });
    rings
}

fn area(r: iced::Rectangle) -> f32 {
    r.width * r.height
}

#[test]
fn the_card_covers_at_most_a_third_of_each_ring() {
    let mut bad = Vec::new();
    for (w, h) in [(960.0, 640.0), (1280.0, 800.0)] {
        let mut app = App::for_test();
        app.bible.bible = Some(mini());
        app.bible.version = Some("bible_mini".into());
        app.bible.installed = vec!["bible_mini".into()];
        let _ = app.update(Msg::Tab(Tab::Hymns));
        let _ = app.update(Msg::Search("150".into()));
        let _ = app.update(Msg::Select(0));
        let _ = app.update(t(TourMsg::Open));
        for (i, step) in STEPS.iter().enumerate() {
            let mut ui = ui(&app, w, h);
            let card = ui.find(selector::id(CARD_ID)).expect("card").bounds();
            for ring in rings_of(&mut ui) {
                let over = card.intersection(&ring).map_or(0.0, area);
                let share = over / area(ring);
                println!("{w}x{h} step {i} {:?} share {share:.3}", step.target);
                if share > 1.0 / 3.0 {
                    bad.push(format!("{w}x{h} step {i} share {share:.3}"));
                }
            }
            drop(ui);
            let _ = app.update(t(TourMsg::Next));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn a_dropped_file_does_nothing_during_the_tour() {
    let mut app = open();
    while app.tab != Tab::Hymns {
        let _ = app.update(t(TourMsg::Next));
    }
    let operator = app.operator;
    let _ = app.update(Msg::FilesHover(operator, true));
    let _ = app.update(Msg::FileDropped(operator, "a.jpg".into()));
    assert_eq!(app.tab, Tab::Hymns);
    assert_eq!(app.program.deck.len(), 0);
    assert!(!app.program.hover);
}

#[test]
fn open_closes_the_bibles_dialog_the_menu_and_the_add_results() {
    use sda_app::msg::{BibleMsg, ProgramMsg};
    let mut app = App::for_test();
    let _ = app.update(Msg::Bible(BibleMsg::ManageOpen));
    let _ = app.update(Msg::Program(ProgramMsg::MenuToggle));
    let _ = app.update(Msg::Program(ProgramMsg::Query("zzz".into())));
    assert!(app.bible.manage_open);
    assert!(app.program.menu.is_some());
    assert!(app.program.add.open);
    let _ = app.update(t(TourMsg::Open));
    assert!(!app.bible.manage_open);
    assert!(app.program.menu.is_none());
    assert!(!app.program.add.open);
}
