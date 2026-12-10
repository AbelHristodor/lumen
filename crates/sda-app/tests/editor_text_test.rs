//! The editor window for a text slide: two boxes with bold and color, a
//! background and a preview.

use iced::widget::text_editor;
use iced::{Event, event, keyboard, mouse, window};
use iced_test::Simulator;
use sda_app::msg::{EditorMsg, ProgramMsg};
use sda_app::state::editor::{self, Ask, Content, TextEdit};
use sda_app::{App, Msg, Tab, shortcuts};
use sda_core::program::{Look, Point};
use sda_core::resolve::SlideContent;
use sda_core::theme::Rgba;

fn ed(m: EditorMsg) -> Msg {
    Msg::Editor(m)
}

fn type_body(app: &mut App, s: &str) {
    for c in s.chars() {
        let a = if c == '\n' {
            text_editor::Edit::Enter
        } else {
            text_editor::Edit::Insert(c)
        };
        let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Edit(a))));
    }
}

fn text_edit(app: &App) -> &TextEdit {
    match &app.editor.as_ref().unwrap().content {
        Content::Text(t) => t,
        _ => panic!("not a text slide"),
    }
}

fn new_slide(title: &str) -> App {
    let mut app = App::for_test();
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(ed(EditorMsg::NewText(title.into())));
    app
}

/// The message the Delete key sends on the Program tab.
fn remove_selected(app: &mut App) {
    let _ = app.update(Msg::Program(ProgramMsg::RemoveSelected));
}

#[test]
fn a_new_text_slide_opens_with_the_typed_title_and_adds_nothing_yet() {
    let app = new_slide("Anunț");
    let t = text_edit(&app);
    assert_eq!(t.title.text().trim_end(), "Anunț");
    assert!(t.item.is_none());
    assert_eq!(app.program.deck.len(), 0);
}

#[test]
fn save_adds_the_slide_after_the_selected_row_and_cancel_adds_nothing() {
    let mut app = new_slide("Anunț");
    type_body(&mut app, "Ora 10");
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.is_none());
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(
        app.program.deck.items()[0].point.text_title(),
        Some("Anunț")
    );
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    let _ = app.update(ed(EditorMsg::Discard));
    assert_eq!(app.program.deck.len(), 0);
}

#[test]
fn bold_with_nothing_selected_bolds_the_whole_body_and_again_turns_it_off() {
    let mut app = new_slide("");
    type_body(&mut app, "unu doi");
    let _ = app.update(ed(EditorMsg::Bold));
    assert!(text_edit(&app).body_block.all_bold(0..7));
    let _ = app.update(ed(EditorMsg::Bold));
    assert!(text_edit(&app).body_block.spans.is_empty());
}

#[test]
fn bold_acts_on_the_selected_word_only() {
    let mut app = new_slide("");
    type_body(&mut app, "unu doi");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Select(
        text_editor::Motion::WordLeft,
    ))));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(4..7));
    let _ = app.update(ed(EditorMsg::Bold));
    let b = &text_edit(&app).body_block;
    assert!(b.all_bold(4..7) && !b.all_bold(0..7));
}

#[test]
fn typing_after_a_bold_word_keeps_the_span_on_its_word() {
    let mut app = new_slide("");
    type_body(&mut app, "unu");
    let _ = app.update(ed(EditorMsg::Bold));
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Move(
        text_editor::Motion::DocumentStart,
    ))));
    type_body(&mut app, "X ");
    let b = &text_edit(&app).body_block;
    assert_eq!(
        b.runs(),
        [
            ("X ".to_string(), false, None),
            ("unu".to_string(), true, None)
        ]
    );
}

#[test]
fn a_color_and_plain_act_on_the_block_with_the_cursor() {
    let red = Rgba {
        r: 255,
        g: 0,
        b: 0,
        a: 255,
    };
    let mut app = new_slide("Titlu");
    type_body(&mut app, "text");
    let _ = app.update(ed(EditorMsg::Color(red)));
    assert_eq!(text_edit(&app).body_block.runs()[0].2, Some(red));
    assert!(text_edit(&app).title_block.spans.is_empty());
    let _ = app.update(ed(EditorMsg::Plain));
    assert!(text_edit(&app).body_block.spans.is_empty());
}

#[test]
fn selection_offsets_count_characters_across_lines_and_romanian_letters() {
    let mut app = new_slide("");
    type_body(&mut app, "Școală\nțară");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Select(
        text_editor::Motion::WordLeft,
    ))));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(7..11));
}

#[test]
fn a_selection_made_forward_across_a_line_break_or_with_select_all_counts_characters() {
    let mut app = new_slide("");
    type_body(&mut app, "ab\nșț");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::SelectAll)));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(0..5));
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Move(
        text_editor::Motion::DocumentStart,
    ))));
    assert_eq!(editor::selection(&text_edit(&app).body), None);
    for _ in 0..4 {
        let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Select(
            text_editor::Motion::Right,
        ))));
    }
    assert_eq!(editor::selection(&text_edit(&app).body), Some(0..4));
}

fn body_action(app: &mut App, a: text_editor::Action, times: usize) {
    for _ in 0..times {
        let _ = app.update(ed(EditorMsg::BodyEdit(a.clone())));
    }
}

fn mv(m: text_editor::Motion) -> text_editor::Action {
    text_editor::Action::Move(m)
}

fn sel(m: text_editor::Motion) -> text_editor::Action {
    text_editor::Action::Select(m)
}

#[test]
fn a_backward_selection_across_a_line_break_gives_the_forward_range() {
    use text_editor::Motion::{DocumentEnd, DocumentStart, Left, Right};
    // a ș \n b ț ' ' c: the break counts as one character.
    let mut app = new_slide("");
    type_body(&mut app, "aș\nbț c");
    body_action(&mut app, mv(DocumentEnd), 1);
    body_action(&mut app, sel(Left), 6);
    let back = editor::selection(&text_edit(&app).body);
    assert_eq!(back, Some(1..7), "from the end back to after a");
    body_action(&mut app, mv(DocumentStart), 1);
    body_action(&mut app, mv(Right), 1);
    body_action(&mut app, sel(Right), 6);
    assert_eq!(editor::selection(&text_edit(&app).body), back);
}

#[test]
fn a_backward_selection_after_a_quote_mark_counts_characters() {
    use text_editor::Motion::{DocumentEnd, Left};
    let mut app = new_slide("");
    type_body(&mut app, "ș’ x\nțară");
    body_action(&mut app, mv(DocumentEnd), 1);
    body_action(&mut app, sel(Left), 7);
    // ș ’ ' ' x \n ț a r ă: nine characters, the last seven are " x\nțară".
    assert_eq!(editor::selection(&text_edit(&app).body), Some(2..9));
}

#[test]
fn bold_on_a_backward_selection_bolds_exactly_that_text() {
    use text_editor::Motion::{DocumentEnd, Left};
    let mut app = new_slide("");
    type_body(&mut app, "Școală\nțară mare");
    body_action(&mut app, mv(DocumentEnd), 1);
    body_action(&mut app, mv(Left), 5);
    body_action(&mut app, sel(Left), 4);
    let _ = app.update(ed(EditorMsg::Bold));
    assert_eq!(
        text_edit(&app).body_block.runs(),
        [
            ("Școală\n".to_string(), false, None),
            ("țară".to_string(), true, None),
            (" mare".to_string(), false, None),
        ]
    );
    // Then a backward selection that crosses the break.
    let _ = app.update(ed(EditorMsg::Plain));
    body_action(&mut app, mv(DocumentEnd), 1);
    body_action(&mut app, mv(Left), 7);
    body_action(&mut app, sel(Left), 6);
    let _ = app.update(ed(EditorMsg::Bold));
    assert_eq!(
        text_edit(&app).body_block.runs(),
        [
            ("Șco".to_string(), false, None),
            ("ală\nța".to_string(), true, None),
            ("ră mare".to_string(), false, None),
        ]
    );
}

#[test]
fn a_double_click_word_selection_gives_the_offsets_of_the_word() {
    let mut app = new_slide("");
    type_body(&mut app, "doi doi");
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::Move(
        text_editor::Motion::Left,
    ))));
    let _ = app.update(ed(EditorMsg::BodyEdit(text_editor::Action::SelectWord)));
    assert_eq!(editor::selection(&text_edit(&app).body), Some(4..7));
    let _ = app.update(ed(EditorMsg::Bold));
    let b = &text_edit(&app).body_block;
    assert!(b.all_bold(4..7) && !b.all_bold(0..3));
}

#[test]
fn enter_in_the_title_is_dropped() {
    let mut app = new_slide("A");
    let _ = app.update(ed(EditorMsg::TitleEdit(text_editor::Action::Edit(
        text_editor::Edit::Enter,
    ))));
    assert!(!text_edit(&app).title.text().trim_end().contains('\n'));
    assert_eq!(text_edit(&app).title_block.text, "A");
}

#[test]
fn save_is_off_while_title_and_body_are_empty() {
    let app = new_slide("");
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    let _ = ui.click(s.program_add_to.as_str());
    assert!(
        ui.into_messages()
            .all(|m| !matches!(m, Msg::Editor(EditorMsg::Save)))
    );
}

#[test]
fn a_new_slide_from_the_add_box_can_be_added_at_once() {
    let app = new_slide("Anunț");
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    ui.click(s.program_add_to.as_str()).unwrap();
    assert!(
        ui.into_messages()
            .any(|m| matches!(m, Msg::Editor(EditorMsg::Save)))
    );
}

fn saved_slide(title: &str) -> App {
    let mut app = new_slide(title);
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.is_none());
    app
}

#[test]
fn a_saved_slide_opens_clean_with_save_off_and_no_unsaved_mark() {
    let mut app = saved_slide("Anunț");
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    let e = app.editor.as_ref().unwrap();
    assert!(!editor::dirty(e));
    assert_eq!(text_edit(&app).item, Some(app.program.deck.items()[0].id));
    let s = app.core.strings.clone();
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_unsaved.as_str()).is_err());
    let _ = ui.click(s.save.as_str());
    assert!(
        ui.into_messages()
            .all(|m| !matches!(m, Msg::Editor(EditorMsg::Save)))
    );
    type_body(&mut app, "x");
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(s.editor_unsaved.as_str()).is_ok());
}

#[test]
fn save_of_a_new_slide_goes_after_the_selected_row() {
    let mut app = saved_slide("A");
    let _ = app.update(ed(EditorMsg::NewText("B".into())));
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    let _ = app.update(ed(EditorMsg::NewText("C".into())));
    let _ = app.update(ed(EditorMsg::Save));
    let titles: Vec<_> = app
        .program
        .deck
        .items()
        .iter()
        .map(|i| i.point.text_title().unwrap().to_string())
        .collect();
    assert_eq!(titles, ["A", "C", "B"]);
}

#[test]
fn saving_an_existing_slide_replaces_its_point_in_place() {
    let mut app = saved_slide("A");
    let _ = app.update(ed(EditorMsg::NewText("B".into())));
    let _ = app.update(ed(EditorMsg::Save));
    let id = app.program.deck.items()[0].id;
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    type_body(&mut app, "Ora 10");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/p/a.jpg".into()))));
    let _ = app.update(ed(EditorMsg::Save));
    let items = app.program.deck.items();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, id);
    match &items[0].point {
        Point::Text { body, look, .. } => {
            assert_eq!(body.text.trim_end(), "Ora 10");
            assert_eq!(
                *look,
                Look::Picture {
                    path: "/p/a.jpg".into()
                }
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        items[0].note.as_deref(),
        Some(app.core.strings.picture_missing_row.as_str()),
        "refresh_texts ran"
    );
    match &items[0].slides[..] {
        [SlideContent::Text { body, .. }] => assert_eq!(body.text.trim_end(), "Ora 10"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn saving_a_live_text_point_swaps_its_slide_in_place() {
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    app.live.started = None;
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    type_body(&mut app, "Ora 10");
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.live.started.is_none(), "no transition");
    match app.live.present.current() {
        Some(SlideContent::Text { body, .. }) => assert_eq!(body.text.trim_end(), "Ora 10"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn saving_a_live_text_point_gives_the_projector_its_new_look() {
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("a.png");
    image::RgbaImage::new(2, 2).save(&pic).unwrap();
    let mut app = saved_slide("Anunț");
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.own.is_none());
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    let _ = app.update(ed(EditorMsg::PictureChosen(Some(pic.clone()))));
    let _ = app.update(ed(EditorMsg::Save));
    let own = app.live.own.as_ref().expect("the look of the point");
    assert_eq!(own.background, sda_core::theme::Background::Image(pic));
}

#[test]
fn saving_a_text_point_that_is_not_live_leaves_the_projector() {
    let mut app = saved_slide("A");
    let _ = app.update(ed(EditorMsg::NewText("B".into())));
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(1)));
    let before = app.live.present.clone();
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    type_body(&mut app, "x");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/p/a.jpg".into()))));
    let _ = app.update(ed(EditorMsg::Save));
    assert_eq!(app.live.present, before);
    assert!(app.live.own.is_none());
}

#[test]
fn the_live_note_shows_while_the_slide_is_live() {
    let mut app = saved_slide("Anunț");
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    let note = app.core.strings.text_live_note.clone();
    {
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find(note.as_str()).is_err());
    }
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(note.as_str()).is_ok());
}

#[test]
fn an_editor_whose_point_was_removed_says_so_and_cannot_save() {
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::Save));
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    remove_selected(&mut app);
    assert!(text_edit(&app).gone);
    {
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find(app.core.strings.text_point_gone.as_str()).is_ok());
    }
    type_body(&mut app, "x");
    let _ = app.update(ed(EditorMsg::Save));
    assert!(app.editor.is_some(), "no save");
    assert!(app.program.deck.is_empty(), "nothing came back");
}

#[test]
fn a_picked_picture_and_a_picked_theme_change_the_look() {
    let mut app = new_slide("A");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/p/a.jpg".into()))));
    assert_eq!(
        text_edit(&app).look,
        Look::Picture {
            path: "/p/a.jpg".into()
        }
    );
    let _ = app.update(ed(EditorMsg::PictureChosen(None)));
    assert_eq!(
        text_edit(&app).look,
        Look::Picture {
            path: "/p/a.jpg".into()
        },
        "a canceled dialog changes nothing"
    );
    let _ = app.update(ed(EditorMsg::LookTheme("X".into())));
    assert_eq!(text_edit(&app).look, Look::Theme { name: "X".into() });
    let _ = app.update(ed(EditorMsg::LookLive));
    assert_eq!(text_edit(&app).look, Look::LiveTheme);
}

#[test]
fn a_missing_picture_warns_in_the_editor() {
    let mut app = new_slide("A");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/p/gone.jpg".into()))));
    let mut ui = Simulator::new(app.view_editor());
    assert!(ui.find(app.core.strings.picture_missing.as_str()).is_ok());
}

#[test]
fn a_changed_text_slide_asks_before_close_and_holds_the_quit() {
    let mut app = new_slide("");
    assert!(!editor::holds_quit(&mut app), "a new slide with no text");
    type_body(&mut app, "x");
    let _ = app.update(ed(EditorMsg::CloseAsked));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Close)));
    let _ = app.update(ed(EditorMsg::Keep));
    let _ = app.update(Msg::CloseRequested(app.operator));
    assert!(matches!(app.editor.as_ref().unwrap().ask, Some(Ask::Quit)));
}

#[test]
fn a_second_open_while_changed_loads_nothing_and_says_so() {
    let mut app = saved_slide("A");
    let _ = app.update(ed(EditorMsg::NewText("B".into())));
    type_body(&mut app, "x");
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    assert!(text_edit(&app).item.is_none(), "still the new slide");
    assert!(app.editor.as_ref().unwrap().busy_until.is_some());
}

#[test]
fn the_window_is_titled_by_the_slide() {
    let app = new_slide("");
    let id = app.editor.as_ref().unwrap().window;
    assert_eq!(app.title(id), app.core.strings.text_editor_title);
    let app = new_slide("Anunț");
    let id = app.editor.as_ref().unwrap().window;
    assert!(app.title(id).contains("Anunț"));
}

#[test]
fn the_letters_follow_the_app_language_and_go_into_the_box_with_the_cursor() {
    let mut app = new_slide("A");
    app.core.language = sda_core::i18n::Language::Ro;
    {
        let mut ui = Simulator::new(app.view_editor());
        assert!(ui.find("ș").is_ok());
    }
    type_body(&mut app, "b");
    let _ = app.update(ed(EditorMsg::Letter('ș')));
    let t = text_edit(&app);
    assert_eq!(t.body.text().trim_end(), "bș");
    assert_eq!(t.body_block.text.trim_end(), "bș");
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

#[test]
fn cmd_b_bolds_in_the_editor_window_and_nowhere_else() {
    let (editor, operator) = (window::Id::unique(), window::Id::unique());
    let b = || {
        key(
            keyboard::Key::Character("b".into()),
            keyboard::Modifiers::COMMAND,
        )
    };
    let got = shortcuts::filter(
        b(),
        event::Status::Captured,
        editor,
        Tab::Program,
        Some(editor),
    );
    assert!(matches!(got, Some(Msg::Editor(EditorMsg::Bold))));
    for status in [event::Status::Ignored, event::Status::Captured] {
        let got = shortcuts::filter(b(), status, operator, Tab::Program, Some(editor));
        assert!(got.is_none(), "{got:?}");
    }
}

#[test]
fn cmd_b_types_no_letter_into_a_box() {
    let k = keyboard::Key::Character("b".into());
    let got = sda_app::view::editor::box_keys(text_editor::KeyPress {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        modifiers: keyboard::Modifiers::COMMAND,
        text: Some("b".into()),
        status: text_editor::Status::Focused { is_hovered: false },
    });
    assert!(got.is_none());
}

fn right_click_at(ui: &mut Simulator<'_, Msg>, label: &str) {
    let at = ui.find(label).unwrap().bounds().center();
    ui.point_at(at);
    let _ = ui.simulate([
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
}

#[test]
fn a_right_click_on_the_row_and_the_edit_button_open_the_editor() {
    let mut app = saved_slide("Anunț");
    let size = iced::Size::new(1280.0, 800.0);
    let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
    right_click_at(&mut ui, "Anunț");
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::EditPoint(0)))),
        "{msgs:?}"
    );
    let _ = app.update(Msg::Program(ProgramMsg::Select(0)));
    let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
    ui.click(app.core.strings.edit.as_str()).unwrap();
    let msgs: Vec<Msg> = ui.into_messages().collect();
    assert!(
        msgs.iter()
            .any(|m| matches!(m, Msg::Program(ProgramMsg::EditPoint(0))))
    );
    for m in msgs {
        let _ = app.update(m);
    }
    assert!(text_edit(&app).item.is_some());
}

#[test]
fn edit_point_on_a_row_that_is_not_text_opens_nothing() {
    let mut app = App::for_test();
    let _ = app.update(Msg::Program(ProgramMsg::FilesChosen(vec!["a.jpg".into()])));
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    assert!(app.editor.is_none());
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(9)));
    assert!(app.editor.is_none());
}

#[test]
fn a_right_click_never_moves_the_projector() {
    let mut app = saved_slide("Anunț");
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    let before = app.live.present.clone();
    let _ = app.update(Msg::Program(ProgramMsg::EditPoint(0)));
    type_body(&mut app, "x");
    let _ = app.update(ed(EditorMsg::Bold));
    assert_eq!(app.live.present, before);
}

/// A text point whose picture is not on this computer.
fn with_missing_picture() -> App {
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some("/gone/a.jpg".into()))));
    let _ = app.update(ed(EditorMsg::Save));
    app
}

#[test]
fn locate_on_a_missing_picture_picks_a_new_one() {
    let mut app = with_missing_picture();
    let s = app.core.strings.clone();
    {
        let size = iced::Size::new(1280.0, 800.0);
        let mut ui = Simulator::with_size(iced::Settings::default(), size, app.view_operator());
        ui.click(s.program_locate.as_str()).unwrap();
        let msgs: Vec<Msg> = ui.into_messages().collect();
        assert!(
            msgs.iter()
                .any(|m| matches!(m, Msg::Program(ProgramMsg::Locate(0))))
        );
    }
    let task = app.update(Msg::Program(ProgramMsg::Locate(0)));
    assert!(task.units() > 0, "a file dialog");
    let dir = tempfile::tempdir().unwrap();
    let pic = dir.path().join("b.png");
    image::RgbaImage::new(2, 2).save(&pic).unwrap();
    let id = app.program.deck.items()[0].id;
    let _ = app.update(Msg::Program(ProgramMsg::Located(id, Some(pic.clone()))));
    let item = &app.program.deck.items()[0];
    match &item.point {
        Point::Text { look, .. } => assert_eq!(*look, Look::Picture { path: pic }),
        other => panic!("{other:?}"),
    }
    assert!(item.note.is_none(), "the warning is gone");
}

#[test]
fn locate_with_a_file_that_is_no_picture_changes_nothing() {
    let mut app = with_missing_picture();
    let id = app.program.deck.items()[0].id;
    let _ = app.update(Msg::Program(ProgramMsg::Located(
        id,
        Some("/x/a.mp3".into()),
    )));
    match &app.program.deck.items()[0].point {
        Point::Text { look, .. } => assert_eq!(
            *look,
            Look::Picture {
                path: "/gone/a.jpg".into()
            }
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_text_point_with_a_missing_picture_still_goes_live_on_the_live_theme() {
    let mut app = with_missing_picture();
    let _ = app.update(Msg::Program(ProgramMsg::GoLiveAt(0)));
    assert!(app.live.present.is_loaded());
    assert!(app.live.own.is_none());
}

fn png(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    image::RgbaImage::new(4, 4).save(&p).unwrap();
    p
}

fn loaded(path: &std::path::Path) -> Msg {
    let img = std::sync::Arc::new(image::open(path).unwrap().to_rgba8());
    Msg::Program(ProgramMsg::PictureLoaded(
        path.to_path_buf(),
        Ok(sda_app::msg::program::LoadedImage {
            full: img.clone(),
            thumb: img,
        }),
    ))
}

#[test]
fn the_editor_preview_keeps_one_slide_until_something_changes() {
    let d = tempfile::tempdir().unwrap();
    let pic = png(d.path(), "a.png");
    let mut app = new_slide("Anunț");
    let slide = |app: &App| editor::preview_slide(app, text_edit(app)).expect("a slide");
    let first = slide(&app);
    let _ = app.update(Msg::Tick(std::time::Instant::now()));
    assert!(
        std::sync::Arc::ptr_eq(&first, &slide(&app)),
        "a redraw with no change"
    );
    type_body(&mut app, "x");
    let typed = slide(&app);
    assert!(!std::sync::Arc::ptr_eq(&first, &typed), "an edit");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some(pic))));
    let looked = slide(&app);
    assert!(!std::sync::Arc::ptr_eq(&typed, &looked), "a look");
    let other = app
        .core
        .themes
        .iter()
        .find(|t| t.cache_key() != app.live.theme.cache_key())
        .unwrap()
        .clone();
    app.live.set_theme(other);
    assert!(!std::sync::Arc::ptr_eq(&looked, &slide(&app)), "a theme");
}

#[test]
fn the_editor_preview_shows_a_chosen_picture() {
    let d = tempfile::tempdir().unwrap();
    let pic = png(d.path(), "a.png");
    let mut app = new_slide("Anunț");
    let task = app.update(ed(EditorMsg::PictureChosen(Some(pic.clone()))));
    assert!(task.units() > 0, "a decode starts");
    let _ = app.update(loaded(&pic));
    let scene = editor::preview_scene(&app, text_edit(&app)).expect("a scene");
    assert!(matches!(
        scene.background,
        sda_render::BackgroundState::Image(_)
    ));
}

#[test]
fn the_editor_reads_no_disk_on_a_view_and_a_tab_open_checks_again() {
    let d = tempfile::tempdir().unwrap();
    let pic = png(d.path(), "a.png");
    let mut app = new_slide("Anunț");
    let _ = app.update(ed(EditorMsg::PictureChosen(Some(pic.clone()))));
    let missing = app.core.strings.picture_missing.clone();
    let shows = |app: &App| {
        Simulator::new(app.view_editor())
            .find(missing.as_str())
            .is_ok()
    };
    assert!(!shows(&app));
    std::fs::remove_file(&pic).unwrap();
    assert!(!shows(&app), "no event, so the view keeps its answer");
    let _ = app.update(Msg::Tab(Tab::Program));
    assert!(shows(&app), "the tab open saw it is gone");
}
