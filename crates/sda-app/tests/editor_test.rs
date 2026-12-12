use iced::keyboard::key::Named;
use iced::widget::text_editor;
use iced::{Event, event, keyboard, mouse, window};
use iced_test::{Simulator, selector};
use sda_app::msg::{BibleMsg, EditorMsg, ProgramMsg};
use sda_app::state::editor::{self, Ask, HymnEdit};
use sda_app::{App, Msg, Tab, shortcuts, workers};
use sda_core::edits;
use sda_core::library::Library;
use sda_core::program::Point;
use sda_core::resolve::SlideContent;
use std::path::{Path, PathBuf};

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

fn hymn(app: &App) -> &HymnEdit {
    app.editor.as_ref().unwrap().hymn().expect("a hymn editor")
}

fn selected_path(app: &App) -> PathBuf {
    let idx = app.present.hits[app.present.selected.unwrap()];
    let s = app.core.searcher.as_ref().unwrap();
    s.entry(idx).unwrap().path.clone()
}

fn another_hymn_path(app: &App) -> PathBuf {
    let s = app.core.searcher.as_ref().unwrap();
    let first = &hymn(app).hymn;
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
    let h = e.hymn().unwrap();
    assert_ne!(e.window, app.operator);
    assert_eq!(h.boxes.len(), edits::boxes(&h.draft).len());
    assert!(!editor::dirty(e));
    assert_eq!(h.focus, 0, "slide 1 is the first lyric slide and so box 0");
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
    let h = e.hymn().unwrap();
    assert_eq!((e.window, h.hymn.clone()), (w, other));
}

#[test]
fn a_second_open_while_changed_loads_nothing_and_says_so() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let first = hymn(&app).hymn.clone();
    let other = another_hymn_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(other, 0)));
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    assert_eq!(h.hymn, first);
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
    let h = e.hymn().unwrap();
    assert!(h.boxes[1].text().starts_with("aș"));
    assert_eq!(h.boxes[0].text().trim_end(), h.clean[0]);
    assert_eq!(h.focus, 1);
}

#[test]
fn the_editor_shows_one_box_per_slide_with_captions_and_the_changed_mark() {
    let (_d, mut app) = opened();
    let s = app.core.strings.clone();
    {
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find(s.editor_hymn_title.as_str()).is_ok());
        assert!(ui.find(s.editor_unsaved.as_str()).is_err());
        // Hymn 700 has a title slide, then Verse 1 and Chorus.
        for caption in ["1 · VERSE 1", "2 · CHORUS"] {
            assert!(ui.find(caption).is_ok(), "caption {caption}");
        }
        for i in 0..2 {
            assert!(ui.find(selector::id(editor::box_id(i))).is_ok(), "box {i}");
        }
        assert!(
            ui.find(selector::id(editor::box_id(2))).is_err(),
            "no box 2"
        );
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
    let h = e.hymn().unwrap();
    assert_eq!(h.focus, 1);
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

/// Run the save the worker would run and land its result.
fn run_editor_save(app: &mut App) {
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    let hymn = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .hymn_at(&h.hymn)
        .unwrap()
        .clone();
    let lib = app.core.cfg.libraries[0].clone();
    let linked = app.core.searcher.as_ref().unwrap().fix_of(&h.hymn);
    let r = workers::save_fix(
        &app.core.paths.edits_dir,
        &lib,
        &hymn,
        &h.draft,
        linked,
        &app.core.strings,
    );
    let _ = app.update(ed(EditorMsg::Saved(r)));
}

/// Run the reset the worker would run and land its result.
fn run_editor_reset(app: &mut App) {
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    let lib = app.core.cfg.libraries[0].clone();
    let linked = app.core.searcher.as_ref().unwrap().fix_of(&h.hymn);
    let missing = app.core.strings.editor_no_fix.clone();
    let r = workers::reset_fix(&app.core.paths.edits_dir, &lib, &h.hymn, linked, missing);
    let _ = app.update(ed(EditorMsg::ResetDone(r)));
}

/// Index the test libraries again the way the reindex worker does.
fn reindex_now(app: &mut App) {
    let libs = app.core.cfg.libraries.clone();
    let hymns = libs
        .iter()
        .flat_map(|l| sda_core::index::refresh_index(Path::new(&l.path), &l.name, &[]))
        .collect();
    let h = workers::searcher(hymns, &libs, &app.core.paths.edits_dir);
    let g = app.core.next_index_gen();
    let _ = app.update(Msg::Reindexed(g, Ok(h)));
}

/// Save the open editor the way the worker would and land its result.
fn save_now(app: &mut App) {
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.as_ref().unwrap().saving);
    run_editor_save(app);
    reindex_now(app);
}

#[test]
fn save_writes_the_fix_closes_the_editor_and_marks_the_hymn() {
    let (_d, mut app) = opened();
    let path = hymn(&app).hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert!(app.editor.is_none());
    let s = app.core.searcher.as_ref().unwrap();
    assert!(s.is_edited(&path));
    let idx = app.present.hits[app.present.selected.unwrap()];
    assert!(
        s.entry(idx).unwrap().slides[1]
            .plain_text()
            .starts_with("Zz ")
    );
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find(app.core.strings.edited_tag.as_str()).is_ok());
    assert!(ui.find("Saved 700").is_ok(), "the chip in the top bar");
}

/// The text the preview scene of slide `slide` of the selected hymn draws.
fn scene_text(app: &App, slide: usize) -> String {
    let scene = sda_app::state::present::slide_scene(app, slide, (320, 180)).expect("a scene");
    let Some(sda_render::Layer::Text(resolved)) = &scene.current else {
        panic!("text layer");
    };
    resolved
        .boxes
        .iter()
        .flat_map(|b| &b.lines)
        .map(|l| l.runs.iter().map(|r| r.text.as_str()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_preview_draws_the_saved_fix_and_the_hymnal_text_after_a_reset() {
    let (_d, mut app) = opened();
    let path = hymn(&app).hymn.clone();
    let before = scene_text(&app, 1);
    assert!(before.starts_with("Har mare"), "{before}");
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    let saved = scene_text(&app, 1);
    assert!(saved.starts_with("Zz "), "{saved}");
    let _ = app.update(ed(EditorMsg::OpenHymn(path, 1)));
    run_editor_reset(&mut app);
    reindex_now(&mut app);
    let reset = scene_text(&app, 1);
    assert_eq!(reset, before);
}

#[test]
fn a_fix_of_the_live_hymn_shows_at_once_on_the_same_slide_with_no_transition() {
    let (_d, mut app) = opened();
    let _ = app.update(Msg::GoLiveAt(1));
    app.live.started = None;
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert_eq!(app.live.present.index, 1);
    assert!(app.live.started.is_none());
    match app.live.present.current() {
        Some(SlideContent::Styled(s)) => assert!(s.plain_text().starts_with("Zz ")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_fix_of_a_live_hymn_point_shows_at_once_too() {
    let (_d, mut app) = text_app();
    let h = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .hymn_at(&selected_path(&app))
        .unwrap()
        .clone();
    let point = Point::Hymn {
        path: h.path.clone(),
        number: h.number.clone(),
        title: h.title.clone(),
        library: h.library.clone(),
    };
    let _ = app.update(Msg::Program(ProgramMsg::AddPoint(point)));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(ed(EditorMsg::OpenHymn(h.path.clone(), 1)));
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert_eq!(app.live.present.point, Some(id));
    assert_eq!(app.live.present.index, 1);
    match app.live.present.current() {
        Some(SlideContent::Styled(s)) => assert!(s.plain_text().starts_with("Zz ")),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_live_hymn_shown_as_original_pages_is_not_swapped() {
    let (_d, mut app) = opened();
    let _ = app.update(Msg::GoLive);
    let pages = vec![
        SlideContent::Bitmap("/c/1.png".into()),
        SlideContent::Bitmap("/c/2.png".into()),
        SlideContent::Bitmap("/c/3.png".into()),
    ];
    app.live.replace_slides(pages.clone(), 0);
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert_eq!(app.live.present.slides, pages);
}

#[test]
fn a_failed_save_keeps_the_text_and_shows_the_error() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(ed(EditorMsg::Saved(Err("disk full".into()))));
    let e = app.editor.as_ref().unwrap();
    assert!(!e.saving && editor::dirty(e));
    assert!(e.error.as_deref().unwrap().contains("disk full"));
    type_in_box(&mut app, 0, "y");
    assert!(
        app.editor.as_ref().unwrap().error.is_none(),
        "the error goes with the next edit"
    );
}

#[test]
fn a_letter_click_clears_the_save_error() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(ed(EditorMsg::Saved(Err("disk full".into()))));
    assert!(app.editor.as_ref().unwrap().error.is_some());
    let _ = app.update(ed(EditorMsg::Letter('ș')));
    assert!(app.editor.as_ref().unwrap().error.is_none());
}

#[test]
fn a_failed_save_after_the_quit_question_keeps_lumen_open_and_shows_the_error() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    assert!(editor::holds_quit(&mut app));
    let _ = app.update(ed(EditorMsg::SaveAndClose));
    let _ = app.update(ed(EditorMsg::Saved(Err("disk full".into()))));
    let e = app.editor.as_ref().unwrap();
    assert!(
        e.ask.is_none(),
        "the footer shows the error, not the question"
    );
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find("Could not save. disk full").is_ok());
}

#[test]
fn a_line_the_song_format_reads_as_a_mark_is_refused_with_a_message() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "[Refren]\n");
    let _ = app.update(ed(EditorMsg::Save));
    run_editor_save(&mut app);
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    assert!(e.error.is_some());
    assert!(!app.core.searcher.as_ref().unwrap().is_edited(&h.hymn));
}

#[test]
fn reset_asks_then_brings_the_hymnal_text_back() {
    let (_d, mut app) = opened();
    let path = hymn(&app).hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    let _ = app.update(ed(EditorMsg::OpenHymn(path.clone(), 1)));
    let _ = app.update(ed(EditorMsg::ResetAsk));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Reset)));
    let _ = app.update(ed(EditorMsg::Reset));
    run_editor_reset(&mut app);
    reindex_now(&mut app);
    assert!(app.editor.is_none());
    let s = app.core.searcher.as_ref().unwrap();
    assert!(!s.is_edited(&path));
    assert!(
        !s.hymn_at(&path).unwrap().slides[1]
            .plain_text()
            .starts_with("Zz ")
    );
    let mut ui = Simulator::new(app.view_operator());
    assert!(ui.find("Restored 700").is_ok(), "the chip in the top bar");
}

/// Guard: the footer of Task 3 already turns Reset off with no fix.
#[test]
fn reset_is_off_for_a_hymn_with_no_fix() {
    let (_d, app) = opened();
    let mut ui = Simulator::new(app.view_editor());
    let _ = ui.click(app.core.strings.reset.as_str());
    assert!(
        ui.into_messages()
            .all(|m| !matches!(m, Msg::Editor(EditorMsg::ResetAsk)))
    );
}

#[test]
fn a_right_click_on_a_thumbnail_and_the_edit_button_open_the_editor() {
    let (_d, mut app) = text_app();
    let _ = app.update(Msg::EditHymn(2));
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    assert_eq!(h.hymn, selected_path(&app));
    assert_eq!(h.focus, 1, "thumbnail 2 is the second lyric slide");
    let (_d2, app2) = text_app();
    // The size the operator window opens at.
    let size = iced::Size::new(1280.0, 800.0);
    let mut ui = Simulator::with_size(iced::Settings::default(), size, app2.view_operator());
    ui.click(app2.core.strings.edit.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(msgs.iter().any(|m| matches!(m, Msg::EditHymn(_))));
}

#[test]
fn the_edit_button_opens_the_editor_at_the_smallest_window_in_every_language() {
    use sda_core::i18n::Language;
    let size = iced::Size::new(960.0, 640.0);
    for lang in [Language::En, Language::It, Language::Ro] {
        let (_d, mut app) = text_app();
        app.core.strings = sda_core::i18n::Strings::for_language(lang);
        let s = app.core.strings.clone();
        for label in [&s.go_live, &s.program_add_to] {
            let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
            ui.click(label.as_str()).unwrap();
            assert!(
                ui.into_messages().next().is_some(),
                "{lang:?} {label} is cut"
            );
        }
        let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
        ui.click(s.edit.as_str()).unwrap();
        let msgs: Vec<Msg> = ui.into_messages().collect();
        for m in msgs {
            let _ = app.update(m);
        }
        assert!(app.editor.is_some(), "{lang:?} Edit is cut");
    }
}

#[test]
fn a_right_click_never_moves_the_projector() {
    let (_d, mut app) = text_app();
    let _ = app.update(Msg::GoLive);
    let before = app.live.present.clone();
    let _ = app.update(Msg::EditHymn(2));
    assert_eq!(app.live.present, before);
}

#[test]
fn the_editor_scrolls_to_the_chosen_box() {
    assert_eq!(editor::scroll_y(0, 1), 0.0);
    assert_eq!(editor::scroll_y(0, 4), 0.0);
    assert_eq!(editor::scroll_y(3, 4), 1.0);
    assert!((editor::scroll_y(1, 4) - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn a_live_hymn_with_original_on_and_its_pages_still_loading_is_not_swapped() {
    use sda_app::state::present::ASIS_SIZE;
    let dir = tempfile::tempdir().unwrap();
    let fixtures = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../sda-core/tests/fixtures"
    ));
    std::fs::copy(fixtures.join("150.pptx"), dir.path().join("150.pptx")).unwrap();
    let mut app = App::for_test();
    app.core.cfg.libraries.push(Library {
        name: "test".into(),
        path: dir.path().to_string_lossy().into_owned(),
        enabled: true,
        ..Library::default()
    });
    app.core.converter = Some(sda_core::asis::Converter::LibreOffice("soffice".into()));
    reindex_now(&mut app);
    let _ = app.update(Msg::Search("150".into()));
    let path = selected_path(&app);
    let mtime = app
        .core
        .searcher
        .as_ref()
        .unwrap()
        .hymn_at(&path)
        .unwrap()
        .mtime;
    // Finished pages on disk that are not decoded yet.
    let cache = sda_core::asis::cache_dir_for(&app.core.paths.asis_cache, &path, mtime, ASIS_SIZE);
    std::fs::create_dir_all(&cache).unwrap();
    image::RgbaImage::new(4, 4)
        .save(cache.join("1.png"))
        .unwrap();
    std::fs::write(cache.join(".done"), "").unwrap();
    app.core.overrides.as_is.insert(path.clone(), true);
    let _ = app.update(Msg::GoLive);
    assert!(app.present.as_is_busy, "the pages are still loading");
    let before = app.live.present.slides.clone();
    let _ = app.update(ed(EditorMsg::OpenHymn(path.clone(), 1)));
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    assert!(app.core.searcher.as_ref().unwrap().is_edited(&path));
    assert_eq!(app.live.present.slides, before);
}

fn box_press(c: &str, m: keyboard::Modifiers) -> Option<text_editor::Binding<Msg>> {
    let k = keyboard::Key::Character(c.into());
    sda_app::view::editor::box_keys(text_editor::KeyPress {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        modifiers: m,
        text: Some(c.into()),
        status: text_editor::Status::Focused { is_hovered: false },
    })
}

#[test]
fn a_cmd_key_types_no_letter_into_a_box() {
    let cmd = keyboard::Modifiers::COMMAND;
    for c in ["s", "w", "z", "q"] {
        assert!(box_press(c, cmd).is_none(), "Cmd {c} typed into the box");
    }
    let plain = box_press("s", keyboard::Modifiers::default());
    assert!(matches!(plain, Some(text_editor::Binding::Insert('s'))));
    assert!(matches!(
        box_press("c", cmd),
        Some(text_editor::Binding::Copy)
    ));
    assert!(matches!(
        box_press("x", cmd),
        Some(text_editor::Binding::Cut)
    ));
    assert!(matches!(
        box_press("v", cmd),
        Some(text_editor::Binding::Paste)
    ));
    assert!(matches!(
        box_press("a", cmd),
        Some(text_editor::Binding::SelectAll)
    ));
    // AltGr reads as Ctrl and Alt on Windows and types letters such as ș.
    let altgr = keyboard::Modifiers::CTRL | keyboard::Modifiers::ALT;
    assert!(matches!(
        box_press("ș", altgr),
        Some(text_editor::Binding::Insert('ș'))
    ));
}

/// Every file under `dir`.
fn files_under(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .flat_map(|e| {
            let p = e.path();
            if p.is_dir() { files_under(&p) } else { vec![p] }
        })
        .collect()
}

/// Fix hymn 700, then move its file as a hymnal update would and reindex.
fn fixed_then_moved() -> (tempfile::TempDir, App, PathBuf) {
    let (d, mut app) = opened();
    let path = hymn(&app).hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    let moved = d.path().join("700-799").join("700.txt");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&path, &moved).unwrap();
    reindex_now(&mut app);
    assert!(app.core.searcher.as_ref().unwrap().is_edited(&moved));
    (d, app, moved)
}

#[test]
fn a_fix_that_followed_a_moved_file_opens_and_resets() {
    let (_d, mut app, moved) = fixed_then_moved();
    let _ = app.update(ed(EditorMsg::OpenHymn(moved.clone(), 1)));
    let e = app.editor.as_ref().unwrap();
    let h = e.hymn().unwrap();
    assert!(
        h.boxes[0].text().starts_with("Zz "),
        "the editor shows the fix"
    );
    let _ = app.update(ed(EditorMsg::ResetAsk));
    let _ = app.update(ed(EditorMsg::Reset));
    run_editor_reset(&mut app);
    reindex_now(&mut app);
    assert!(app.editor.is_none());
    let s = app.core.searcher.as_ref().unwrap();
    assert!(!s.is_edited(&moved));
    assert!(
        !s.hymn_at(&moved).unwrap().slides[1]
            .plain_text()
            .starts_with("Zz ")
    );
    assert!(files_under(&app.core.paths.edits_dir).is_empty());
}

#[test]
fn a_new_save_of_a_moved_fix_leaves_one_fix() {
    let (_d, mut app, moved) = fixed_then_moved();
    let _ = app.update(ed(EditorMsg::OpenHymn(moved.clone(), 1)));
    type_in_box(&mut app, 0, "Yy ");
    save_now(&mut app);
    assert_eq!(files_under(&app.core.paths.edits_dir).len(), 1);
    let s = app.core.searcher.as_ref().unwrap();
    assert!(
        s.hymn_at(&moved).unwrap().slides[1]
            .plain_text()
            .starts_with("Yy Zz ")
    );
}

#[test]
fn a_reset_that_finds_no_fix_says_so_and_keeps_the_editor() {
    let (_d, mut app, moved) = fixed_then_moved();
    let _ = app.update(ed(EditorMsg::OpenHymn(moved, 1)));
    for f in files_under(&app.core.paths.edits_dir) {
        std::fs::remove_file(f).unwrap();
    }
    let _ = app.update(ed(EditorMsg::ResetAsk));
    let _ = app.update(ed(EditorMsg::Reset));
    run_editor_reset(&mut app);
    let e = app.editor.as_ref().unwrap();
    assert_eq!(
        e.error.as_deref(),
        Some(app.core.strings.editor_no_fix.as_str())
    );
}

#[test]
fn a_refused_save_says_why_in_the_app_language() {
    let (_d, mut app) = opened();
    app.core.strings = sda_core::i18n::Strings::for_language(sda_core::i18n::Language::Ro);
    type_in_box(&mut app, 0, "[Refren]\n");
    let _ = app.update(ed(EditorMsg::Save));
    run_editor_save(&mut app);
    let s = &app.core.strings;
    let e = app.editor.as_ref().unwrap();
    assert_eq!(
        e.error.as_deref(),
        Some(s.editor_structure_fmt.replace("{}", "1").as_str())
    );
}

#[test]
fn a_save_of_a_hymn_gone_from_the_index_says_so_in_the_app_language() {
    let (_d, mut app) = opened();
    app.core.strings = sda_core::i18n::Strings::for_language(sda_core::i18n::Language::Ro);
    type_in_box(&mut app, 0, "x");
    app.core.searcher = Some(sda_core::search::Searcher::new(Vec::new()));
    let _ = app.update(ed(EditorMsg::Save));
    let e = app.editor.as_ref().unwrap();
    assert_eq!(
        e.error.as_deref(),
        Some(app.core.strings.editor_not_indexed.as_str())
    );
}

#[test]
fn a_close_while_saving_asks_nothing_and_discard_waits() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::Save));
    for msg in [EditorMsg::CloseAsked, EditorMsg::Cancel] {
        let _ = app.update(ed(msg));
        assert!(app.editor.as_ref().unwrap().ask.is_none());
    }
    // Save and close from the question keeps the question up while saving.
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    let _ = app.update(ed(EditorMsg::SaveAndClose));
    assert!(app.editor.as_ref().unwrap().saving);
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    let _ = ui.click(s.editor_discard.as_str());
    assert!(
        ui.into_messages()
            .all(|m| !matches!(m, Msg::Editor(EditorMsg::Discard)))
    );
    let _ = app.update(ed(EditorMsg::Discard));
    assert!(app.editor.is_some(), "the save is still running");
}

#[test]
fn a_save_that_lands_after_the_editor_is_gone_still_reindexes() {
    let (_d, mut app) = opened();
    type_in_box(&mut app, 0, "x");
    let _ = app.update(ed(EditorMsg::Save));
    app.editor = None;
    let before = app.core.index_gen;
    let _ = app.update(ed(EditorMsg::Saved(Ok(()))));
    assert!(app.core.index_gen > before, "a reindex started");
}

#[test]
fn a_plain_reindex_leaves_the_live_hymn_as_it_is() {
    let (d, mut app) = text_app();
    let _ = app.update(Msg::GoLiveAt(1));
    let before = app.live.present.slides.clone();
    std::fs::write(
        d.path().join("700.txt"),
        "Title: Har\n\n[Verse 1]\nHar nou\n\n[Chorus]\nSlavă\n",
    )
    .unwrap();
    reindex_now(&mut app);
    let s = app.core.searcher.as_ref().unwrap();
    let h = s.hymn_at(&selected_path(&app)).unwrap();
    assert!(
        h.slides[1].plain_text().starts_with("Har nou"),
        "the index has the new text"
    );
    assert_eq!(app.live.present.slides, before);
}

/// A clean editor that runs a reset of hymn 700.
fn resetting() -> (tempfile::TempDir, App) {
    let (d, mut app) = opened();
    let path = hymn(&app).hymn.clone();
    type_in_box(&mut app, 0, "Zz ");
    save_now(&mut app);
    let _ = app.update(ed(EditorMsg::OpenHymn(path, 1)));
    let _ = app.update(ed(EditorMsg::ResetAsk));
    let _ = app.update(ed(EditorMsg::Reset));
    let e = app.editor.as_ref().unwrap();
    assert!(e.saving && !editor::dirty(e));
    (d, app)
}

#[test]
fn an_open_while_a_reset_runs_loads_nothing_and_says_so() {
    let (_d, mut app) = resetting();
    let first = hymn(&app).hymn.clone();
    let other = another_hymn_path(&app);
    let _ = app.update(ed(EditorMsg::OpenHymn(other, 0)));
    assert_eq!(hymn(&app).hymn, first);
    assert!(app.editor.as_ref().unwrap().busy_until.is_some());
    let _ = app.update(ed(EditorMsg::NewText("Anunț".into())));
    assert_eq!(hymn(&app).hymn, first, "no text slide either");
    run_editor_reset(&mut app);
    assert!(app.editor.is_none(), "the reset closes its own editor");
}
