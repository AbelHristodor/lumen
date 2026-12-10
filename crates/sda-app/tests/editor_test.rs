use iced::keyboard::key::Named;
use iced::widget::text_editor;
use iced::{Event, event, keyboard, mouse, window};
use iced_test::Simulator;
use sda_app::msg::{BibleMsg, EditorMsg, ProgramMsg};
use sda_app::state::editor::{self, Ask};
use sda_app::{App, Msg, Tab, shortcuts};
use sda_core::edits;
use sda_core::library::Library;
use std::path::PathBuf;

fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

/// An app with two text hymns in a user folder, 700 selected.
fn text_app() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("700.txt"),
        "Title: Har\n\n[Verse 1]\nHar mare\n\n[Chorus]\nSlavă\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("701.txt"),
        "Title: Pace\n\n[Verse 1]\nPace sfântă\n",
    )
    .unwrap();
    let mut app = App::for_test();
    app.core.cfg.libraries.push(Library {
        name: "test".into(),
        path: dir.path().to_string_lossy().into_owned(),
        enabled: true,
        ..Library::default()
    });
    let hymns = sda_core::index::refresh_index(dir.path(), "test", &[]);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    let _ = app.update(Msg::Search("700".into()));
    (dir, app)
}

fn selected_path(app: &App) -> PathBuf {
    let idx = app.present.hits[app.present.selected.unwrap()];
    let s = app.core.searcher.as_ref().unwrap();
    s.entry(idx).unwrap().path.clone()
}

fn another_hymn_path(app: &App) -> PathBuf {
    let s = app.core.searcher.as_ref().unwrap();
    let first = &app.editor.as_ref().unwrap().hymn;
    (0..s.len())
        .map(|i| s.entry(i).unwrap().path.clone())
        .find(|p| p != first)
        .unwrap()
}

fn opened() -> (tempfile::TempDir, App) {
    let (d, mut app) = text_app();
    let path = selected_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(path, 1)));
    (d, app)
}

fn type_in_box(app: &mut App, i: usize, s: &str) {
    for c in s.chars() {
        let edit = text_editor::Action::Edit(text_editor::Edit::Insert(c));
        let _ = app.update(ed(EditorMsg::Edit(i, edit)));
    }
}

fn clear_box(app: &mut App, i: usize) {
    let _ = app.update(ed(EditorMsg::Edit(i, text_editor::Action::SelectAll)));
    let del = text_editor::Action::Edit(text_editor::Edit::Backspace);
    let _ = app.update(ed(EditorMsg::Edit(i, del)));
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

const TABS: [Tab; 5] = [
    Tab::Program,
    Tab::Hymns,
    Tab::Bible,
    Tab::Themes,
    Tab::Settings,
];

#[test]
fn no_key_of_the_editor_window_becomes_an_app_shortcut() {
    let editor = window::Id::unique();
    let none = keyboard::Modifiers::default();
    for k in [
        keyboard::Key::Character("b".into()),
        keyboard::Key::Named(Named::Space),
        keyboard::Key::Named(Named::ArrowRight),
        keyboard::Key::Named(Named::ArrowLeft),
        keyboard::Key::Character("3".into()),
        keyboard::Key::Named(Named::Enter),
        keyboard::Key::Named(Named::Delete),
    ] {
        for tab in [Tab::Program, Tab::Hymns, Tab::Bible] {
            let got = shortcuts::filter(
                key(k.clone(), none),
                event::Status::Ignored,
                editor,
                tab,
                Some(editor),
            );
            assert!(got.is_none(), "{k:?} on {tab:?} gave {got:?}");
        }
    }
    let cmd = keyboard::Modifiers::COMMAND;
    for k in ["o", ".", "z", "k", "1"] {
        let got = shortcuts::filter(
            key(keyboard::Key::Character(k.into()), cmd),
            event::Status::Ignored,
            editor,
            Tab::Program,
            Some(editor),
        );
        assert!(got.is_none(), "Cmd {k} gave {got:?}");
    }
}

/// Every press that is a shortcut in the operator window gives no app
/// message in the editor window. The sweep must reach every action of
/// `shortcuts::TABLE`, so a shortcut added later on a new key fails here
/// until the sweep has that key.
#[test]
fn no_row_of_the_shortcut_table_fires_in_the_editor_window() {
    let (operator, editor) = (window::Id::unique(), window::Id::unique());
    let mut keys: Vec<keyboard::Key> = ('a'..='z')
        .chain('0'..='9')
        .chain("[]/.,;'`-=\\".chars())
        .map(|c| keyboard::Key::Character(c.to_string().into()))
        .collect();
    keys.extend(
        [
            Named::Enter,
            Named::Escape,
            Named::Space,
            Named::Tab,
            Named::ArrowLeft,
            Named::ArrowRight,
            Named::ArrowUp,
            Named::ArrowDown,
            Named::Delete,
            Named::Backspace,
            Named::Home,
            Named::End,
            Named::PageUp,
            Named::PageDown,
            Named::F1,
            Named::F2,
            Named::F3,
            Named::F4,
            Named::F5,
        ]
        .map(keyboard::Key::Named),
    );
    let mods = [
        keyboard::Modifiers::default(),
        keyboard::Modifiers::COMMAND,
        keyboard::Modifiers::SHIFT,
        keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT,
    ];
    let mut fired = Vec::new();
    for k in &keys {
        for m in mods {
            for tab in TABS {
                for status in [event::Status::Ignored, event::Status::Captured] {
                    let press = || key(k.clone(), m);
                    if let Some(msg) =
                        shortcuts::filter(press(), status, operator, tab, Some(editor))
                    {
                        fired.push(format!("{msg:?}"));
                    }
                    let got = shortcuts::filter(press(), status, editor, tab, Some(editor));
                    assert!(
                        got.as_ref().is_none_or(|g| matches!(g, Msg::Editor(_))),
                        "{k:?} {m:?} on {tab:?} gave {got:?}"
                    );
                }
            }
        }
    }
    for a in shortcuts::actions() {
        let reached = TABS
            .iter()
            .any(|&t| fired.contains(&format!("{:?}", shortcuts::message(a, t))));
        assert!(reached, "the sweep never presses the key of {a:?}");
    }
}

#[test]
fn a_modifier_change_in_the_editor_window_leaves_the_app_modifiers() {
    let (_d, mut app) = opened();
    let id = app.editor.as_ref().unwrap().window;
    let e = Event::Keyboard(keyboard::Event::ModifiersChanged(
        keyboard::Modifiers::SHIFT,
    ));
    for tab in TABS {
        if let Some(m) = shortcuts::filter(e.clone(), event::Status::Ignored, id, tab, Some(id)) {
            let _ = app.update(m);
        }
    }
    assert_eq!(app.modifiers, keyboard::Modifiers::empty());
}

#[test]
fn a_left_release_in_the_editor_window_ends_no_drag() {
    let editor = window::Id::unique();
    let e = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
    for tab in TABS {
        let got = shortcuts::filter(e.clone(), event::Status::Ignored, editor, tab, Some(editor));
        assert!(
            !matches!(
                got,
                Some(Msg::Bible(BibleMsg::Release)) | Some(Msg::Program(ProgramMsg::Release))
            ),
            "{tab:?} gave {got:?}"
        );
    }
}

/// Guard: with no editor open every window keeps today's shortcuts.
#[test]
fn with_no_editor_filter_works_for_every_window_as_before() {
    let none = keyboard::Modifiers::default();
    for id in [window::Id::unique(), window::Id::unique()] {
        let b = key(keyboard::Key::Character("b".into()), none);
        let got = shortcuts::filter(b, event::Status::Ignored, id, Tab::Hymns, None);
        assert!(matches!(got, Some(Msg::LiveBlank)));
        let esc = key(keyboard::Key::Named(Named::Escape), none);
        let got = shortcuts::filter(esc, event::Status::Captured, id, Tab::Hymns, None);
        assert!(matches!(got, Some(Msg::Clear)));
        let shift = Event::Keyboard(keyboard::Event::ModifiersChanged(
            keyboard::Modifiers::SHIFT,
        ));
        let got = shortcuts::filter(shift, event::Status::Ignored, id, Tab::Bible, None);
        assert!(matches!(got, Some(Msg::Modifiers(_))));
        let up = Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
        let got = shortcuts::filter(up, event::Status::Ignored, id, Tab::Program, None);
        assert!(matches!(got, Some(Msg::Program(ProgramMsg::Release))));
    }
}

#[test]
fn escape_in_the_editor_cancels_the_editor_and_not_the_main_window() {
    let editor = window::Id::unique();
    let got = shortcuts::filter(
        key(
            keyboard::Key::Named(Named::Escape),
            keyboard::Modifiers::default(),
        ),
        event::Status::Ignored,
        editor,
        Tab::Hymns,
        Some(editor),
    );
    assert!(matches!(got, Some(Msg::Editor(EditorMsg::Cancel))));
}

#[test]
fn the_editor_keys_give_editor_messages() {
    let editor = window::Id::unique();
    let cmd = keyboard::Modifiers::COMMAND;
    let send = |k, m| {
        shortcuts::filter(
            key(k, m),
            event::Status::Captured,
            editor,
            Tab::Hymns,
            Some(editor),
        )
    };
    let ch = |c: &str| keyboard::Key::Character(c.into());
    assert!(matches!(
        send(ch("s"), cmd),
        Some(Msg::Editor(EditorMsg::Save))
    ));
    assert!(matches!(
        send(ch("w"), cmd),
        Some(Msg::Editor(EditorMsg::CloseAsked))
    ));
    let tab = keyboard::Key::Named(Named::Tab);
    assert!(matches!(
        send(tab.clone(), keyboard::Modifiers::default()),
        Some(Msg::Editor(EditorMsg::Focus(true)))
    ));
    assert!(matches!(
        send(tab, keyboard::Modifiers::SHIFT),
        Some(Msg::Editor(EditorMsg::Focus(false)))
    ));
}

#[test]
fn the_same_keys_still_work_in_the_operator_window() {
    let (editor, operator) = (window::Id::unique(), window::Id::unique());
    let got = shortcuts::filter(
        key(
            keyboard::Key::Character("b".into()),
            keyboard::Modifiers::default(),
        ),
        event::Status::Ignored,
        operator,
        Tab::Hymns,
        Some(editor),
    );
    assert!(matches!(got, Some(Msg::LiveBlank)));
}

#[test]
fn opening_the_editor_makes_one_window_with_the_boxes_of_the_hymn() {
    let (_d, app) = opened();
    let e = app.editor.as_ref().unwrap();
    assert_ne!(e.window, app.operator);
    assert_eq!(e.boxes.len(), edits::boxes(&e.draft).len());
    assert!(!editor::dirty(e));
    assert_eq!(e.focus, 0, "slide 1 is the first lyric slide and so box 0");
    let title = app.title(e.window);
    assert!(title.contains(&app.core.strings.editor_hymn_title));
}

#[test]
fn a_second_open_while_clean_loads_the_other_hymn_in_the_same_window() {
    let (_d, mut app) = opened();
    let w = app.editor.as_ref().unwrap().window;
    let other = another_hymn_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(other.clone(), 0)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!((e.window, e.hymn.clone()), (w, other));
}

#[test]
fn a_second_open_while_changed_loads_nothing_and_says_so() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let first = app.editor.as_ref().unwrap().hymn.clone();
    let other = another_hymn_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(other, 0)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.hymn, first);
    assert!(e.busy_until.is_some());
}

#[test]
fn a_hymn_with_chords_opens_no_editor() {
    let (d, mut app) = text_app();
    let path = d.path().join("702.txt");
    std::fs::write(&path, "Title: Cor\n\n[Verse 1]\n[G]Slavă [D]Ție\n").unwrap();
    let hymns = sda_core::index::refresh_index(d.path(), "test", &[]);
    app.core.searcher = Some(sda_core::search::Searcher::new(hymns));
    let _ = app.update(ed(EditorMsg::OpenHymn(path, 1)));
    assert!(app.editor.is_none());
    assert_eq!(
        app.status.notice.as_deref(),
        Some(app.core.strings.editor_lossy.as_str())
    );
}

#[test]
fn closing_a_clean_editor_closes_it() {
    let (_d, mut app) = opened();
    let _ = app.update(ed(EditorMsg::CloseAsked));
    assert!(app.editor.is_none());
}

#[test]
fn closing_a_changed_editor_asks_and_keep_goes_back() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    for msg in [EditorMsg::CloseAsked, EditorMsg::Cancel] {
        let _ = app.update(ed(msg));
        assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Close)));
        let _ = app.update(ed(EditorMsg::Keep));
        let e = app.editor.as_ref().unwrap();
        assert!(e.ask.is_none() && editor::dirty(e));
    }
}

#[test]
fn discard_closes_the_editor_and_writes_nothing() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    let _ = app.update(ed(EditorMsg::Discard));
    assert!(app.editor.is_none());
    assert!(
        !app.core.paths.edits_dir.exists()
            || std::fs::read_dir(&app.core.paths.edits_dir)
                .unwrap()
                .next()
                .is_none()
    );
}

#[test]
fn closing_the_main_window_with_a_changed_editor_does_not_quit() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    assert!(editor::holds_quit(&mut app));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Quit)));
    let _ = app.update(ed(EditorMsg::Keep));
    assert!(app.editor.as_ref().unwrap().ask.is_none());
}

#[test]
fn closing_the_main_window_with_a_clean_editor_or_none_quits_as_today() {
    let (_d, mut app) = opened();
    assert!(!editor::holds_quit(&mut app));
    let mut app = App::for_test();
    assert!(!editor::holds_quit(&mut app));
}

#[test]
fn a_close_request_of_each_window_reaches_the_editor() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(Msg::CloseRequested(app.operator));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Quit)));
    let (_d, mut app) = opened();
    let id = app.editor.as_ref().unwrap().window;
    let _ = app.update(Msg::CloseRequested(id));
    assert!(app.editor.is_none());
}

#[test]
fn the_letters_follow_the_language_of_the_hymnal() {
    assert_eq!(
        editor::letters("ro"),
        ['ă', 'â', 'î', 'ș', 'ț', 'Ă', 'Â', 'Î', 'Ș', 'Ț', '’']
    );
    assert_eq!(
        editor::letters("it"),
        ['à', 'è', 'é', 'ì', 'ò', 'ù', 'À', 'È', 'É', 'Ì', 'Ò', 'Ù']
    );
    assert!(editor::letters("en").is_empty());
    assert!(editor::letters("xx").is_empty());
}

#[test]
fn the_romanian_row_uses_the_comma_forms() {
    let row = editor::letters("ro");
    assert!(row.contains(&'\u{0219}') && row.contains(&'\u{021B}'));
    assert!(
        !row.contains(&'\u{015F}') && !row.contains(&'\u{0163}'),
        "no cedilla forms"
    );
}

#[test]
fn a_letter_goes_into_the_box_that_had_the_focus_last() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 1, "a");
    let _ = app.update(ed(EditorMsg::Letter('ș')));
    let e = app.editor.as_ref().unwrap();
    assert!(e.boxes[1].text().starts_with("aș"));
    assert_eq!(e.boxes[0].text().trim_end(), e.clean[0]);
    assert_eq!(e.focus, 1);
}

#[test]
fn the_editor_shows_one_box_per_slide_with_captions_and_the_changed_mark() {
    let (_d, mut app) = opened();
    let s = app.core.strings.clone();
    {
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find(s.editor_hymn_title.as_str()).is_ok());
        assert!(ui.find(s.editor_unsaved.as_str()).is_err());
    }
    type_in_box(&mut app, 0, "x");
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_unsaved.as_str()).is_ok());
    assert!(ui.find(s.editor_changed.as_str()).is_ok());
}

#[test]
fn an_empty_box_turns_save_off_and_says_why() {
    let (_d, mut app) = opened();
    clear_box(&mut app, 0);
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_empty_slide.as_str()).is_ok());
    let _ = ui.click(s.save.as_str());
    assert!(
        ui.into_messages()
            .all(|m| !matches!(m, Msg::Editor(EditorMsg::Save)))
    );
}

#[test]
fn tab_moves_to_the_next_box_and_never_types() {
    let (_d, mut app) = opened();
    let _ = app.update(ed(EditorMsg::Focus(true)));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(e.focus, 1);
    assert!(!editor::dirty(e));
}

#[test]
fn a_romanian_hymnal_shows_the_romanian_letters_and_a_user_folder_follows_the_app() {
    let (_d, mut app) = opened();
    {
        let e = app.editor.as_ref().unwrap();
        assert_eq!(editor::language(&app, e), "en");
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find("ș").is_err());
    }
    app.core.cfg.libraries[0].code = Some("ro_imnuri".into());
    let e = app.editor.as_ref().unwrap();
    assert_eq!(editor::language(&app, e), "ro");
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find("ș").is_ok());
}
