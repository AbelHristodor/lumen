//! Bible selections as program points: added from the Bible tab, packed
//! under the live theme, missing when the version is gone, live as the
//! Bible tab shows them.

use iced::keyboard::{self, Key, key::Named};
use iced::{event, window};
use sda_app::msg::{BibleMsg, ProgramMsg};
use sda_app::{App, Msg, Tab};
use sda_core::bible::{self, Bible};
use sda_core::program::{Point, Program};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../sda-core/tests/fixtures/bible_mini.json"
);

fn v(m: ProgramMsg) -> Msg {
    Msg::Program(m)
}

fn mini() -> Arc<Bible> {
    Arc::new(bible::load(Path::new(FIXTURE)).expect("fixture bible"))
}

/// Put the fixture on disk as version `code`.
fn install(app: &App, code: &str) {
    let dir = &app.core.paths.bibles_dir;
    std::fs::create_dir_all(dir).expect("bibles dir");
    std::fs::copy(FIXTURE, dir.join(format!("{code}.json"))).expect("copy fixture");
}

/// The fixture installed and loaded as the main version, on the Bible tab.
fn app() -> App {
    let mut app = App::for_test();
    install(&app, "bible_mini");
    app.bible.bible = Some(mini());
    app.bible.version = Some("bible_mini".into());
    let _ = app.update(Msg::Tab(Tab::Bible));
    app
}

fn cmd_enter(tab: Tab) -> Option<Msg> {
    let k = Key::Named(Named::Enter);
    let e = iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: k.clone(),
        modified_key: k,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::COMMAND,
        text: None,
        repeat: false,
    });
    sda_app::shortcuts::filter(e, event::Status::Ignored, window::Id::unique(), tab, None)
}

fn press(app: &mut App, n: u32) {
    let _ = app.update(Msg::Bible(BibleMsg::Press(n)));
    let _ = app.update(Msg::Bible(BibleMsg::Release));
}

#[test]
fn the_selected_verses_become_a_point() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::Book(42)));
    let _ = app.update(Msg::Bible(BibleMsg::Chapter(3)));
    press(&mut app, 17);
    press(&mut app, 16);
    let msg = cmd_enter(Tab::Bible).expect("the key maps on the Bible tab");
    let _ = app.update(msg);
    let items = app.program.deck.items();
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].point,
        Point::Bible {
            version: "bible_mini".into(),
            book: 42,
            chapter: 3,
            verses: vec![16, 17],
        }
    );
}

#[test]
fn an_add_from_the_bible_tab_leaves_the_tab_as_it_is() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::Input("joh 3 16".into())));
    let label = app.core.strings.program_add_to.clone();
    let mut ui = iced_test::Simulator::new(app.view_operator());
    ui.click(label.as_str()).expect("the add button");
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.program.deck.len(), 1);
    assert_eq!(app.tab, Tab::Bible);
    assert_eq!((app.bible.book, app.bible.chapter), (42, 3));
    assert_eq!(app.bible.selected, BTreeSet::from([16]));
    assert_eq!(app.bible.input, "joh 3 16");
    assert!(!app.live.present.is_loaded(), "nothing went live");
}

/// Verse numbers on the slides of item `i`, in order.
fn slide_verses(app: &App, i: usize) -> Vec<u32> {
    app.program.deck.items()[i]
        .slides
        .iter()
        .flat_map(|s| match s {
            sda_core::resolve::SlideContent::Verses { verses, .. } => {
                verses.iter().map(|(n, _)| *n).collect::<Vec<u32>>()
            }
            other => panic!("not a verses slide: {other:?}"),
        })
        .collect()
}

#[test]
fn no_selection_adds_the_whole_chapter() {
    let mut app = app();
    let _ = app.update(Msg::Bible(BibleMsg::Book(42)));
    let _ = app.update(Msg::Bible(BibleMsg::Chapter(3)));
    let _ = app.update(Msg::AddToProgram);
    match &app.program.deck.items()[0].point {
        Point::Bible { verses, .. } => assert!(verses.is_empty()),
        p => panic!("not a bible point: {p:?}"),
    }
    // John 3 of the fixture has 18 verses.
    assert_eq!(slide_verses(&app, 0), (1..=18).collect::<Vec<u32>>());
}

/// Open a new program that holds `points`, the way the menu switches.
fn open_with(app: &mut App, points: Vec<Point>) -> iced::Task<Msg> {
    app.program.programs.push(Program {
        id: "bible".into(),
        name: "Bible".into(),
        points,
    });
    let i = app.program.programs.len() - 1;
    app.update(v(ProgramMsg::Switch(i)))
}

fn john_3(verses: Vec<u32>) -> Point {
    Point::Bible {
        version: "bible_mini".into(),
        book: 42,
        chapter: 3,
        verses,
    }
}

#[test]
fn a_bible_point_goes_live_with_its_reference_as_title() {
    let mut app = app();
    let _ = open_with(&mut app, vec![john_3(vec![16, 17])]);
    let id = app.program.deck.items()[0].id;
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let p = &app.live.present;
    assert_eq!(p.title, "John 3:16-17");
    assert_eq!(p.subtitle.as_deref(), Some("MINI"));
    assert!(matches!(
        &p.source,
        sda_core::present::Source::Bible { version, reference }
            if version == "bible_mini" && reference == "John 3:16-17"
    ));
    assert_eq!(p.point, Some(id));
    assert_eq!(app.program.place, Some(id));
    assert_eq!(app.core.verse_history[0].verses, vec![16, 17]);
    assert_eq!(
        (
            app.core.verse_history[0].book,
            app.core.verse_history[0].chapter
        ),
        (42, 3)
    );
}

#[test]
fn a_point_of_a_version_that_is_not_installed_is_missing() {
    let mut app = app();
    let _ = open_with(
        &mut app,
        vec![
            Point::Bible {
                version: "xx_none".into(),
                book: 42,
                chapter: 3,
                verses: vec![16],
            },
            john_3(vec![16]),
        ],
    );
    assert!(app.program.deck.items()[0].missing);
    assert!(!app.program.deck.items()[1].missing);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert!(!app.live.present.is_loaded());

    // Removing the version on the Bible tab makes its points missing.
    let _ = app.update(Msg::Bible(BibleMsg::Remove("bible_mini".into())));
    assert!(app.program.deck.items()[1].missing);
}

#[test]
fn a_theme_change_repacks_the_slides() {
    let mut app = app();
    let mut big = sda_core::theme::Theme {
        name: "Big".into(),
        ..sda_core::theme::Theme::default()
    };
    big.verses.min_size = 60.0;
    big.text.margin = sda_core::theme::Prop::Set(0.45);
    app.core.themes.push(big);
    let _ = open_with(&mut app, vec![john_3(vec![16, 17, 18])]);
    let before = app.program.deck.items()[0].slides.len();
    let _ = app.update(Msg::Themes(sda_app::msg::ThemesMsg::SetActive(
        "Big".into(),
    )));
    // A tiny box gives one verse per slide, the Bible tab packs the same.
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    assert!(before < 3, "the default theme packs them closer: {before}");
}

#[test]
fn a_point_of_another_version_loads_that_version() {
    let mut app = app();
    install(&app, "en_two");
    let two = Point::Bible {
        version: "en_two".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let opened = open_with(&mut app, vec![two]);
    assert!(opened.units() > 0, "the open starts the load of en_two");
    assert!(app.program.deck.items()[0].slides.is_empty());
    assert!(!app.program.deck.items()[0].missing);
    let task = sda_app::state::program::refresh_bibles(&mut app);
    assert_eq!(task.units(), 0, "the load started on open runs once");
    let mut b = (*mini()).clone();
    b.code = "en_two".into();
    let _ = app.update(v(ProgramMsg::BibleLoaded("en_two".into(), Ok(Arc::new(b)))));
    assert_eq!(slide_verses(&app, 0), vec![16]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.subtitle.as_deref(), Some("TWO"));
}

#[test]
fn a_failed_load_leaves_the_point_without_slides() {
    let mut app = app();
    install(&app, "en_two");
    let two = Point::Bible {
        version: "en_two".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let _ = open_with(&mut app, vec![two]);
    let _ = app.update(v(ProgramMsg::BibleLoaded(
        "en_two".into(),
        Err("bad".into()),
    )));
    assert!(app.program.deck.items()[0].slides.is_empty());
    assert!(!app.program.deck.items()[0].missing);
    let again = sda_app::state::program::refresh_bibles(&mut app);
    assert!(again.units() > 0, "a later refresh tries again");
}

#[test]
fn next_point_walks_onto_a_bible_point() {
    let mut app = app();
    let genesis = Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![1, 2],
    };
    let _ = open_with(&mut app, vec![john_3(vec![16]), genesis]);
    let second = app.program.deck.items()[1].id;
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.title, "John 3:16");
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(app.live.present.title, "Genesis 1:1-2");
    assert_eq!(app.live.present.point, Some(second));
    assert_eq!(app.program.selected, Some(1));
}

#[test]
fn a_bible_point_with_a_verse_the_version_lacks_shows_only_the_verses_with_text() {
    let mut app = app();
    // John 3 of the fixture ends at verse 18.
    let _ = open_with(&mut app, vec![john_3(vec![17, 18, 19, 20])]);
    assert_eq!(slide_verses(&app, 0), vec![17, 18]);
    let item = &app.program.deck.items()[0];
    assert_eq!(sda_app::state::program::title(&app, item), "John 3:17-20");
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.title, "John 3:17-18");
    assert_eq!(app.core.verse_history[0].verses, vec![17, 18]);
}

#[test]
fn a_book_the_version_lacks_is_not_ready_and_not_missing() {
    let mut app = app();
    let mut short = (*mini()).clone();
    short.books.truncate(40);
    short.code = "en_short".into();
    install(&app, "en_short");
    app.program
        .bibles
        .insert("en_short".into(), Arc::new(short));
    let john = Point::Bible {
        version: "en_short".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let _ = open_with(&mut app, vec![john]);
    let item = &app.program.deck.items()[0];
    assert!(item.slides.is_empty());
    assert!(!item.missing);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert!(!app.live.present.is_loaded());
}

fn footer_of(app: &App) -> Option<String> {
    let scene = sda_app::state::program::preview_scene(app).expect("a bible point previews");
    match &scene.current {
        Some(sda_render::Layer::Text(slide)) => slide.footer.clone(),
        _ => panic!("text layer"),
    }
}

#[test]
fn a_bible_point_previews_its_page_with_the_live_theme() {
    let mut app = app();
    app.live.theme.footer = true;
    app.live.theme.verses.min_size = 60.0;
    app.live.theme.text.margin = sda_core::theme::Prop::Set(0.45);
    let _ = open_with(&mut app, vec![john_3(vec![17, 18, 19])]);
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(v(ProgramMsg::Select(0)));
    assert_eq!(footer_of(&app).as_deref(), Some("John 3:17-18"));
    let first = sda_app::state::program::preview_scene(&app).expect("page 1");
    let mut ui = iced_test::Simulator::new(app.view_operator());
    assert!(
        ui.find("Bible · MINI · 2 slides").is_ok(),
        "the version and the slide count"
    );
    ui.click("2").expect("the thumbnail of page 2");
    for m in ui.into_messages() {
        let _ = app.update(m);
    }
    assert_eq!(app.program.preview_page, 1);
    let second = sda_app::state::program::preview_scene(&app).expect("page 2");
    let text = |s: &sda_render::Scene| match &s.current {
        Some(sda_render::Layer::Text(slide)) => format!("{:?}", slide),
        _ => panic!("text layer"),
    };
    assert!(text(&first).contains("For God sent not his Son"));
    assert!(text(&second).contains("He that believeth"));
}

#[test]
fn a_live_bible_point_keeps_its_slides_on_a_theme_change() {
    let mut app = app();
    let mut big = sda_core::theme::Theme {
        name: "Big".into(),
        ..sda_core::theme::Theme::default()
    };
    big.verses.min_size = 60.0;
    big.text.margin = sda_core::theme::Prop::Set(0.45);
    app.core.themes.push(big);
    let _ = open_with(&mut app, vec![john_3(vec![16, 17, 18])]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let shown = app.live.present.slides.clone();
    let _ = app.update(Msg::Themes(sda_app::msg::ThemesMsg::SetActive(
        "Big".into(),
    )));
    let _ = app.update(v(ProgramMsg::MoveSelected(0)));
    assert_eq!(app.live.present.slides, shown);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    assert_eq!(app.live.present.slides.len(), 3, "going live again repacks");
}

#[test]
fn a_bible_point_with_a_gap_shows_only_its_verses() {
    let mut app = app();
    let _ = open_with(&mut app, vec![john_3(vec![16, 18])]);
    assert_eq!(slide_verses(&app, 0), vec![16, 18]);
}

#[test]
fn the_main_bible_load_fills_its_points() {
    let mut app = app();
    install(&app, "en_two");
    let two = Point::Bible {
        version: "en_two".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let _ = open_with(&mut app, vec![two]);
    let _ = app.update(Msg::Bible(BibleMsg::Version("en_two".into())));
    let mut b = (*mini()).clone();
    b.code = "en_two".into();
    let _ = app.update(Msg::Bible(BibleMsg::Loaded(
        "en_two".into(),
        Ok(Arc::new(b)),
    )));
    assert_eq!(slide_verses(&app, 0), vec![16]);
}

#[test]
fn a_thumbnail_click_with_a_bible_point_live_only_previews() {
    let mut app = app();
    let _ = open_with(&mut app, vec![john_3(vec![16, 17])]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let before = app.live.present.clone();
    let _ = app.update(Msg::Search("150".into()));
    let _ = app.update(Msg::PreviewSlide(1));
    assert_eq!(app.present.preview_slide, 1);
    assert_eq!(app.live.present, before);
}

/// Verse numbers on the live slide.
fn live_verses(app: &App) -> Vec<u32> {
    match app.live.present.current() {
        Some(sda_core::resolve::SlideContent::Verses { verses, .. }) => {
            verses.iter().map(|(n, _)| *n).collect()
        }
        _ => Vec::new(),
    }
}

fn genesis_1() -> Point {
    Point::Bible {
        version: "bible_mini".into(),
        book: 0,
        chapter: 1,
        verses: vec![1, 2],
    }
}

/// A program of John 3:16 and Genesis 1:1-2, saved on disk.
fn with_john_3_16_and_a_second_point() -> App {
    let mut app = app();
    let _ = open_with(&mut app, vec![john_3(vec![16]), genesis_1()]);
    let open = &app.program.programs[app.program.open];
    sda_core::program::save(&app.core.paths.programs, open).expect("save the program");
    app
}

/// The file of the open program in the programs dir.
fn program_file(app: &App) -> std::path::PathBuf {
    let p = &app.program.programs[app.program.open];
    app.core.paths.programs.join(format!("{}.json", p.id))
}

/// Make a theme with a tiny verse box active.
fn change_theme(app: &mut App) {
    let mut big = sda_core::theme::Theme {
        name: "Big".into(),
        ..sda_core::theme::Theme::default()
    };
    big.verses.min_size = 60.0;
    big.text.margin = sda_core::theme::Prop::Set(0.45);
    app.core.themes.push(big);
    let _ = app.update(Msg::Themes(sda_app::msg::ThemesMsg::SetActive(
        "Big".into(),
    )));
}

#[test]
fn a_bible_point_reads_on_past_its_verses() {
    let mut app = with_john_3_16_and_a_second_point();
    let saved = app.program.deck.items()[0].point.clone();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert!(app.live.present.point.is_some());
    assert_eq!(app.program.deck.items()[0].point, saved);
    assert_eq!(app.program.deck.items()[0].slides.len(), 1);
}

#[test]
fn the_program_preview_stays_on_the_point_while_the_live_reads_on() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.program.selected, Some(0));
    assert_eq!(app.program.preview_page, 0);
    assert!(sda_app::state::program::preview_slide(&app).is_some());
    let _ = app.update(Msg::LivePrev);
    let _ = app.update(Msg::LivePrev);
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(app.program.preview_page, 0);
}

#[test]
fn next_point_still_goes_to_the_next_point_after_reading_on() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(sda_app::state::program::live_item(&app), Some(1));
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slides, app.program.deck.items()[1].slides);
}

#[test]
fn prev_point_still_goes_to_the_point_before_after_reading_on() {
    let mut app = app();
    // Genesis 1 of the fixture ends at verse 2, so John goes second.
    let _ = open_with(&mut app, vec![genesis_1(), john_3(vec![16])]);
    let _ = app.update(v(ProgramMsg::GoLiveAt(1)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    let _ = app.update(v(ProgramMsg::PrevPoint));
    assert_eq!(sda_app::state::program::live_item(&app), Some(0));
    assert_eq!(app.live.present.index, 0);
    assert_eq!(app.live.present.slides, app.program.deck.items()[0].slides);
}

#[test]
fn reading_on_does_not_save_the_program() {
    let mut app = with_john_3_16_and_a_second_point();
    let file = program_file(&app);
    let before = std::fs::metadata(&file).unwrap().modified().unwrap();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        before
    );
}

#[test]
fn a_theme_change_keeps_what_was_read() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    change_theme(&mut app);
    assert_eq!(live_verses(&app), [17]);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [18]);
}

#[test]
fn a_point_of_another_version_reads_on_in_that_version() {
    let mut app = app();
    install(&app, "en_two");
    let two = Point::Bible {
        version: "en_two".into(),
        book: 42,
        chapter: 3,
        verses: vec![16],
    };
    let _ = open_with(&mut app, vec![two]);
    let mut b = (*mini()).clone();
    b.code = "en_two".into();
    b.books[42].chapters[2][16] = "Only in en_two.".into();
    let _ = app.update(v(ProgramMsg::BibleLoaded("en_two".into(), Ok(Arc::new(b)))));
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    match app.live.present.current() {
        Some(sda_core::resolve::SlideContent::Verses { verses, .. }) => {
            assert_eq!(verses, &[(17, "Only in en_two.".to_string())]);
        }
        other => panic!("not a verses slide: {other:?}"),
    }
    assert_eq!(app.live.present.subtitle.as_deref(), Some("TWO"));
}

#[test]
fn a_thumbnail_click_after_prev_shows_that_page_of_the_point() {
    let mut app = app();
    change_theme(&mut app);
    let _ = open_with(&mut app, vec![john_3(vec![16, 17, 18])]);
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Tab(Tab::Program));
    let _ = app.update(Msg::LivePrev);
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(live_tag_tile(&app), None, "3:15 is on no tile");
    let _ = app.update(v(ProgramMsg::PreviewPage(1)));
    assert_eq!(live_verses(&app), [17]);
    assert_eq!(app.program.preview_page, 1);
    assert_eq!(live_tag_tile(&app), Some(1));
}

/// The tile that carries the LIVE tag, found by where the tag sits
/// between the tile numbers.
fn live_tag_tile(app: &App) -> Option<usize> {
    use iced_test::selector;
    let mut ui = iced_test::Simulator::new(app.view_operator());
    let tag = ui
        .find(selector::id(iced::widget::Id::new(
            sda_app::view::program::THUMB_LIVE_ID,
        )))
        .ok()?
        .bounds()
        .x;
    let starts: Vec<f32> = (1..=3)
        .map(|n| {
            ui.find(n.to_string().as_str())
                .expect("tile number")
                .bounds()
                .x
        })
        .collect();
    starts.iter().rposition(|x| *x < tag)
}

#[test]
fn a_thumbnail_click_after_a_repack_only_previews() {
    let mut app = app();
    let _ = open_with(&mut app, vec![john_3(vec![15, 16])]);
    assert_eq!(app.program.deck.items()[0].slides.len(), 1);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    let _ = app.update(Msg::LiveNext);
    assert_eq!(live_verses(&app), [18]);
    change_theme(&mut app);
    assert_eq!(
        app.program.deck.items()[0].slides.len(),
        2,
        "the deck repacks"
    );
    let _ = app.update(v(ProgramMsg::PreviewPage(1)));
    assert_eq!(live_verses(&app), [18], "the projector keeps its verse");
    assert_eq!(app.program.preview_page, 1);
}

#[test]
fn walking_back_after_a_step_draws_the_footer_of_the_slide_on_screen() {
    let mut app = app();
    change_theme(&mut app);
    app.live.theme.footer = true;
    let _ = open_with(&mut app, vec![john_3(vec![15, 16, 17])]);
    assert_eq!(app.program.deck.items()[0].slides.len(), 3);
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let footer = |app: &App| match &app
        .live
        .scene((320, 180), std::time::Instant::now())
        .current
    {
        Some(sda_render::Layer::Text(slide)) => slide.footer.clone(),
        _ => panic!("text layer"),
    };
    assert_eq!(footer(&app).as_deref(), Some("John 3:15-17"));
    for _ in 0..3 {
        let _ = app.update(Msg::LiveNext);
    }
    assert_eq!(live_verses(&app), [18]);
    for _ in 0..3 {
        let _ = app.update(Msg::LivePrev);
    }
    assert_eq!(live_verses(&app), [15]);
    assert_eq!(footer(&app).as_deref(), Some("John 3:15"));
}

#[test]
fn the_live_title_follows_a_thumbnail_click_while_reading_on() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::LiveNext);
    assert_eq!(app.live.present.title, "John 3:17");
    let _ = app.update(v(ProgramMsg::PreviewPage(0)));
    assert_eq!(live_verses(&app), [16]);
    assert_eq!(app.live.present.title, "John 3:16");
}

#[test]
fn a_click_while_a_program_bible_point_of_this_chapter_is_live_takes_over() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Tab(Tab::Bible));
    app.bible.book = 42;
    app.bible.chapter = 3;
    press(&mut app, 2);
    assert_eq!(live_verses(&app), [2]);
    assert!(app.live.present.point.is_none());
    let _ = app.update(v(ProgramMsg::NextPoint));
    assert_eq!(sda_app::state::program::live_item(&app), Some(1));
}

#[test]
fn next_point_during_a_press_drops_it() {
    let mut app = with_john_3_16_and_a_second_point();
    let _ = app.update(v(ProgramMsg::GoLiveAt(0)));
    let _ = app.update(Msg::Tab(Tab::Bible));
    app.bible.book = 42;
    app.bible.chapter = 3;
    let _ = app.update(Msg::Bible(BibleMsg::Press(2)));
    let _ = app.update(v(ProgramMsg::NextPoint));
    // Back on John 3:16, so the chapter is live again at the release.
    let _ = app.update(v(ProgramMsg::PrevPoint));
    assert!(sda_app::state::bible::chapter_is_live(&app));
    let before = app.live.present.clone();
    let _ = app.update(Msg::Bible(BibleMsg::Release));
    assert_eq!(app.live.present, before);
    assert_eq!(app.bible.pressed, None);
}
