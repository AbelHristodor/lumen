//! Clearing the History card of the Hymns tab and of the Bible tab. Ask
//! first, then Confirm empties the list and its file. Cancel and Escape
//! keep it.

use iced_test::{Simulator, selector};
use sda_app::msg::{BibleMsg, PresentMsg};
use sda_app::view::present::{HISTORY_CANCEL_ID, HISTORY_CLEAR_ID, HISTORY_CONFIRM_ID};
use sda_app::{App, Msg, Tab};
use sda_core::history::{HistoryEntry, VerseHistoryEntry};
use std::path::PathBuf;

/// One tab under test: how to seed its list, read its length and its flag.
struct Side {
    tab: Tab,
    seed: fn(&mut App),
    len: fn(&App) -> usize,
    asking: fn(&App) -> bool,
    file: fn(&App) -> PathBuf,
    ask: fn() -> Msg,
}

const HYMNS: Side = Side {
    tab: Tab::Hymns,
    seed: |app| {
        app.core.history = vec![HistoryEntry {
            path: PathBuf::from("/hymns/150.pptx"),
            number: Some("150".into()),
            title: "Cerul".into(),
            opened_at: 0,
        }];
        app.core.save_history();
    },
    len: |app| app.core.history.len(),
    asking: |app| app.present.history_clear,
    file: |app| app.core.paths.history.clone(),
    ask: || Msg::Present(PresentMsg::HistoryClearAsk),
};

const BIBLE: Side = Side {
    tab: Tab::Bible,
    seed: |app| {
        app.core.verse_history = vec![VerseHistoryEntry {
            version: "bible_mini".into(),
            book: 42,
            chapter: 3,
            verses: vec![16],
            presented_at: 0,
        }];
        app.core.save_verse_history();
    },
    len: |app| app.core.verse_history.len(),
    asking: |app| app.bible.history_clear,
    file: |app| app.core.paths.verse_history.clone(),
    ask: || Msg::Bible(BibleMsg::HistoryClearAsk),
};

fn app(side: &Side) -> App {
    let mut app = App::for_test();
    // The Bible tab shows its History card once a version is loaded.
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures/bible_mini.json"
    );
    let b = sda_core::bible::load(std::path::Path::new(fixture)).expect("fixture bible");
    app.bible.bible = Some(std::sync::Arc::new(b));
    app.bible.version = Some("bible_mini".into());
    let _ = app.update(Msg::Tab(side.tab));
    app
}

/// Click the control with container id `id` and feed back what it sent.
fn click(app: &mut App, id: &'static str) {
    // Big enough that the History card has room on both tabs.
    let mut ui = Simulator::with_size(
        iced::Settings::default(),
        iced::Size::new(1600.0, 1200.0),
        app.view_operator(),
    );
    ui.click(selector::id(id)).expect("the control");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(!msgs.is_empty(), "{id} sends a message");
    for m in msgs {
        let _ = app.update(m);
    }
}

/// Rows in the file on disk.
fn saved_len(side: &Side, app: &App) -> usize {
    let path = (side.file)(app);
    assert!(path.exists(), "the file is written");
    if side.tab == Tab::Hymns {
        sda_core::store::json_load::<Vec<HistoryEntry>>(&path).len()
    } else {
        sda_core::store::json_load::<Vec<VerseHistoryEntry>>(&path).len()
    }
}

fn asks_then_clears(side: &Side) {
    let mut app = app(side);
    (side.seed)(&mut app);
    click(&mut app, HISTORY_CLEAR_ID);
    assert!((side.asking)(&app), "the trash button asks");
    assert_eq!((side.len)(&app), 1, "asking keeps the rows");
    click(&mut app, HISTORY_CONFIRM_ID);
    assert_eq!((side.len)(&app), 0);
    assert!(!(side.asking)(&app));
    assert_eq!(saved_len(side, &app), 0, "the file is empty too");
}

fn cancel_keeps_the_rows(side: &Side) {
    let mut app = app(side);
    (side.seed)(&mut app);
    let _ = app.update((side.ask)());
    click(&mut app, HISTORY_CANCEL_ID);
    assert!(!(side.asking)(&app));
    assert_eq!((side.len)(&app), 1);
    assert_eq!(saved_len(side, &app), 1);
}

fn escape_cancels(side: &Side) {
    let mut app = app(side);
    (side.seed)(&mut app);
    let _ = app.update((side.ask)());
    let _ = app.update(Msg::Clear);
    assert!(!(side.asking)(&app), "Escape closes the question");
    assert_eq!((side.len)(&app), 1);
}

fn ask_on_empty_does_nothing(side: &Side) {
    let mut app = app(side);
    let _ = app.update((side.ask)());
    assert!(!(side.asking)(&app));
}

#[test]
fn hymns_history_asks_then_clears() {
    asks_then_clears(&HYMNS);
}

#[test]
fn bible_history_asks_then_clears() {
    asks_then_clears(&BIBLE);
}

#[test]
fn hymns_history_cancel_keeps_the_rows() {
    cancel_keeps_the_rows(&HYMNS);
}

#[test]
fn bible_history_cancel_keeps_the_rows() {
    cancel_keeps_the_rows(&BIBLE);
}

#[test]
fn hymns_history_escape_cancels() {
    escape_cancels(&HYMNS);
}

#[test]
fn bible_history_escape_cancels() {
    escape_cancels(&BIBLE);
}

#[test]
fn hymns_history_ask_on_empty_does_nothing() {
    ask_on_empty_does_nothing(&HYMNS);
}

#[test]
fn bible_history_ask_on_empty_does_nothing() {
    ask_on_empty_does_nothing(&BIBLE);
}

#[test]
fn escape_on_the_hymns_tab_keeps_the_search_while_it_cancels() {
    let mut app = app(&HYMNS);
    (HYMNS.seed)(&mut app);
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update((HYMNS.ask)());
    let _ = app.update(Msg::Clear);
    assert_eq!(app.present.query, "150", "only the question goes");
    let _ = app.update(Msg::Clear);
    assert_eq!(app.present.query, "");
}
